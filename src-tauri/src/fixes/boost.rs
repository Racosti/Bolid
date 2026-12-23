//! "Game optimization": one switch that applies every helpful change at once
//! and closes programs that only take resources from the game. The user sees
//! the full list first and can untick anything. Switching it off undoes all of
//! it and starts the closed programs again.

use super::{store, Change};
use crate::checks::{background, run_all, t, CheckResult};
use serde::Serialize;

/// Fixes that free resources for the game. Mouse acceleration is a personal
/// preference, not a resource, so it is left out.
const BOOST_FIXES: &[&str] = &[
    "power_plan",
    "game_mode",
    "game_dvr",
    "windowed_games",
    "game_priority",
];

pub const CLOSE_APPS: &str = "close_apps";
pub const CLOSE_BROWSERS: &str = "close_browsers";

/// Browsers don't ask before closing open tabs, so closing them is a separate,
/// unticked step.
const BROWSERS: &[&str] = &["chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "brave.exe"];

/// Launchers are never closed: a running game may need them.
const KEEP_RUNNING: &[&str] = &["epicgameslauncher.exe", "eadesktop.exe", "ubisoftconnect.exe"];

#[derive(Debug, Clone, Serialize)]
pub struct BoostStep {
    pub id: String,
    pub title: String,
    pub before: String,
    pub after: String,
    pub note: String,
    /// Ticked when the list opens.
    pub default_on: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BoostState {
    pub active: bool,
    /// What switching on would do now (empty when nothing is left to do).
    pub steps: Vec<BoostStep>,
}

/// Programs from the "background apps" list that are running and may be
/// closed: (other apps, browsers).
fn closable() -> (Vec<String>, Vec<String>) {
    closable_apps().into_iter().partition(|n| !BROWSERS.contains(&n.as_str()))
}

/// Running background apps that a one-click fix may close (browsers are left
/// alone: they close without asking about open tabs).
pub(crate) fn closable_without_browsers() -> Vec<String> {
    closable().0
}

fn closable_apps() -> Vec<String> {
    use sysinfo::{ProcessesToUpdate, System};
    let Ok(mut sys) = System::new() else {
        return vec![];
    };
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let mut names: Vec<String> = sys
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .filter(|n| background::KNOWN_OPTIONAL.contains(&n.as_str()) && !KEEP_RUNNING.contains(&n.as_str()))
        .collect();
    names.sort();
    names.dedup();
    names
}

fn plan(results: &[CheckResult], changes: &[Change]) -> Vec<BoostStep> {
    let applied = |id: &str| changes.iter().any(|c| c.check_id == id);
    let mut steps: Vec<BoostStep> = results
        .iter()
        .filter(|r| BOOST_FIXES.contains(&r.id) && !applied(r.id))
        .filter_map(|r| {
            r.fix.as_ref().map(|f| BoostStep {
                id: r.id.to_string(),
                title: r.title.clone(),
                before: f.before.clone(),
                after: f.after.clone(),
                note: f.note.clone(),
                default_on: true,
            })
        })
        .collect();
    let (apps, browsers) = closable();
    if !apps.is_empty() && !applied(CLOSE_APPS) {
        steps.push(BoostStep {
            id: CLOSE_APPS.into(),
            title: t("Zamknij programy w tle", "Close background apps"),
            before: t(
                format!("Uruchomione: {}", apps.join(", ")),
                format!("Running: {}", apps.join(", ")),
            ),
            after: t("Zamknięte", "Closed"),
            note: t(
                "Programy dostaną prośbę o zamknięcie, tak jak po kliknięciu X, więc zapytają o niezapisane pliki. Po wyłączeniu optymalizacji Bolid uruchomi je ponownie.",
                "Apps get a normal close request, like clicking X, so they will ask about unsaved files. When you switch optimization off, Bolid starts them again.",
            ),
            default_on: true,
        });
    }
    if !browsers.is_empty() && !applied(CLOSE_BROWSERS) {
        steps.push(BoostStep {
            id: CLOSE_BROWSERS.into(),
            title: t("Zamknij przeglądarki", "Close web browsers"),
            before: t(
                format!("Uruchomione: {}", browsers.join(", ")),
                format!("Running: {}", browsers.join(", ")),
            ),
            after: t("Zamknięte", "Closed"),
            note: t(
                "Domyślnie odznaczone. Przeglądarka zamknie się bez pytania o otwarte karty, a niewysłane formularze przepadną. Po wyłączeniu optymalizacji Bolid uruchomi ją ponownie, ale karty wrócą tylko, jeśli przeglądarka ma włączone przywracanie sesji.",
                "Unticked by default. The browser closes without asking about open tabs, and unsent forms are lost. When you switch optimization off, Bolid starts it again, but tabs only come back if the browser is set to restore the session.",
            ),
            default_on: false,
        });
    }
    steps
}

/// Results of the last full check, so the switch does not run every check twice.
static LAST: std::sync::Mutex<Vec<CheckResult>> = std::sync::Mutex::new(Vec::new());

pub fn remember(results: &[CheckResult]) {
    if let Ok(mut l) = LAST.lock() {
        *l = results.to_vec();
    }
}

pub fn state() -> Result<BoostState, String> {
    super::prune_finished();
    let changes = store::load()?;
    let last = LAST.lock().map(|l| l.clone()).unwrap_or_default();
    let results = if last.is_empty() { run_all() } else { last };
    Ok(BoostState {
        active: changes.iter().any(|c| c.boost),
        steps: plan(&results, &changes),
    })
}

/// Apply the steps the user left ticked. Keeps going if one fails and reports it.
pub fn on(ids: &[String]) -> Result<(), String> {
    let results = run_all();
    let mut errors = vec![];
    for id in ids {
        // Errors are shown to the user, so they name the step, not its id.
        let (outcome, label) = if id == CLOSE_APPS {
            (close_apps(false), t("Zamykanie programów w tle", "Closing background apps"))
        } else if id == CLOSE_BROWSERS {
            (close_apps(true), t("Zamykanie przeglądarek", "Closing web browsers"))
        } else if let Some(r) = results.iter().find(|r| r.id == id && BOOST_FIXES.contains(&r.id)) {
            (super::apply_result(r, true).map(|_| ()), r.title.clone())
        } else {
            continue;
        };
        if let Err(e) = outcome {
            errors.push(format!("{label}: {e}"));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

/// Undo everything game optimization changed, newest first.
pub fn off() -> Result<(), String> {
    off_with(true)
}

/// Automatic mode's way of switching off. Nobody clicked, so a power plan the
/// user picked in the meantime stays as it is.
pub(crate) fn off_auto(relaunch: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use crate::checks::power_plan::{active_guid, HIGH};
        let ours = |c: &Change| c.boost && c.check_id == "power_plan";
        if store::load()?.iter().any(ours) && active_guid().is_ok_and(|g| g != HIGH) {
            store::update(|changes| {
                changes.retain(|c| !ours(c));
                Ok(())
            })?;
            store::log("ENDED power_plan: the user picked another plan, left as it is");
        }
    }
    off_with(relaunch)
}

fn off_with(relaunch: bool) -> Result<(), String> {
    let changes = store::load()?;
    let mut errors = vec![];
    for c in changes.iter().rev().filter(|c| c.boost) {
        // A raised priority may drop off the list by itself when the game closes.
        let undone = super::revert_with(&c.check_id, relaunch);
        if let Some(e) = undone.err().filter(|_| super::is_applied(&c.check_id)) {
            errors.push(format!("{}: {e}", c.title));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

/// A step automatic mode can take, described before the user approves it.
#[derive(Debug, Clone, Serialize)]
pub struct AutoStep {
    pub id: &'static str,
    pub title: String,
    pub detail: String,
    pub default_on: bool,
}

/// Everything automatic mode may do when a game starts. None of it needs the
/// admin prompt, which would pop up over the game. "Optimizations for windowed
/// games" is missing on purpose: a game reads it when it starts, so switching it
/// for a game that is already running does nothing.
pub fn catalog() -> Vec<AutoStep> {
    let step = |id, title, detail, default_on| AutoStep { id, title, detail, default_on };
    vec![
        step(
            "power_plan",
            t("Plan zasilania: Wysoka wydajność", "Power plan: High performance"),
            t(
                "Na czas gry. Pomijam go na baterii i na procesorach X3D, które potrzebują planu „Zrównoważony”.",
                "While you play. Skipped on battery and on X3D processors that need the \"Balanced\" plan.",
            ),
            true,
        ),
        step(
            "game_priority",
            t("Priorytet gry: Wysoki", "Game priority: High"),
            t("Pomaga, gdy coś w tle obciąża procesor.", "Helps when something in the background loads the processor."),
            true,
        ),
        step("game_mode", t("Tryb gry Windows: włączony", "Windows Game Mode: on"), t("Jeśli jest wyłączony.", "If it is off."), true),
        step(
            "game_dvr",
            t("Nagrywanie w tle: wyłączone", "Background recording: off"),
            t("Ręczne nagrywanie (Win+Alt+R) nadal działa.", "Manual recording (Win+Alt+R) keeps working."),
            true,
        ),
        step(
            CLOSE_APPS,
            t("Zamknij programy w tle", "Close background apps"),
            t(
                "OneDrive, Teams, Spotify, torrenty i podobne. Dostaną zwykłą prośbę o zamknięcie, a po grze Bolid uruchomi tylko te, które sam zamknął. Discorda, Steama i launcherów nie ruszam.",
                "OneDrive, Teams, Spotify, torrents and the like. They get a normal close request, and after the game Bolid starts only the ones it closed. Discord, Steam and launchers are left alone.",
            ),
            true,
        ),
        step(
            CLOSE_BROWSERS,
            t("Zamknij przeglądarki", "Close web browsers"),
            t(
                "Przeglądarka nie pyta o otwarte karty, a niewysłane formularze przepadną.",
                "The browser doesn't ask about open tabs, and unsent forms are lost.",
            ),
            false,
        ),
    ]
}

/// Which approved steps make sense right now.
fn auto_ids<'a>(approved: &'a [String], changes: &[Change], on_battery: bool) -> Vec<&'a str> {
    approved
        .iter()
        .map(String::as_str)
        .filter(|id| !changes.iter().any(|c| c.check_id == *id))
        .filter(|id| !(on_battery && *id == "power_plan"))
        .collect()
}

/// A game has started: take the steps the user approved for automatic mode.
/// What is already set or doesn't apply is skipped. Returns the errors.
pub(crate) fn on_auto(approved: &[String]) -> Vec<String> {
    super::prune_finished();
    let changes = match store::load() {
        Ok(c) => c,
        Err(e) => return vec![e],
    };
    let ids = auto_ids(approved, &changes, crate::battery::on_battery());
    let mut errors = vec![];
    if ids.iter().any(|id| BOOST_FIXES.contains(id)) {
        for r in crate::checks::run_boost().iter().filter(|r| r.fix.is_some() && ids.contains(&r.id)) {
            if let Err(e) = super::apply_result(r, true) {
                errors.push(format!("{}: {e}", r.title));
            }
        }
    }
    let (apps, browsers) = closable();
    for (id, found, is_browser) in [(CLOSE_APPS, apps, false), (CLOSE_BROWSERS, browsers, true)] {
        if ids.contains(&id) && !found.is_empty() {
            errors.extend(close_apps(is_browser).err());
        }
    }
    errors
}

#[cfg(windows)]
fn close_apps(browsers: bool) -> Result<(), String> {
    super::ready()?;
    let (others, found_browsers) = closable();
    let apps = if browsers { found_browsers } else { others };
    if apps.is_empty() {
        return Ok(());
    }
    let (undo, closed, still_running) = super::windows::close_apps(&apps);
    if closed.is_empty() {
        let names = still_running.join(", ");
        return Err(t(
            format!("{names} nadal działa. Program może czekać na Twoją odpowiedź albo nie przyjmuje prośby o zamknięcie; zamknij go sam z ikony przy zegarze."),
            format!("{names} is still running. It may be waiting for your answer or ignore close requests; quit it yourself from its icon by the clock."),
        ));
    }
    let mut after = t(
        format!("Zamknięte: {}", closed.join(", ")),
        format!("Closed: {}", closed.join(", ")),
    );
    if !still_running.is_empty() {
        after += &t(
            format!(" (nadal działa: {})", still_running.join(", ")),
            format!(" (still running: {})", still_running.join(", ")),
        );
    }
    super::record(Change {
        check_id: if browsers { CLOSE_BROWSERS } else { CLOSE_APPS }.into(),
        title: if browsers {
            t("Zamknięte przeglądarki", "Closed web browsers")
        } else {
            t("Zamknięte programy w tle", "Closed background apps")
        },
        before: t(
            format!("Uruchomione: {}", apps.join(", ")),
            format!("Running: {}", apps.join(", ")),
        ),
        after,
        applied_at: store::now(),
        boost: true,
        undo,
    })
}

#[cfg(not(windows))]
fn close_apps(_browsers: bool) -> Result<(), String> {
    Err(t(
        "Zamykanie programów działa tylko w Windows.",
        "Closing apps only works on Windows.",
    ))
}

#[cfg(test)]
mod auto_tests {
    use super::*;

    #[test]
    fn auto_skips_what_is_done_and_high_performance_on_battery() {
        let approved: Vec<String> = ["power_plan", "game_mode", CLOSE_APPS].map(String::from).to_vec();
        let done = Change {
            check_id: "game_mode".into(),
            title: String::new(),
            before: String::new(),
            after: String::new(),
            applied_at: 0,
            boost: false,
            undo: vec![],
        };
        assert_eq!(auto_ids(&approved, &[], false), ["power_plan", "game_mode", CLOSE_APPS]);
        assert_eq!(auto_ids(&approved, std::slice::from_ref(&done), true), [CLOSE_APPS]);
    }

    #[test]
    fn catalog_covers_every_boost_step_and_browsers_are_opt_in() {
        let c = catalog();
        for id in BOOST_FIXES.iter().chain([&CLOSE_APPS, &CLOSE_BROWSERS]) {
            assert_eq!(c.iter().any(|s| s.id == *id), *id != "windowed_games", "{id}");
        }
        assert!(c.iter().all(|s| s.default_on == (s.id != CLOSE_BROWSERS)));
    }
}
