//! Priority of a running game. If a game from a known library folder (Steam,
//! Epic, GOG, Xbox, Riot, Battle.net, EA, Ubisoft) is running, Bolid can raise
//! its CPU priority to "High". It resets by itself when the game closes.

use super::{t, Category, CheckResult, Status};

const ID: &str = "game_priority";
const CAT: Category = Category::Programs;

fn title() -> String {
    t("Priorytet uruchomionej gry", "Priority of the running game")
}

/// Folders where launchers install games. Lower-case, backslashes.
const GAME_FOLDERS: &[&str] = &[
    r"\steamapps\common\",
    r"\epic games\",
    r"\gog galaxy\games\",
    r"\gog games\",
    r"\xboxgames\",
    r"\riot games\",
    r"\battle.net\",
    r"\ea games\",
    r"\ubisoft game launcher\games\",
];

/// Launchers and helpers that live in those folders but are not the game.
const NOT_GAMES: &[&str] = &[
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "epicwebhelper.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "riotclientuxrender.exe",
    "leagueclient.exe",
    "leagueclientux.exe",
    "leagueclientuxrender.exe",
    "battle.net.exe",
    "agent.exe",
    "eadesktop.exe",
    "upc.exe",
    "ubisoftconnect.exe",
    "crashreportclient.exe",
    "unitycrashhandler64.exe",
    "easyanticheat.exe",
    "easyanticheat_eos.exe",
    "beservice.exe",
];

/// A folder a launcher says a game is installed in, lower-case, ending with a
/// backslash. Finds games outside the usual folders (e.g. Epic in D:\Gry\X).
#[derive(Debug, Clone, PartialEq)]
pub struct Root {
    pub dir: String,
    pub name: String,
}

/// What counts as a game besides `GAME_FOLDERS`.
#[derive(Debug, Clone, Default)]
pub struct Known {
    pub roots: Vec<Root>,
    /// Programs the user added by hand: (full path in lower case, name).
    pub added: Vec<(String, String)>,
}

static KNOWN: std::sync::RwLock<Known> = std::sync::RwLock::new(Known { roots: vec![], added: vec![] });
static READ_AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Read the launchers' lists again: at most every ten minutes, so looking for
/// games every few seconds only reads memory. `now` skips the wait.
pub fn refresh_known(now: bool) {
    let mut at = READ_AT.lock().unwrap_or_else(|e| e.into_inner());
    if !now && at.is_some_and(|t| t.elapsed().as_secs() < 600) {
        return;
    }
    *at = Some(std::time::Instant::now());
    let new = Known {
        roots: crate::games::install_folders().into_iter().filter_map(|(dir, name)| root(&dir, &name)).collect(),
        added: crate::settings::get().games.into_iter().map(|g| (normal(&g.path), g.name)).collect(),
    };
    *KNOWN.write().unwrap_or_else(|e| e.into_inner()) = new;
}

fn normal(path: &str) -> String {
    path.trim().to_lowercase().replace('/', "\\")
}

/// A whole drive, a Windows folder or a user's own folder is not one game's
/// folder, whatever the launcher's file says.
fn root(dir: &str, name: &str) -> Option<Root> {
    let d = normal(dir);
    let d = d.trim_end_matches('\\');
    let parts: Vec<&str> = d.split('\\').collect();
    let drive = parts[0].len() == 2 && parts[0].ends_with(':');
    let too_wide = match parts.get(1..).unwrap_or_default() {
        [] => true,
        ["windows", ..] => true,
        [one] => ["program files", "program files (x86)", "programdata", "users", ""].contains(one),
        ["users", _] => true,
        ["users", _, "desktop" | "documents" | "downloads" | "appdata"] => true,
        ["users", _, "appdata", _] => true,
        _ => false,
    };
    (drive && !too_wide).then(|| Root { dir: format!("{d}\\"), name: name.to_string() })
}

/// Launchers with their own folder, and programs sold on Steam that are not
/// games. Some run all day (Wallpaper Engine, Riot Client in the tray), so they
/// must never count as a running game.
const NOT_GAME_FOLDERS: &[&str] = &[
    r"\riot games\riot client\",
    r"\common\wallpaper_engine\",
    r"\common\steamvr\",
    r"\common\steamworks shared\",
    r"\common\lossless scaling\",
    r"\common\soundpad\",
    r"\common\obs studio\",
    r"\common\blender\",
    r"\common\aseprite\",
    r"\common\krita\",
    r"\common\displayfusion\",
    r"\common\vtube studio\",
    r"\common\borderless gaming\",
    r"\epic games\launcher\",
    // Unreal Engine itself, installed by the Epic launcher.
    r"\epic games\ue_",
];

/// Is this executable path a game (and not a launcher or helper)?
pub fn is_game_path(path: &str) -> bool {
    is_game(path, &KNOWN.read().unwrap_or_else(|e| e.into_inner()))
}

fn is_game(path: &str, known: &Known) -> bool {
    let p = normal(path);
    // The user's own word beats every rule below.
    if known.added.iter().any(|(a, _)| *a == p) {
        return true;
    }
    let name = p.rsplit('\\').next().unwrap_or("");
    p.ends_with(".exe")
        && (GAME_FOLDERS.iter().any(|f| p.contains(f)) || known.roots.iter().any(|r| p.starts_with(&r.dir)))
        && !NOT_GAME_FOLDERS.iter().any(|f| p.contains(f))
        && !NOT_GAMES.contains(&name)
        && !name.contains("launcher")
        && !name.contains("crash")
        && !name.contains("anticheat")
}

/// A name people recognize: the launcher's, or the game's folder on Steam,
/// otherwise the exe without ".exe".
pub fn game_name(path: &str) -> String {
    name_of(path, &KNOWN.read().unwrap_or_else(|e| e.into_inner()))
}

fn name_of(path: &str, known: &Known) -> String {
    let p = normal(path);
    if let Some((_, name)) = known.added.iter().find(|(a, _)| *a == p) {
        return name.clone();
    }
    if let Some(r) = known.roots.iter().find(|r| p.starts_with(&r.dir)) {
        return r.name.clone();
    }
    const STEAM: &str = r"\steamapps\common\";
    // Lower-casing may change the length of some letters, so cut the original
    // by characters from parts, not by byte position.
    let original = path.replace('/', "\\");
    let parts: Vec<&str> = original.split('\\').collect();
    if p.contains(STEAM) {
        let common = parts.windows(2).position(|w| w[0].eq_ignore_ascii_case("steamapps") && w[1].eq_ignore_ascii_case("common"));
        if let Some(name) = common.and_then(|i| parts.get(i + 2)) {
            return name.to_string();
        }
    }
    let exe = parts.last().copied().unwrap_or(path);
    exe.strip_suffix(".exe").or_else(|| exe.strip_suffix(".EXE")).unwrap_or(exe).to_string()
}

/// Programs with a window that the user could add as a game: (path, name).
/// Windows' own programs, browsers and common background apps are left out.
pub fn candidates() -> Vec<(String, String)> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let Ok(mut sys) = System::new() else {
        return vec![];
    };
    refresh_known(false);
    let windows = window_pids();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet));
    let me = std::process::id();
    let mut out: Vec<(String, String)> = sys
        .processes()
        .values()
        .filter(|p| p.pid().as_u32() != me && windows.contains(&p.pid().as_u32()))
        .filter_map(|p| p.exe().map(|e| e.to_string_lossy().to_string()))
        .filter(|path| may_be_added(path) && !is_game_path(path))
        .map(|path| (path.clone(), path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string()))
        .collect();
    out.sort_by_key(|c| c.1.to_lowercase());
    out.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
    out
}

fn may_be_added(path: &str) -> bool {
    let p = normal(path);
    let name = p.rsplit('\\').next().unwrap_or("");
    let windows = p.split('\\').nth(1) == Some("windows");
    p.ends_with(".exe")
        && !windows
        && !NOT_GAMES.contains(&name)
        && !super::background::KNOWN_OPTIONAL.contains(&name)
        && !["discord.exe", "bolid.exe", "msedgewebview2.exe"].contains(&name)
}

/// Processes that show a window with a title.
#[cfg(windows)]
fn window_pids() -> Vec<u32> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible};
    unsafe extern "system" fn each(w: HWND, list: LPARAM) -> i32 {
        // SAFETY: `list` is the Vec below, which outlives EnumWindows.
        unsafe {
            if IsWindowVisible(w) != 0 && GetWindowTextLengthW(w) > 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(w, &mut pid);
                (*(list as *mut Vec<u32>)).push(pid);
            }
        }
        1
    }
    let mut pids: Vec<u32> = vec![];
    // SAFETY: the callback only runs during this call.
    unsafe {
        EnumWindows(Some(each), &mut pids as *mut Vec<u32> as LPARAM);
    }
    pids
}

#[cfg(not(windows))]
fn window_pids() -> Vec<u32> {
    vec![]
}

/// A running game: (pid, exe name, full path). Picks the one using most memory.
pub fn running_game() -> Option<(u32, String, String)> {
    use sysinfo::{ProcessesToUpdate, System};
    let Ok(mut sys) = System::new() else {
        return None;
    };
    refresh_known(false);
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .filter_map(|p| {
            let path = p.exe()?.to_string_lossy().to_string();
            is_game_path(&path).then(|| {
                (
                    p.memory(),
                    p.pid().as_u32(),
                    p.name().to_string_lossy().to_string(),
                    path,
                )
            })
        })
        .max_by_key(|g| g.0)
        .map(|(_, pid, name, path)| (pid, name, path))
}

/// A running game process.
#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    pub pid: u32,
    /// Exe name in lower case.
    pub exe: String,
    pub path: String,
}

/// Every running game process. `sys` is kept by
/// the caller, so asking again every few seconds stays cheap.
pub fn running_games(sys: &mut sysinfo::System) -> Vec<Running> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    refresh_known(false);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    sys.processes()
        .values()
        .filter_map(|p| {
            let path = p.exe()?.to_string_lossy().to_string();
            is_game_path(&path).then(|| Running {
                pid: p.pid().as_u32(),
                exe: p.name().to_string_lossy().to_lowercase(),
                path,
            })
        })
        .collect()
}

#[cfg(windows)]
pub mod priority {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        GetPriorityClass, OpenProcess, SetPriorityClass, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_INFORMATION,
    };

    pub const NORMAL: u32 = 0x20;
    pub const HIGH: u32 = 0x80;

    pub fn get(pid: u32) -> Option<u32> {
        // SAFETY: handle is checked and closed.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let c = GetPriorityClass(h);
            CloseHandle(h);
            (c != 0).then_some(c)
        }
    }

    pub fn set(pid: u32, class: u32) -> bool {
        // SAFETY: handle is checked and closed.
        unsafe {
            let h = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
            if h.is_null() {
                return false;
            }
            let ok = SetPriorityClass(h, class) != 0;
            CloseHandle(h);
            ok
        }
    }
}

#[cfg(windows)]
pub fn priority_name(class: u32) -> String {
    match class {
        0x40 => t("Niski", "Low"),
        0x4000 => t("Poniżej normalnego", "Below normal"),
        0x20 => t("Normalny", "Normal"),
        0x8000 => t("Powyżej normalnego", "Above normal"),
        0x80 => t("Wysoki", "High"),
        0x100 => t("Czasu rzeczywistego", "Realtime"),
        _ => t("Nieznany", "Unknown"),
    }
}

fn details() -> String {
    t(
        "Wyższy priorytet sprawia, że gdy procesor jest zajęty, Windows najpierw obsługuje grę. Pomaga głównie wtedy, gdy w tle coś mocno pracuje (np. pobieranie, kompresja). Na mocnym komputerze bez obciążenia w tle różnica jest niewielka. Nie używamy priorytetu „czasu rzeczywistego”, bo może zawiesić system. Ustawienie znika samo po zamknięciu gry.",
        "Higher priority means that when the CPU is busy, Windows serves the game first. It helps mostly when something heavy runs in the background (downloads, compression). On a strong PC with nothing in the background the difference is small. We never use \"Realtime\" priority because it can freeze the system. The setting goes away when the game closes.",
    )
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    let Some((pid, name, _)) = running_game() else {
        return CheckResult {
            id: ID,
            title: title(),
            category: CAT,
            fixable: false,
            fix: None,
            status: Status::Info,
            found: t("Żadna gra nie jest teraz uruchomiona.", "No game is running right now."),
            recommendation: t(
                "Uruchom grę i kliknij „Sprawdź ponownie”, żeby móc podnieść jej priorytet.",
                "Start a game and click \"Check again\" to raise its priority.",
            ),
            details: details(),
            items: vec![],
        };
    };
    let class = priority::get(pid);
    let low = matches!(class, Some(c) if c == priority::NORMAL || c == 0x40 || c == 0x4000);
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: low,
        fix: None,
        status: if low { Status::Info } else { Status::Ok },
        found: match class {
            Some(c) => t(
                format!("{name}: priorytet {}", priority_name(c)),
                format!("{name}: {} priority", priority_name(c)),
            ),
            None => t(
                format!("{name}: nie da się odczytać priorytetu (gra może być chroniona przez anti-cheat)"),
                format!("{name}: can't read the priority (the game may be protected by anti-cheat)"),
            ),
        },
        recommendation: if low {
            t(
                "Możesz podnieść priorytet gry do „Wysoki”.",
                "You can raise the game's priority to \"High\".",
            )
        } else {
            super::nothing_to_change()
        },
        details: details(),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    let _ = details;
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_games_where_the_launcher_says_they_are() {
        let known = Known {
            roots: [(r"D:/Gry/Alan Wake 2", "Alan Wake 2"), (r"E:\Portal\", "Portal")].iter().filter_map(|(d, n)| root(d, n)).collect(),
            added: vec![(normal(r"C:\Emu\Launcher.exe"), "Emulator".into())],
        };
        assert!(is_game(r"D:\Gry\Alan Wake 2\AlanWake2.exe", &known));
        assert!(!is_game(r"D:\Gry\Alan Wake 2\EOSCrashReporter.exe", &known), "helpers stay out");
        assert!(!is_game(r"D:\Gry\Alan Wake 2 Tools\x.exe", &known), "only the whole folder name");
        assert!(!is_game(r"D:\Gry\Inna\x.exe", &known));
        assert!(is_game(r"c:\emu\launcher.exe", &known), "added by hand");
        assert!(!is_game(r"C:\Emu\other.exe", &known));
        assert!(!is_game(r"C:\Program Files\Epic Games\UE_5.6\Engine\Binaries\Win64\UnrealEditor.exe", &known));
        assert_eq!(name_of(r"D:\Gry\Alan Wake 2\AlanWake2.exe", &known), "Alan Wake 2");
        assert_eq!(name_of(r"C:\Emu\Launcher.exe", &known), "Emulator");
        assert_eq!(name_of(r"C:\S\steamapps\common\ELDEN RING\Game\eldenring.exe", &known), "ELDEN RING");
        assert_eq!(name_of(r"C:\XboxGames\a.exe", &known), "a");
    }

    #[test]
    fn too_wide_folders_are_not_a_game() {
        for d in ["", "D:", r"D:\", r"C:\Windows\System32", r"C:\Program Files", r"C:\Program Files (x86)\", r"C:\Users\Ja", r"C:\Users\Ja\Desktop", r"C:\Users\Ja\AppData\Local", "games"] {
            assert_eq!(root(d, "x"), None, "{d}");
        }
        assert!(root(r"C:\Users\Ja\Desktop\Gra", "x").is_some());
        assert!(may_be_added(r"D:\Emu\emu.exe"));
        assert!(!may_be_added(r"C:\Windows\explorer.exe") && !may_be_added(r"C:\P\chrome.exe"));
    }

    #[test]
    fn detects_games_not_launchers() {
        assert!(is_game_path(r"D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe"));
        assert!(is_game_path(r"C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe"));
        assert!(!is_game_path(r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe"));
        assert!(!is_game_path(r"C:\Program Files (x86)\Steam\steam.exe"));
        assert!(!is_game_path(r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe"));
        assert!(!is_game_path(r"C:\Riot Games\Riot Client\RiotClientElectron\Riot Client.exe"));
        assert!(!is_game_path(r"C:\Riot Games\League of Legends\LeagueClientUx.exe"));
        assert!(is_game_path(r"C:\Riot Games\League of Legends\Game\League of Legends.exe"));
        assert!(!is_game_path(r"C:\Windows\explorer.exe"));
    }
}
