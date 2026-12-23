//! Installed games, read from the launchers' own files (Steam, Epic, GOG).
//! Only reads. The one change offered here is which graphics card Windows
//! should use for a game: the same per-user setting as Settings → System →
//! Display → Graphics, saved with its old value and undoable.

use crate::i18n::t;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Game {
    /// "steam:730", "epic:Fortnite", "gog:1207658924".
    pub id: String,
    pub name: String,
    pub launcher: &'static str,
    pub path: String,
    /// Size in bytes, when the launcher records it.
    pub size: Option<u64>,
    /// "SSD", "HDD" or "" when unknown.
    pub drive: String,
    /// Windows graphics preference recorded for an exe of this game:
    /// 0 = let Windows decide, 1 = power saving, 2 = high performance.
    pub gpu_pref: Option<u32>,
    /// Bolid set the graphics preference and it can be undone in the history.
    pub changed: bool,
    /// Added by hand: the exact program. Launchers only tell the folder.
    pub exe: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Games {
    pub games: Vec<Game>,
    /// Graphics adapters in this PC.
    pub gpus: Vec<String>,
    /// More than one real graphics card: choosing one per game makes sense.
    pub can_choose_gpu: bool,
}

/// What setting the graphics card for a game would change.
#[derive(Debug, Clone, Serialize)]
pub struct GpuPreview {
    pub exe: String,
    pub before: String,
    pub after: String,
}

/// Id of the recorded change for a game's graphics preference.
pub fn change_id(game_id: &str) -> String {
    format!("gpu_pref:{game_id}")
}

/* ---------- Steam's text format (VDF / ACF) ---------- */

#[derive(Debug, PartialEq)]
enum Tok {
    Str(String),
    Open,
    Close,
}

fn tokens(text: &str) -> Vec<Tok> {
    let mut out = vec![];
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            '"' => {
                let mut s = String::new();
                while let Some(c) = it.next() {
                    match c {
                        '\\' => {
                            if let Some(n) = it.next() {
                                s.push(match n {
                                    'n' => '\n',
                                    't' => '\t',
                                    other => other,
                                });
                            }
                        }
                        '"' => break,
                        other => s.push(other),
                    }
                }
                out.push(Tok::Str(s));
            }
            '/' if it.peek() == Some(&'/') => {
                // Comment to the end of the line.
                for c in it.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Every value stored under `key` (at any depth), in order.
pub fn vdf_values(text: &str, key: &str) -> Vec<String> {
    let toks = tokens(text);
    let mut out = vec![];
    let mut i = 0;
    // Keys and values alternate inside a block; a key followed by `{` opens a sub-block.
    while i + 1 < toks.len() {
        match (&toks[i], &toks[i + 1]) {
            (Tok::Str(k), Tok::Str(v)) => {
                if k.eq_ignore_ascii_case(key) {
                    out.push(v.clone());
                }
                i += 2;
            }
            _ => i += 1,
        }
    }
    out
}

fn vdf_first(text: &str, key: &str) -> Option<String> {
    vdf_values(text, key).into_iter().next()
}

/* ---------- Graphics preference value ---------- */

/// "SwapEffectUpgradeEnable=1;GpuPreference=2;" -> Some(2)
pub fn parse_gpu_pref(settings: &str) -> Option<u32> {
    settings.split(';').find_map(|p| {
        let (k, v) = p.split_once('=')?;
        k.trim().eq_ignore_ascii_case("GpuPreference").then(|| v.trim().parse().ok())?
    })
}

/// Set GpuPreference in the settings string, keeping everything else.
pub fn set_gpu_pref(settings: &str, pref: u32) -> String {
    let mut parts: Vec<String> = settings
        .split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .filter(|p| p.split_once('=').map(|(k, _)| !k.trim().eq_ignore_ascii_case("GpuPreference")).unwrap_or(true))
        .map(String::from)
        .collect();
    parts.push(format!("GpuPreference={pref};"));
    parts.iter().map(|p| if p.ends_with(';') { p.clone() } else { format!("{p};") }).collect()
}

pub fn pref_name(pref: Option<u32>) -> String {
    match pref {
        Some(2) => t("Wysoka wydajność (mocna karta)", "High performance (powerful GPU)"),
        Some(1) => t("Oszczędzanie energii (słabsza karta)", "Power saving (weaker GPU)"),
        _ => t("Windows decyduje sam", "Let Windows decide"),
    }
}

/* ---------- Picking the game's main exe ---------- */

/// Parts of exe names that are never the game itself.
const NOT_GAME_EXE: &[&str] = &[
    "unins", "setup", "redist", "vcredist", "vc_redist", "dxsetup", "dxwebsetup", "crash", "report", "anticheat",
    "battleye", "beservice", "launcher", "helper", "updater", "installer", "prereq", "cefprocess", "webhelper",
    "touchup", "cleanup", "dotnet", "directx", "ndp4", "oalinst", "physx", "uploader", "benchmark",
];

const SKIP_DIRS: &[&str] = &["_commonredist", "redist", "redistributables", "directx", "__installer", "installers", "prerequisites", "support", "_redist"];

/// Is this exe file name possibly the game (not a helper)?
pub fn could_be_game_exe(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".exe") && !NOT_GAME_EXE.iter().any(|x| n.contains(x))
}

/// The largest plausible exe under the game's folder. Games keep the real
/// program deep inside (e.g. Unreal: Game\Binaries\Win64\Game-Win64-Shipping.exe),
/// and it is almost always the biggest exe there.
pub fn main_exe(dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(u64, PathBuf)> = None;
    let mut seen = 0usize;
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > 40_000 {
                return best.map(|b| b.1);
            }
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().to_string();
            if ft.is_dir() {
                if depth < 5 && !SKIP_DIRS.contains(&name.to_ascii_lowercase().as_str()) {
                    stack.push((e.path(), depth + 1));
                }
            } else if ft.is_file() && could_be_game_exe(&name) {
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                if best.as_ref().is_none_or(|b| size > b.0) {
                    best = Some((size, e.path()));
                }
            }
        }
    }
    best.map(|b| b.1)
}

/* ---------- Drive type for a path ---------- */

fn drive_kind(path: &str, disks: &[(String, String)]) -> String {
    let p = path.to_lowercase();
    disks
        .iter()
        .filter(|(mount, _)| !mount.is_empty() && p.starts_with(&mount.to_lowercase()))
        .max_by_key(|(mount, _)| mount.len())
        .map(|(_, k)| k.clone())
        .unwrap_or_default()
}

fn disk_kinds() -> Vec<(String, String)> {
    use sysinfo::{DiskKind, Disks};
    Disks::new_with_refreshed_list()
        .map(|d| {
            d.iter()
                .map(|d| {
                    let kind = match d.kind() {
                        DiskKind::SSD => "SSD",
                        DiskKind::HDD => "HDD",
                        _ => "",
                    };
                    (d.mount_point().display().to_string(), kind.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

/* ---------- Listing ---------- */

/// Launcher name of games the user added by hand (the page translates it).
pub const OWN: &str = "own";

fn own(g: &crate::settings::OwnGame) -> Game {
    let folder = g.path.rsplit_once(['\\', '/']).map_or(g.path.as_str(), |(d, _)| d);
    Game {
        id: format!("{OWN}:{}", g.path.to_lowercase()),
        name: g.name.clone(),
        launcher: OWN,
        path: folder.to_string(),
        size: None,
        drive: String::new(),
        gpu_pref: None,
        changed: false,
        exe: Some(g.path.clone()),
    }
}

/// Where Epic and GOG put their games: (folder, name). Reads only the
/// launchers' lists, never the game folders, so no sleeping drive wakes up.
/// Steam is not needed: all its libraries share one folder pattern.
pub fn install_folders() -> Vec<(String, String)> {
    platform::folders()
}

/// Count this running program as a game from now on.
pub fn add(path: &str) -> Result<(), String> {
    let candidates = crate::checks::game_priority::candidates();
    let Some((path, exe)) = candidates.into_iter().find(|c| c.0.eq_ignore_ascii_case(path)) else {
        return Err(t("Ten program już nie działa. Uruchom grę i spróbuj jeszcze raz.", "This program is no longer running. Start the game and try again."));
    };
    let name = exe.strip_suffix(".exe").unwrap_or(&exe).to_string();
    crate::settings::update(|s| s.games.push(crate::settings::OwnGame { name, path }))?;
    crate::checks::game_priority::refresh_known(true);
    Ok(())
}

/// Take a game added by hand off the list. The program itself stays.
pub fn forget(id: &str) -> Result<(), String> {
    crate::settings::update(|s| s.games.retain(|g| own(g).id != id))?;
    crate::checks::game_priority::refresh_known(true);
    Ok(())
}

/// Installed games with the drive they are on. Cheap: reads launcher files only.
pub fn list_basic() -> Vec<Game> {
    let disks = disk_kinds();
    let mut games = platform::find();
    games.extend(crate::settings::get().games.into_iter().map(|g| own(&g)));
    for g in &mut games {
        g.drive = drive_kind(&g.path, &disks);
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    games.dedup_by(|a, b| a.path.eq_ignore_ascii_case(&b.path) && a.exe == b.exe);
    games
}

pub fn list() -> Games {
    crate::checks::game_priority::refresh_known(true);
    let mut games = list_basic();
    let prefs = platform::gpu_prefs();
    for g in &mut games {
        let dir = format!("{}\\", g.path.trim_end_matches('\\').to_lowercase());
        g.gpu_pref = prefs
            .iter()
            .find(|(exe, _)| exe.to_lowercase().starts_with(&dir))
            .and_then(|(_, v)| parse_gpu_pref(v));
        g.changed = crate::fixes::is_applied(&change_id(&g.id));
    }
    let gpus = platform::gpus();
    let real = gpus.iter().filter(|g| !is_virtual_gpu(g)).count();
    Games {
        games,
        can_choose_gpu: real >= 2,
        gpus,
    }
}

/// Remote-desktop and placeholder adapters that are not real graphics cards.
pub fn is_virtual_gpu(name: &str) -> bool {
    let n = name.to_lowercase();
    ["basic display", "basic render", "virtual", "parsec", "remote", "citrix", "vmware", "hyper-v", "idd"]
        .iter()
        .any(|x| n.contains(x))
}

fn find_game(id: &str) -> Result<Game, String> {
    list_basic()
        .into_iter()
        .find(|g| g.id == id)
        .ok_or_else(|| t("Nie znaleziono tej gry.", "Game not found."))
}

/// Which exe would get the setting, and what changes.
pub fn gpu_preview(id: &str) -> Result<GpuPreview, String> {
    let g = find_game(id)?;
    let exe = g.exe.map(PathBuf::from).or_else(|| main_exe(Path::new(&g.path))).ok_or_else(|| {
        t(
            "Nie znalazłem pliku .exe tej gry. Ustaw kartę ręcznie w Ustawienia → System → Ekran → Grafika.",
            "Could not find this game's .exe. Set the GPU by hand in Settings → System → Display → Graphics.",
        )
    })?;
    let exe = exe.display().to_string();
    let current = platform::gpu_pref_of(&exe).as_deref().and_then(parse_gpu_pref);
    Ok(GpuPreview {
        before: pref_name(current),
        after: pref_name(Some(2)),
        exe,
    })
}

/// Tell Windows to run the game on the powerful graphics card. Recorded and undoable.
pub fn set_high_performance(id: &str) -> Result<(), String> {
    let g = find_game(id)?;
    let p = gpu_preview(id)?;
    platform::set_pref(&change_id(&g.id), &g.name, &p)
}

#[cfg(windows)]
mod platform {
    use super::{vdf_first, vdf_values, Game, GpuPreview};
    use crate::i18n::t;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    const PREFS: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";

    pub fn find() -> Vec<Game> {
        let mut out = steam();
        out.extend(epic().into_iter().chain(gog()).filter(|g| std::path::Path::new(&g.path).is_dir()));
        out
    }

    pub fn folders() -> Vec<(String, String)> {
        epic().into_iter().chain(gog()).map(|g| (g.path, g.name)).collect()
    }

    fn steam() -> Vec<Game> {
        let Some(root) = crate::checks::reg_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath") else {
            return vec![];
        };
        let root = root.replace('/', "\\");
        let mut libs = vec![root.clone()];
        if let Ok(txt) = std::fs::read_to_string(format!(r"{root}\steamapps\libraryfolders.vdf")) {
            for p in vdf_values(&txt, "path") {
                if !libs.iter().any(|l| l.eq_ignore_ascii_case(&p)) {
                    libs.push(p);
                }
            }
        }
        let mut out = vec![];
        for lib in libs {
            let apps = format!(r"{lib}\steamapps");
            let Ok(rd) = std::fs::read_dir(&apps) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                    continue;
                }
                let Ok(txt) = std::fs::read_to_string(e.path()) else { continue };
                let (Some(appid), Some(title), Some(dir)) = (vdf_first(&txt, "appid"), vdf_first(&txt, "name"), vdf_first(&txt, "installdir")) else {
                    continue;
                };
                // Steamworks Common Redistributables and other tools.
                if appid == "228980" || title.to_lowercase().contains("redistributable") {
                    continue;
                }
                let path = format!(r"{apps}\common\{dir}");
                if !std::path::Path::new(&path).is_dir() {
                    continue;
                }
                out.push(Game {
                    id: format!("steam:{appid}"),
                    name: title,
                    launcher: "Steam",
                    path,
                    size: vdf_first(&txt, "SizeOnDisk").and_then(|s| s.parse().ok()),
                    drive: String::new(),
                    gpu_pref: None,
                    changed: false,
                    exe: None,
                });
            }
        }
        out
    }

    fn epic() -> Vec<Game> {
        let base = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());
        let dir = format!(r"{base}\Epic\EpicGamesLauncher\Data\Manifests");
        let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
        let mut out = vec![];
        for e in rd.flatten() {
            if !e.file_name().to_string_lossy().to_lowercase().ends_with(".item") {
                continue;
            }
            let Ok(txt) = std::fs::read_to_string(e.path()) else { continue };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) else { continue };
            let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
            let (Some(name), Some(path), Some(app)) = (s("DisplayName"), s("InstallLocation"), s("AppName")) else {
                continue;
            };
            // Skip engine versions and plugins; keep entries marked as games (or unmarked).
            let cats: Vec<String> = v
                .get("AppCategories")
                .and_then(|c| c.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_lowercase)).collect())
                .unwrap_or_default();
            if !cats.is_empty() && !cats.iter().any(|c| c == "games") {
                continue;
            }
            out.push(Game {
                id: format!("epic:{app}"),
                name,
                launcher: "Epic",
                path: path.replace('/', "\\"),
                size: v.get("InstallSize").and_then(|x| x.as_u64()),
                drive: String::new(),
                gpu_pref: None,
                changed: false,
                exe: None,
            });
        }
        out
    }

    fn gog() -> Vec<Game> {
        let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\WOW6432Node\GOG.com\Games") else {
            return vec![];
        };
        let mut out = vec![];
        for id in key.enum_keys().flatten() {
            let Ok(k) = key.open_subkey(&id) else { continue };
            let (Ok(name), Ok(path)) = (k.get_value::<String, _>("gameName"), k.get_value::<String, _>("path")) else {
                continue;
            };
            out.push(Game {
                id: format!("gog:{id}"),
                name,
                launcher: "GOG",
                path,
                size: None,
                drive: String::new(),
                gpu_pref: None,
                changed: false,
                exe: None,
            });
        }
        out
    }

    /// Every per-app graphics setting: (exe path, settings string).
    pub fn gpu_prefs() -> Vec<(String, String)> {
        let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(PREFS) else {
            return vec![];
        };
        k.enum_values()
            .flatten()
            .filter(|(name, _)| name.contains('\\'))
            .map(|(name, v)| (name, v.to_string()))
            .collect()
    }

    pub fn gpu_pref_of(exe: &str) -> Option<String> {
        crate::checks::reg_string(HKEY_CURRENT_USER, PREFS, exe)
    }

    pub fn set_pref(id: &str, game: &str, p: &GpuPreview) -> Result<(), String> {
        let current = gpu_pref_of(&p.exe).unwrap_or_default();
        let new = super::set_gpu_pref(&current, 2);
        crate::fixes::apply_reg_change(
            id,
            t(format!("Karta graficzna dla gry: {game}"), format!("Graphics card for: {game}")),
            p.before.clone(),
            p.after.clone(),
            PREFS,
            &p.exe,
            crate::fixes::RegVal::String(new),
        )
        .map(|_| ())
    }

    pub fn gpus() -> Vec<String> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct G {
            name: Option<String>,
        }
        crate::checks::wmi()
            .ok()
            .and_then(|c| c.raw_query::<G>("SELECT Name FROM Win32_VideoController").ok())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|g| g.name)
            .collect()
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{Game, GpuPreview};
    pub fn find() -> Vec<Game> {
        vec![]
    }
    pub fn folders() -> Vec<(String, String)> {
        vec![]
    }
    pub fn gpu_prefs() -> Vec<(String, String)> {
        vec![]
    }
    pub fn gpu_pref_of(_: &str) -> Option<String> {
        None
    }
    pub fn set_pref(_: &str, _: &str, _: &GpuPreview) -> Result<(), String> {
        Err(crate::i18n::t("To działa tylko w Windows.", "This only works on Windows."))
    }
    pub fn gpus() -> Vec<String> {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_steam_library_folders() {
        let txt = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"apps" { "228980" "1" }
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}"#;
        assert_eq!(vdf_values(txt, "path"), vec![r"C:\Program Files (x86)\Steam", r"D:\SteamLibrary"]);
    }

    #[test]
    fn reads_app_manifest() {
        let txt = r#""AppState" { "appid" "730" "name" "Counter-Strike 2" "installdir" "Counter-Strike Global Offensive" "SizeOnDisk" "35000000000" }"#;
        assert_eq!(vdf_first(txt, "name").as_deref(), Some("Counter-Strike 2"));
        assert_eq!(vdf_first(txt, "installdir").as_deref(), Some("Counter-Strike Global Offensive"));
        assert_eq!(vdf_first(txt, "SizeOnDisk").as_deref(), Some("35000000000"));
    }

    #[test]
    fn gpu_pref_round_trip() {
        assert_eq!(parse_gpu_pref("SwapEffectUpgradeEnable=1;GpuPreference=2;"), Some(2));
        assert_eq!(parse_gpu_pref(""), None);
        assert_eq!(set_gpu_pref("", 2), "GpuPreference=2;");
        assert_eq!(set_gpu_pref("SwapEffectUpgradeEnable=1;GpuPreference=1;", 2), "SwapEffectUpgradeEnable=1;GpuPreference=2;");
    }

    #[test]
    fn skips_helper_exes() {
        assert!(could_be_game_exe("Cyberpunk2077.exe"));
        assert!(could_be_game_exe("Game-Win64-Shipping.exe"));
        assert!(!could_be_game_exe("UnityCrashHandler64.exe"));
        assert!(!could_be_game_exe("unins000.exe"));
        assert!(!could_be_game_exe("vc_redist.x64.exe"));
        assert!(!could_be_game_exe("EasyAntiCheat_Setup.exe"));
        assert!(!could_be_game_exe("readme.txt"));
    }

    #[test]
    fn picks_largest_exe() {
        let dir = std::env::temp_dir().join(format!("bolid-games-{}", std::process::id()));
        let deep = dir.join("Game").join("Binaries").join("Win64");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(dir.join("_CommonRedist")).unwrap();
        std::fs::write(dir.join("Game.exe"), vec![0u8; 100]).unwrap();
        std::fs::write(deep.join("Game-Win64-Shipping.exe"), vec![0u8; 5000]).unwrap();
        std::fs::write(dir.join("_CommonRedist").join("big.exe"), vec![0u8; 9000]).unwrap();
        std::fs::write(dir.join("UnityCrashHandler64.exe"), vec![0u8; 9000]).unwrap();
        let exe = main_exe(&dir).unwrap();
        assert!(exe.ends_with("Game-Win64-Shipping.exe"), "{exe:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_drive_for_path() {
        let disks = vec![("C:\\".to_string(), "SSD".to_string()), ("D:\\".to_string(), "HDD".to_string())];
        assert_eq!(drive_kind(r"D:\SteamLibrary\steamapps\common\X", &disks), "HDD");
        assert_eq!(drive_kind(r"c:\games\y", &disks), "SSD");
        assert_eq!(drive_kind(r"E:\z", &disks), "");
    }
}
