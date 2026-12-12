//! Programs running in the background that commonly eat resources while gaming.
//! Read-only: we only list them. Closing comes in a later version, always with
//! the user's confirmation, and never for system processes.

use super::{CheckResult, Status};
use sysinfo::{ProcessesToUpdate, System};

const ID: &str = "background_apps";
const TITLE: &str = "Programy w tle";
const CAT: &str = "Programy";

/// Apps that are usually safe to close before playing. Lower-case exe names.
/// Discord, Steam etc. are deliberately NOT here: gamers use them while playing.
const KNOWN_OPTIONAL: &[&str] = &[
    "onedrive.exe",
    "teams.exe",
    "ms-teams.exe",
    "spotify.exe",
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "opera.exe",
    "dropbox.exe",
    "googledrivefs.exe",
    "adobe desktop service.exe",
    "creative cloud.exe",
    "epicgameslauncher.exe",
    "eadesktop.exe",
    "ubisoftconnect.exe",
    "skype.exe",
    "zoom.exe",
    "slack.exe",
];

pub fn check() -> CheckResult {
    let Ok(mut sys) = System::new_all() else {
        return CheckResult::unknown(ID, TITLE, CAT, "Nie udało się odczytać listy procesów.");
    };
    sys.refresh_processes(ProcessesToUpdate::All, true);

    // Sum memory per program name (browsers run many processes).
    let mut per_app: std::collections::BTreeMap<String, u64> = Default::default();
    for p in sys.processes().values() {
        let name = p.name().to_string_lossy().to_lowercase();
        if KNOWN_OPTIONAL.contains(&name.as_str()) {
            *per_app.entry(name).or_default() += p.memory();
        }
    }
    let mut apps: Vec<(String, u64)> = per_app.into_iter().collect();
    apps.sort_by_key(|a| std::cmp::Reverse(a.1));
    let total_mb: u64 = apps.iter().map(|a| a.1).sum::<u64>() / (1024 * 1024);

    CheckResult {
        id: ID,
        title: TITLE.into(),
        category: CAT,
        status: if apps.is_empty() { Status::Ok } else { Status::Info },
        found: if apps.is_empty() {
            "Nie znaleziono typowych programów, które warto zamknąć.".into()
        } else {
            format!("{} programów, razem około {total_mb} MB pamięci", apps.len())
        },
        recommendation: if apps.is_empty() {
            "Nic do zmiany.".into()
        } else {
            "Zamknij przed grą te, których nie potrzebujesz. Najwięcej daje to na komputerach z 8–16 GB RAM.".into()
        },
        details: "RigCheck tylko pokazuje listę. Nie zamyka niczego sam i nigdy nie dotyka procesów systemowych ani programów używanych w trakcie gry (Discord, Steam).".into(),
        items: apps
            .into_iter()
            .map(|(n, m)| format!("{n} – {} MB", m / (1024 * 1024)))
            .collect(),
    }
}
