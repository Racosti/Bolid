//! Leftovers after uninstalling: folders and registry keys a program's own
//! uninstaller left behind.
//!
//! Safety rules:
//! - Only after the program is gone from the installed list.
//! - Only folders and keys named exactly after the program (or its install
//!   folder), in the usual places. Never a whole publisher folder, never a
//!   folder another installed program lives in, never system or profile folders.
//! - The user sees every item and ticks what to remove.
//! - Folders go to the Recycle Bin (restorable). Registry keys are exported to
//!   a .reg backup first and recorded in the list of changes, so "Undo" puts them back.
//! - Keys under HKEY_LOCAL_MACHINE need admin rights: shown, not removed.

use crate::i18n::t;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Item {
    pub id: String,
    /// "dir" or "reg".
    pub kind: String,
    pub path: String,
    pub size: u64,
    pub can_remove: bool,
    /// Ticked when the list opens.
    pub default_on: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Report {
    pub dirs: u64,
    pub keys: u64,
    pub failed: Vec<String>,
}

/// Names that are too general to ever match on their own.
const GENERIC: &[&str] = &[
    "microsoft", "windows", "common files", "program files", "programdata", "temp", "tmp", "cache",
    "data", "packages", "google", "nvidia", "nvidia corporation", "amd", "intel", "users", "appdata",
    "local", "roaming", "programs", "system32", "drivers", "steam", "steamapps", "games", "epic games",
    "riot games", "update", "updater", "installer", "setup", "classes", "policies", "software", "apps",
];

/// "7-Zip 24.08 (x64)" → "7-Zip", "Mozilla Firefox (x64 pl)" → "Mozilla Firefox".
pub fn clean_name(name: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let mut words: Vec<&str> = out.split_whitespace().collect();
    while let Some(last) = words.last() {
        let l = last.to_lowercase();
        let versionish = l.starts_with(|c: char| c.is_ascii_digit())
            || (l.starts_with('v') && l[1..].starts_with(|c: char| c.is_ascii_digit()))
            || ["x64", "x86", "64-bit", "32-bit", "-", "–"].contains(&l.as_str());
        if versionish && words.len() > 1 {
            words.pop();
        } else {
            break;
        }
    }
    words.join(" ")
}

/// Names a leftover folder or key may have.
pub fn candidates(name: &str, install_location: &str) -> Vec<String> {
    let mut v = vec![clean_name(name), name.trim().to_string()];
    if let Some(base) = Path::new(install_location.trim().trim_matches('"')).file_name() {
        v.push(base.to_string_lossy().to_string());
    }
    let mut out: Vec<String> = vec![];
    for c in v {
        let ok = c.chars().count() >= 4
            && !c.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
            && !GENERIC.contains(&c.to_lowercase().as_str());
        if ok && !out.iter().any(|o| o.eq_ignore_ascii_case(&c)) {
            out.push(c);
        }
    }
    out
}

/// Does a leftover name also belong to a program that is still installed?
/// E.g. after removing "Python 3.11", `Software\Python` still holds the
/// registration of Python 3.12.
pub fn shared_with_installed(name: &str, installed: &[String]) -> bool {
    let n = name.to_lowercase();
    installed.iter().any(|p| {
        let c = clean_name(p).to_lowercase();
        c == n || c.starts_with(&format!("{n} "))
    })
}

fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().trim_end_matches(['\\', '/']).eq_ignore_ascii_case(b.to_string_lossy().trim_end_matches(['\\', '/']))
}

fn inside(child: &Path, parent: &Path) -> bool {
    let c = child.to_string_lossy().to_lowercase().replace('/', "\\");
    let p = parent.to_string_lossy().to_lowercase().replace('/', "\\");
    let p = p.trim_end_matches('\\');
    c.len() > p.len() + 1 && c.starts_with(p) && c.as_bytes()[p.len()] == b'\\'
}

/// May this folder be offered as a leftover?
/// `bases` are the usual program folders, `protected` folders that must never
/// go (Windows, the user folder and its direct children), `others` install
/// folders of programs still installed.
pub fn safe_dir(dir: &Path, bases: &[PathBuf], protected: &[PathBuf], others: &[PathBuf]) -> bool {
    if protected.iter().any(|p| same(dir, p) || inside(p, dir)) {
        return false;
    }
    if bases.iter().any(|b| same(dir, b)) {
        return false;
    }
    if others.iter().any(|o| same(dir, o) || inside(o, dir)) {
        return false;
    }
    // At least two folders below the drive root (prefix, root, two names: D:\Games\Foo).
    dir.components().count() >= 4
}

/// The install folder from the registry is only offered if its own name is
/// specific: never a folder called e.g. "Microsoft", "Programs" or "Games".
pub fn install_dir_ok(dir: &Path) -> bool {
    dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .is_some_and(|n| n.chars().count() >= 4 && !GENERIC.contains(&n.to_lowercase().as_str()))
}

/// Folders in AppData can hold game saves and settings.
fn in_appdata(dir: &Path) -> bool {
    ["APPDATA", "LOCALAPPDATA"]
        .iter()
        .filter_map(|n| env_dir(n))
        .chain(env_dir("USERPROFILE").map(|h| h.join(r"AppData\LocalLow")))
        .any(|b| inside(dir, &b))
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

fn bases() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData", "APPDATA", "LOCALAPPDATA"]
        .iter()
        .filter_map(|n| env_dir(n))
        .collect();
    if let Some(l) = env_dir("LOCALAPPDATA") {
        v.push(l.join("Programs"));
    }
    v
}

fn protected() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = ["SystemRoot", "USERPROFILE", "PUBLIC"].iter().filter_map(|n| env_dir(n)).collect();
    if let Some(home) = env_dir("USERPROFILE") {
        if let Ok(rd) = std::fs::read_dir(&home) {
            for e in rd.flatten() {
                // AppData itself and Documents, Desktop, Downloads… never go as a whole.
                v.push(e.path());
            }
        }
        v.push(home.join(r"AppData\Local"));
        v.push(home.join(r"AppData\Roaming"));
        v.push(home.join(r"AppData\LocalLow"));
    }
    v
}

fn dir_items(snap: &crate::programs::Snapshot) -> Vec<Item> {
    let names = candidates(&snap.name, &snap.install_location);
    let bases = bases();
    let protected = protected();
    let others: Vec<PathBuf> = crate::programs::install_locations().into_iter().map(PathBuf::from).collect();
    let publisher = clean_name(&snap.publisher);
    let mut dirs: Vec<PathBuf> = vec![];
    let loc = snap.install_location.trim().trim_matches('"');
    if !loc.is_empty() && install_dir_ok(Path::new(loc)) {
        dirs.push(PathBuf::from(loc));
    }
    for b in &bases {
        for n in &names {
            dirs.push(b.join(n));
            if publisher.chars().count() >= 3 && !publisher.eq_ignore_ascii_case(n) {
                dirs.push(b.join(&publisher).join(n));
            }
        }
    }
    let mut out: Vec<Item> = vec![];
    for d in dirs {
        if !d.is_dir() || std::fs::symlink_metadata(&d).is_ok_and(|m| m.file_type().is_symlink()) {
            continue;
        }
        if !safe_dir(&d, &bases, &protected, &others) {
            continue;
        }
        let path = d.display().to_string();
        if out.iter().any(|i| i.path.eq_ignore_ascii_case(&path) || inside(&d, Path::new(&i.path))) {
            continue;
        }
        let (size, _) = crate::cleaner::measure(std::slice::from_ref(&d), std::time::Duration::ZERO);
        let appdata = in_appdata(&d);
        out.push(Item {
            id: format!("dir|{path}"),
            kind: "dir".into(),
            path,
            size,
            can_remove: true,
            default_on: !appdata,
            note: if appdata {
                t(
                    "Domyślnie odznaczone: w tym folderze mogą być zapisy gry i ustawienia. Zajrzyj do niego, zanim go usuniesz. Folder trafi do Kosza.",
                    "Unticked by default: this folder may hold game saves and settings. Look inside before removing it. The folder goes to the Recycle Bin.",
                )
            } else {
                t("Folder trafi do Kosza.", "The folder goes to the Recycle Bin.")
            },
        });
    }
    out
}

#[cfg(windows)]
mod win {
    use super::*;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
    use winreg::RegKey;

    pub fn reg_items(snap: &crate::programs::Snapshot) -> Vec<Item> {
        let names = candidates(&snap.name, &snap.install_location);
        let publisher = clean_name(&snap.publisher);
        let installed: Vec<String> = crate::programs::list().into_iter().map(|p| p.name).collect();
        let mut paths: Vec<(String, bool)> = vec![];
        for n in &names {
            let shared = shared_with_installed(n, &installed);
            paths.push((format!(r"Software\{n}"), shared));
            if publisher.chars().count() >= 3
                && !publisher.eq_ignore_ascii_case(n)
                && !GENERIC.contains(&publisher.to_lowercase().as_str())
            {
                paths.push((format!(r"Software\{publisher}\{n}"), shared));
            }
        }
        let mut out: Vec<Item> = vec![];
        for (p, shared) in &paths {
            let shared = *shared;
            if RegKey::predef(HKEY_CURRENT_USER).open_subkey(p).is_ok() {
                let full = format!(r"HKEY_CURRENT_USER\{p}");
                if !out.iter().any(|i| i.path.eq_ignore_ascii_case(&full)) {
                    out.push(Item {
                        id: format!("reg|{full}"),
                        kind: "reg".into(),
                        path: full,
                        size: 0,
                        can_remove: true,
                        default_on: !shared,
                        note: if shared {
                            t(
                                "Domyślnie odznaczone: inny zainstalowany program ma tę samą nazwę i może używać tego klucza. Najpierw zapiszę kopię zapasową; cofniesz to w Historii zmian.",
                                "Unticked by default: another installed program has the same name and may use this key. A backup is saved first; undo it in Change history.",
                            )
                        } else {
                            t(
                                "Najpierw zapiszę kopię zapasową; cofniesz to w Historii zmian.",
                                "A backup is saved first; undo it in Change history.",
                            )
                        },
                    });
                }
            }
            for (view, label) in [(KEY_WOW64_64KEY, ""), (KEY_WOW64_32KEY, r"WOW6432Node\")] {
                let ok = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(p, KEY_READ | view).is_ok();
                let full = format!(r"HKEY_LOCAL_MACHINE\{}", p.replacen(r"Software\", &format!(r"SOFTWARE\{label}"), 1));
                if ok && !out.iter().any(|i| i.path.eq_ignore_ascii_case(&full)) {
                    out.push(Item {
                        id: format!("reg|{full}"),
                        kind: "reg".into(),
                        path: full,
                        size: 0,
                        can_remove: false,
                        default_on: false,
                        note: t(
                            "Wspólne dla wszystkich użytkowników: usunięcie wymaga uprawnień administratora, więc Bolid tylko to pokazuje.",
                            "Shared by all users: removing it needs admin rights, so Bolid only shows it.",
                        ),
                    });
                }
            }
        }
        out
    }

    /// Send a folder to the Recycle Bin.
    pub fn recycle(path: &str) -> bool {
        use windows_sys::Win32::UI::Shell::{
            SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING,
            FO_DELETE, SHFILEOPSTRUCTW,
        };
        // pFrom is a list ending with two NULs.
        let from: Vec<u16> = path.encode_utf16().chain([0, 0]).collect();
        let mut op = SHFILEOPSTRUCTW {
            hwnd: std::ptr::null_mut(),
            wFunc: FO_DELETE,
            pFrom: from.as_ptr(),
            pTo: std::ptr::null(),
            // FOF_WANTNUKEWARNING: if the folder can't go to the Recycle Bin (too big,
            // or the drive has none), Windows asks first instead of deleting it for good.
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING) as u16,
            fAnyOperationsAborted: 0,
            hNameMappings: std::ptr::null_mut(),
            lpszProgressTitle: std::ptr::null(),
        };
        // SAFETY: `from` is double-NUL terminated and outlives the call; other pointers are null.
        let r = unsafe { SHFileOperationW(&mut op) };
        r == 0 && op.fAnyOperationsAborted == 0 && !std::path::Path::new(path).exists()
    }

    /// Export a key under HKCU to a .reg file, then delete it. Returns the backup file.
    pub fn backup_and_delete(full: &str, n: usize) -> Result<String, String> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let sub = full
            .strip_prefix(r"HKEY_CURRENT_USER\")
            .ok_or_else(|| t("Tylko klucze Twojego konta.", "Only keys of your account."))?;
        let dir = crate::fixes::backup_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = dir.join(format!("leftovers-{}-{n}.reg", crate::fixes::now()));
        let out = std::process::Command::new("reg")
            .args(["export", &format!(r"HKCU\{sub}"), &file.display().to_string(), "/y"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() || !file.is_file() {
            return Err(t(
                format!("Nie udało się zapisać kopii {full}, więc go nie usunąłem."),
                format!("Could not back up {full}, so it was not removed."),
            ));
        }
        RegKey::predef(HKEY_CURRENT_USER)
            .delete_subkey_all(sub)
            .map_err(|e| e.to_string())?;
        Ok(file.display().to_string())
    }
}

#[cfg(not(windows))]
mod win {
    use super::*;
    pub fn reg_items(_: &crate::programs::Snapshot) -> Vec<Item> {
        vec![]
    }
    pub fn recycle(_: &str) -> bool {
        false
    }
    pub fn backup_and_delete(_: &str, _: usize) -> Result<String, String> {
        Err(t("To działa tylko w Windows.", "This only works on Windows."))
    }
}

fn snapshot_gone(id: &str) -> Result<crate::programs::Snapshot, String> {
    let snap = crate::programs::snapshot(id).ok_or_else(|| {
        t(
            "Najpierw odinstaluj program przyciskiem „Odinstaluj…” w Bolidzie.",
            "First uninstall the program with Bolid's \"Uninstall…\" button.",
        )
    })?;
    if crate::programs::is_installed(id) {
        return Err(t(
            "Program jest nadal zainstalowany. Poczekaj, aż deinstalator skończy, i spróbuj ponownie.",
            "The program is still installed. Wait for the uninstaller to finish and try again.",
        ));
    }
    Ok(snap)
}

/// Everything the uninstaller left behind, for the user to review.
pub fn scan(id: &str) -> Result<Vec<Item>, String> {
    let snap = snapshot_gone(id)?;
    let mut items = dir_items(&snap);
    items.extend(win::reg_items(&snap));
    Ok(items)
}

/// Remove the items the user ticked (looked up again, never taken from the UI).
pub fn remove(id: &str, picked: &[String]) -> Result<Report, String> {
    crate::fixes::ready()?;
    let snap = snapshot_gone(id)?;
    let items: Vec<Item> = scan(id)?
        .into_iter()
        .filter(|i| i.can_remove && picked.contains(&i.id))
        .collect();
    let mut r = Report::default();
    let mut undo = vec![];
    for (n, i) in items.iter().enumerate() {
        match i.kind.as_str() {
            "dir" => {
                if win::recycle(&i.path) {
                    r.dirs += 1;
                    crate::fixes::log(&format!("LEFTOVER to Recycle Bin: {}", i.path));
                } else {
                    r.failed.push(i.path.clone());
                }
            }
            _ => match win::backup_and_delete(&i.path, n) {
                Ok(file) => {
                    r.keys += 1;
                    crate::fixes::log(&format!("LEFTOVER key removed: {} (backup {file})", i.path));
                    undo.push(crate::fixes::Undo::RegImport { file });
                }
                Err(e) => r.failed.push(format!("{}: {e}", i.path)),
            },
        }
    }
    if !undo.is_empty() {
        crate::fixes::record_done(
            &format!("leftovers:{id}:{}", crate::fixes::now()),
            t(format!("Resztki po: {}", snap.name), format!("Leftovers of: {}", snap.name)),
            t(format!("Klucze rejestru: {}", r.keys), format!("Registry keys: {}", r.keys)),
            t("Usunięte (jest kopia zapasowa)", "Removed (backup saved)"),
            undo,
        )?;
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_names() {
        assert_eq!(clean_name("7-Zip 24.08 (x64)"), "7-Zip");
        assert_eq!(clean_name("Mozilla Firefox (x64 pl)"), "Mozilla Firefox");
        assert_eq!(clean_name("Discord"), "Discord");
        assert_eq!(clean_name("VLC media player v3.0.21"), "VLC media player");
        assert_eq!(clean_name("2048"), "2048");
    }

    #[test]
    fn spots_names_shared_with_installed_programs() {
        let installed = vec!["Python 3.12.1 (64-bit)".to_string(), "Discord".to_string()];
        assert!(shared_with_installed("Python", &installed));
        assert!(shared_with_installed("discord", &installed));
        assert!(!shared_with_installed("Spotify", &installed));
        assert!(!shared_with_installed("Py", &installed));
    }

    #[test]
    fn skips_generic_and_short_names() {
        let c = candidates("Steam", r"C:\Program Files (x86)\Steam");
        assert!(c.is_empty());
        let c = candidates("Foo", "");
        assert!(c.is_empty());
        let c = candidates("Discord", r"C:\Users\a\AppData\Local\Discord");
        assert_eq!(c, vec!["Discord".to_string()]);
    }

    #[cfg(windows)] // Windows paths
    #[test]
    fn install_folder_needs_a_specific_name() {
        assert!(!install_dir_ok(Path::new(r"C:\Users\a\AppData\Local\Microsoft")));
        assert!(!install_dir_ok(Path::new(r"D:\Games")));
        assert!(!install_dir_ok(Path::new(r"C:\Users\a\AppData\Local\Programs")));
        assert!(install_dir_ok(Path::new(r"C:\Program Files\Discord")));
    }

    #[cfg(windows)] // Windows paths
    #[test]
    fn protects_shared_and_system_folders() {
        let bases = vec![PathBuf::from(r"C:\Program Files")];
        let protected = vec![PathBuf::from(r"C:\Windows"), PathBuf::from(r"C:\Users\a"), PathBuf::from(r"C:\Users\a\Documents")];
        let others = vec![PathBuf::from(r"C:\Program Files\Vendor\Other")];
        assert!(safe_dir(Path::new(r"C:\Program Files\Foo"), &bases, &protected, &others));
        assert!(!safe_dir(Path::new(r"C:\Program Files"), &bases, &protected, &others));
        assert!(!safe_dir(Path::new(r"C:\Program Files\Vendor"), &bases, &protected, &others));
        assert!(!safe_dir(Path::new(r"C:\Users\a\Documents"), &bases, &protected, &others));
        assert!(!safe_dir(Path::new(r"C:\Users"), &bases, &protected, &others));
        assert!(!safe_dir(Path::new(r"C:\Games"), &bases, &protected, &others));
        assert!(safe_dir(Path::new(r"D:\Games\Foo"), &bases, &protected, &others));
    }
}
