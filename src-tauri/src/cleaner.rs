//! Junk cleaner: temporary files and caches that Windows and programs make
//! again on their own when they need them.
//!
//! Safety rules:
//! - Only fixed, well-known cache and temp folders. Never documents, saves,
//!   passwords, cookies, history or bookmarks.
//! - The user sees every group with its size first and picks what to clean.
//! - Files in use are skipped, never forced. Links and junctions are never followed.
//! - Temp folders: only files older than 24 hours, so running installers keep theirs.
//! - Deleted cache files cannot be brought back; the UI says so before cleaning.
//!   Every clean is written to RigCheck's log.

use crate::i18n::t;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Serialize)]
pub struct Target {
    pub id: String,
    pub title: String,
    pub note: String,
    pub size: u64,
    pub files: u64,
    /// Ticked when the cleaner opens.
    pub default_on: bool,
    /// Name of a running program that keeps some of these files open.
    pub busy: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct Report {
    pub freed: u64,
    pub deleted: u64,
    /// Files that were in use or not allowed; left untouched.
    pub skipped: u64,
}

struct Def {
    id: String,
    title: String,
    note: String,
    default_on: bool,
    dirs: Vec<PathBuf>,
    min_age: Duration,
    /// Process that keeps these files open and its display name.
    process: Option<(&'static str, &'static str)>,
    /// Show this group even when none of its folders exist.
    always: bool,
}

const DAY: Duration = Duration::from_secs(24 * 3600);

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

/// Cache folders of a Chromium browser (Chrome, Edge, Brave, Opera, Vivaldi):
/// only the cache, never the profile data around it.
fn chromium_caches(user_data: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![user_data.join("ShaderCache"), user_data.join("GrShaderCache")];
    let mut profiles = vec![user_data.to_path_buf()];
    if let Ok(rd) = std::fs::read_dir(user_data) {
        for e in rd.flatten() {
            let p = e.path();
            if p.join("Preferences").is_file() {
                profiles.push(p);
            }
        }
    }
    for p in profiles {
        for sub in ["Cache", "Code Cache", "GPUCache"] {
            dirs.push(p.join(sub));
        }
    }
    dirs
}

fn firefox_caches(profiles: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(profiles)
        .map(|rd| rd.flatten().map(|e| e.path().join("cache2")).collect())
        .unwrap_or_default()
}

fn browser_note() -> String {
    t(
        "Tylko pamięć podręczna. Hasła, historia, ciasteczka i zakładki zostają. Strony raz załadują się trochę wolniej.",
        "Cache only. Passwords, history, cookies and bookmarks stay. Pages load a little slower once.",
    )
}

#[allow(clippy::vec_init_then_push)] // reads better as one list of groups
fn defs() -> Vec<Def> {
    let local = env_dir("LOCALAPPDATA").unwrap_or_default();
    let roaming = env_dir("APPDATA").unwrap_or_default();
    let mut v = vec![];

    v.push(Def {
        id: "temp_user".into(),
        title: t("Pliki tymczasowe (Twoje)", "Temporary files (yours)"),
        note: t(
            "Pozostałości po instalatorach i programach. Usuwane są tylko pliki starsze niż 24 godziny.",
            "Leftovers from installers and apps. Only files older than 24 hours are removed.",
        ),
        default_on: true,
        dirs: env_dir("TEMP").into_iter().collect(),
        min_age: DAY,
        process: None,
        always: true,
    });
    v.push(Def {
        id: "temp_windows".into(),
        title: t("Pliki tymczasowe Windows", "Windows temporary files"),
        note: t(
            "Folder Windows\\Temp, pliki starsze niż 24 godziny. Te, do których potrzeba uprawnień administratora, zostaną pominięte.",
            "The Windows\\Temp folder, files older than 24 hours. Ones that need admin rights are skipped.",
        ),
        default_on: true,
        dirs: env_dir("SystemRoot").map(|r| r.join("Temp")).into_iter().collect(),
        min_age: DAY,
        process: None,
        always: false,
    });
    v.push(Def {
        id: "crash_reports".into(),
        title: t("Raporty błędów i zrzuty awarii", "Error reports and crash dumps"),
        note: t(
            "Raporty, które Windows zbiera po awariach programów. Przydają się tylko przy zgłaszaniu błędu.",
            "Reports Windows collects after apps crash. Only useful when reporting a bug.",
        ),
        default_on: true,
        dirs: vec![
            local.join("CrashDumps"),
            local.join(r"Microsoft\Windows\WER\ReportArchive"),
            local.join(r"Microsoft\Windows\WER\ReportQueue"),
        ],
        min_age: Duration::ZERO,
        process: None,
        always: false,
    });
    v.push(Def {
        id: "inet_cache".into(),
        title: t("Pamięć podręczna Internetu Windows", "Windows internet cache"),
        note: t(
            "Pliki pobrane przez wbudowane składniki Windows (np. widżety, pomoc).",
            "Files downloaded by built-in Windows parts (e.g. widgets, help).",
        ),
        default_on: true,
        dirs: vec![local.join(r"Microsoft\Windows\INetCache")],
        min_age: Duration::ZERO,
        process: None,
        always: false,
    });

    let chromium: [(&str, &'static str, PathBuf, &'static str); 6] = [
        ("chrome", "Google Chrome", local.join(r"Google\Chrome\User Data"), "chrome.exe"),
        ("edge", "Microsoft Edge", local.join(r"Microsoft\Edge\User Data"), "msedge.exe"),
        ("brave", "Brave", local.join(r"BraveSoftware\Brave-Browser\User Data"), "brave.exe"),
        ("vivaldi", "Vivaldi", local.join(r"Vivaldi\User Data"), "vivaldi.exe"),
        ("opera", "Opera", local.join(r"Opera Software\Opera Stable"), "opera.exe"),
        ("opera_gx", "Opera GX", local.join(r"Opera Software\Opera GX Stable"), "opera.exe"),
    ];
    for (id, name, dir, exe) in chromium {
        v.push(Def {
            id: format!("browser_{id}"),
            title: t(format!("{name}: pamięć podręczna"), format!("{name}: cache")),
            note: browser_note(),
            default_on: true,
            dirs: chromium_caches(&dir),
            min_age: Duration::ZERO,
            process: Some((exe, name)),
            always: false,
        });
    }
    v.push(Def {
        id: "browser_firefox".into(),
        title: t("Firefox: pamięć podręczna", "Firefox: cache"),
        note: browser_note(),
        default_on: true,
        dirs: firefox_caches(&local.join(r"Mozilla\Firefox\Profiles")),
        min_age: Duration::ZERO,
        process: Some(("firefox.exe", "Firefox")),
        always: false,
    });
    v.push(Def {
        id: "discord".into(),
        title: t("Discord: pamięć podręczna", "Discord: cache"),
        note: t(
            "Obrazki i pliki z czatów zapisane na dysku. Wiadomości i ustawienia zostają.",
            "Images and files from chats saved on disk. Messages and settings stay.",
        ),
        default_on: true,
        dirs: ["Cache", "Code Cache", "GPUCache"]
            .iter()
            .map(|s| roaming.join("discord").join(s))
            .collect(),
        min_age: Duration::ZERO,
        process: Some(("discord.exe", "Discord")),
        always: false,
    });
    v.push(Def {
        id: "steam_web".into(),
        title: t("Steam: pamięć podręczna przeglądarki", "Steam: web browser cache"),
        note: t(
            "Pamięć wbudowanej przeglądarki Steam (sklep, społeczność). Gry i zapisy zostają.",
            "Cache of Steam's built-in browser (store, community). Games and saves stay.",
        ),
        default_on: true,
        dirs: vec![local.join(r"Steam\htmlcache")],
        min_age: Duration::ZERO,
        process: Some(("steamwebhelper.exe", "Steam")),
        always: false,
    });
    v.push(Def {
        id: "shader_cache".into(),
        title: t("Pamięć shaderów (DirectX, NVIDIA, AMD, Intel)", "Shader cache (DirectX, NVIDIA, AMD, Intel)"),
        note: t(
            "Domyślnie odznaczone. Czyść tylko, gdy gry zacinają się lub psują po aktualizacji sterownika. Po wyczyszczeniu pierwsze uruchomienie gier będzie wolniejsze i może chwilę przycinać, bo shadery zbudują się od nowa.",
            "Unticked by default. Only clean it if games stutter or glitch after a driver update. Afterwards the first launch of each game is slower and may stutter for a while, because shaders are rebuilt.",
        ),
        default_on: false,
        dirs: vec![
            local.join("D3DSCache"),
            local.join(r"NVIDIA\DXCache"),
            local.join(r"NVIDIA\GLCache"),
            local.join(r"AMD\DxCache"),
            local.join(r"AMD\DxcCache"),
            local.join(r"AMD\VkCache"),
            local.join(r"Intel\ShaderCache"),
        ],
        min_age: Duration::ZERO,
        process: None,
        always: false,
    });
    v
}

/// Calls `f` for every file under `dir` old enough to clean. Never follows
/// symlinks or junctions, so it can't wander out of the folder.
fn walk(dir: &Path, min_age: Duration, now: SystemTime, f: &mut dyn FnMut(&Path, u64)) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let p = e.path();
        if ft.is_dir() {
            walk(&p, min_age, now, f);
        } else if ft.is_file() {
            let Ok(m) = e.metadata() else { continue };
            if old_enough(&m, min_age, now) {
                f(&p, m.len());
            }
        }
    }
}

fn old_enough(m: &std::fs::Metadata, min_age: Duration, now: SystemTime) -> bool {
    if min_age.is_zero() {
        return true;
    }
    m.modified()
        .ok()
        .and_then(|t| now.duration_since(t).ok())
        .is_some_and(|age| age >= min_age)
}

/// Size and number of files that cleaning `dirs` would remove.
pub fn measure(dirs: &[PathBuf], min_age: Duration) -> (u64, u64) {
    let now = SystemTime::now();
    let (mut size, mut files) = (0, 0);
    for d in dirs {
        walk(d, min_age, now, &mut |_, len| {
            size += len;
            files += 1;
        });
    }
    (size, files)
}

/// Delete the files in `dirs` (old enough), then empty sub-folders.
/// The folders themselves stay. Files in use are skipped.
pub fn clean_dirs(dirs: &[PathBuf], min_age: Duration) -> Report {
    let now = SystemTime::now();
    let mut r = Report::default();
    for d in dirs {
        walk(d, min_age, now, &mut |p, len| {
            if remove_file(p) {
                r.freed += len;
                r.deleted += 1;
            } else {
                r.skipped += 1;
            }
        });
        prune_empty(d, true, min_age, now);
    }
    r
}

fn remove_file(p: &Path) -> bool {
    if std::fs::remove_file(p).is_ok() {
        return true;
    }
    // Read-only files can't be deleted on Windows until the flag is cleared.
    if let Ok(m) = std::fs::metadata(p) {
        let mut perm = m.permissions();
        if perm.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            if std::fs::set_permissions(p, perm).is_ok() {
                return std::fs::remove_file(p).is_ok();
            }
        }
    }
    false
}

fn prune_empty(dir: &Path, root: bool, min_age: Duration, now: SystemTime) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if e.file_type().is_ok_and(|ft| ft.is_dir() && !ft.is_symlink()) {
            prune_empty(&e.path(), false, min_age, now);
        }
    }
    if !root {
        let old = std::fs::metadata(dir).is_ok_and(|m| old_enough(&m, min_age, now));
        if old {
            // Fails (and is ignored) if the folder is not empty.
            let _ = std::fs::remove_dir(dir);
        }
    }
}

fn running() -> Vec<String> {
    use sysinfo::{ProcessesToUpdate, System};
    let Ok(mut sys) = System::new() else {
        return vec![];
    };
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect()
}

/// Every group with what cleaning it would free right now.
pub fn scan() -> Vec<Target> {
    let procs = running();
    let mut out = vec![];
    for d in defs() {
        if !d.always && !d.dirs.iter().any(|p| p.is_dir()) {
            continue;
        }
        let (size, files) = measure(&d.dirs, d.min_age);
        let busy = d
            .process
            .filter(|(exe, _)| procs.iter().any(|r| r == exe))
            .map(|(_, name)| name.to_string());
        out.push(Target {
            id: d.id,
            title: d.title,
            note: d.note,
            size,
            files,
            default_on: d.default_on,
            busy,
        });
    }
    if let Some((size, files)) = recycle_bin::query() {
        out.push(Target {
            id: "recycle_bin".into(),
            title: t("Kosz", "Recycle Bin"),
            note: t(
                "Domyślnie odznaczone. Pliki, które sam usunąłeś. Po opróżnieniu nie da się ich odzyskać, więc najpierw zajrzyj do Kosza.",
                "Unticked by default. Files you deleted yourself. Once emptied they can't be recovered, so look inside the Recycle Bin first.",
            ),
            size,
            files,
            default_on: false,
            busy: None,
        });
    }
    out
}

/// Clean only the groups the user ticked.
pub fn clean(ids: &[String]) -> Report {
    let mut total = Report::default();
    for d in defs() {
        if !ids.contains(&d.id) {
            continue;
        }
        let r = clean_dirs(&d.dirs, d.min_age);
        crate::fixes::log(&format!(
            "CLEAN {}: {} files, {} bytes freed, {} skipped",
            d.id, r.deleted, r.freed, r.skipped
        ));
        total.freed += r.freed;
        total.deleted += r.deleted;
        total.skipped += r.skipped;
    }
    if ids.iter().any(|i| i == "recycle_bin") {
        if let Some((size, files)) = recycle_bin::query() {
            if recycle_bin::empty() {
                crate::fixes::log(&format!("CLEAN recycle_bin: {files} items, {size} bytes"));
                total.freed += size;
                total.deleted += files;
            } else {
                total.skipped += files;
            }
        }
    }
    total
}

#[cfg(windows)]
mod recycle_bin {
    use windows_sys::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHQueryRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI,
        SHERB_NOSOUND, SHQUERYRBINFO,
    };

    /// Size in bytes and number of items in the Recycle Bin on all drives.
    pub fn query() -> Option<(u64, u64)> {
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            i64Size: 0,
            i64NumItems: 0,
        };
        // SAFETY: null root = all drives; `info` is a valid, sized struct.
        let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
        (hr >= 0).then(|| (info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64))
    }

    pub fn empty() -> bool {
        // SAFETY: null window and null root (= all drives) are allowed.
        let hr = unsafe {
            SHEmptyRecycleBinW(
                std::ptr::null_mut(),
                std::ptr::null(),
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        };
        hr >= 0
    }
}

#[cfg(not(windows))]
mod recycle_bin {
    pub fn query() -> Option<(u64, u64)> {
        None
    }
    pub fn empty() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rigcheck-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn cleans_files_and_empty_folders_but_keeps_root() {
        let d = tmp("clean");
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::fs::write(d.join("x.tmp"), [0u8; 100]).unwrap();
        std::fs::write(d.join("a/b/y.tmp"), [0u8; 50]).unwrap();
        assert_eq!(measure(std::slice::from_ref(&d), Duration::ZERO), (150, 2));
        let r = clean_dirs(std::slice::from_ref(&d), Duration::ZERO);
        assert_eq!(r, Report { freed: 150, deleted: 2, skipped: 0 });
        assert!(d.is_dir());
        assert!(!d.join("a").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn keeps_new_files_when_age_limit_set() {
        let d = tmp("age");
        std::fs::write(d.join("new.tmp"), [0u8; 10]).unwrap();
        assert_eq!(measure(std::slice::from_ref(&d), DAY), (0, 0));
        assert_eq!(clean_dirs(std::slice::from_ref(&d), DAY).deleted, 0);
        assert!(d.join("new.tmp").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn missing_folder_is_fine() {
        let d = std::env::temp_dir().join("rigcheck-does-not-exist-xyz");
        assert_eq!(measure(std::slice::from_ref(&d), Duration::ZERO), (0, 0));
        assert_eq!(clean_dirs(&[d], Duration::ZERO), Report::default());
    }

    #[cfg(unix)]
    #[test]
    fn never_follows_links() {
        let outside = tmp("outside");
        std::fs::write(outside.join("keep.txt"), [0u8; 10]).unwrap();
        let d = tmp("links");
        std::os::unix::fs::symlink(&outside, d.join("link")).unwrap();
        clean_dirs(std::slice::from_ref(&d), Duration::ZERO);
        assert!(outside.join("keep.txt").exists());
        std::fs::remove_dir_all(&d).unwrap();
        std::fs::remove_dir_all(&outside).unwrap();
    }

    #[test]
    fn chromium_only_cache_folders() {
        let d = tmp("chromium");
        std::fs::create_dir_all(d.join("Default")).unwrap();
        std::fs::write(d.join("Default/Preferences"), "{}").unwrap();
        let dirs = chromium_caches(&d);
        assert!(dirs.contains(&d.join("Default").join("Cache")));
        assert!(dirs.iter().all(|p| {
            let n = p.file_name().unwrap().to_string_lossy();
            n.contains("Cache")
        }));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
