//! Programs running in the background that commonly eat resources while gaming.
//! The one-click fix closes them with a normal close request after the user
//! confirms; never system processes, never browsers (open tabs).

use super::{t, Category, CheckResult, Status};
use sysinfo::{ProcessesToUpdate, System};

const ID: &str = "background_apps";
const CAT: Category = Category::Programs;

fn title() -> String {
    t("Programy w tle", "Background apps")
}

/// Apps that are usually safe to close before playing. Lower-case exe names.
/// Discord, Steam etc. are deliberately NOT here: gamers use them while playing.
pub(crate) const KNOWN_OPTIONAL: &[&str] = &[
    "onedrive.exe",
    "teams.exe",
    "ms-teams.exe",
    "spotify.exe",
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "opera.exe",
    "brave.exe",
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
    "icloudservices.exe",
    "utorrent.exe",
    "qbittorrent.exe",
];

pub fn check() -> CheckResult {
    let Ok(mut sys) = System::new_all() else {
        return CheckResult::unknown(
            ID,
            title(),
            CAT,
            t(
                "Nie udało się odczytać listy procesów.",
                "Could not read the process list.",
            ),
        );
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
    let n = apps.len();

    let closable = !crate::fixes::boost::closable_without_browsers().is_empty();
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: closable,
        fix: None,
        status: if apps.is_empty() { Status::Ok } else { Status::Info },
        found: if apps.is_empty() {
            t("Nie znaleziono typowych programów, które warto zamknąć.", "No common apps worth closing were found.")
        } else {
            t(format!("Programów: {n}, razem około {total_mb} MB pamięci"), format!("{n} apps, about {total_mb} MB of memory in total"))
        },
        recommendation: if apps.is_empty() {
            super::nothing_to_change()
        } else {
            t(
                "Zamknij przed grą te, których nie potrzebujesz. Najwięcej daje to na komputerach z 8–16 GB RAM.",
                "Close the ones you don't need before playing. It helps most on PCs with 8–16 GB of RAM.",
            )
        },
        details: t(
            "RigCheck nie zamyka niczego bez Twojej zgody. Po kliknięciu „Napraw” programy dostają zwykłą prośbę o zamknięcie (jak po kliknięciu X), a cofnięcie uruchamia je ponownie. Przeglądarek, procesów systemowych i programów używanych w trakcie gry (Discord, Steam) nie rusza.",
            "RigCheck never closes anything without your OK. After \"Fix\" the apps get a normal close request (like clicking X), and undo starts them again. Browsers, system processes and apps used while gaming (Discord, Steam) are left alone.",
        ),
        items: apps.into_iter().map(|(n, m)| format!("{n} – {} MB", m / (1024 * 1024))).collect(),
    }
}
