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
];

/// Is this executable path a game (and not a launcher or helper)?
pub fn is_game_path(path: &str) -> bool {
    let p = path.to_lowercase().replace('/', "\\");
    let name = p.rsplit('\\').next().unwrap_or("");
    p.ends_with(".exe")
        && GAME_FOLDERS.iter().any(|f| p.contains(f))
        && !NOT_GAME_FOLDERS.iter().any(|f| p.contains(f))
        && !NOT_GAMES.contains(&name)
        && !name.contains("launcher")
        && !name.contains("crash")
        && !name.contains("anticheat")
}

/// A running game: (pid, exe name, full path). Picks the one using most memory.
pub fn running_game() -> Option<(u32, String, String)> {
    use sysinfo::{ProcessesToUpdate, System};
    let Ok(mut sys) = System::new() else {
        return None;
    };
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

/// Every running game process: (pid, exe name in lower case). `sys` is kept by
/// the caller, so asking again every few seconds stays cheap.
pub fn running_games(sys: &mut sysinfo::System) -> Vec<(u32, String)> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    sys.processes()
        .values()
        .filter(|p| p.exe().is_some_and(|e| is_game_path(&e.to_string_lossy())))
        .map(|p| (p.pid().as_u32(), p.name().to_string_lossy().to_lowercase()))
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
    use super::is_game_path;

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
