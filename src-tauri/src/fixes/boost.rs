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

/// Launchers are never closed: a running game may need them.
const KEEP_RUNNING: &[&str] = &["epicgameslauncher.exe", "eadesktop.exe", "ubisoftconnect.exe"];

#[derive(Debug, Clone, Serialize)]
pub struct BoostStep {
    pub id: String,
    pub title: String,
    pub before: String,
    pub after: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BoostState {
    pub active: bool,
    /// What switching on would do now (empty when nothing is left to do).
    pub steps: Vec<BoostStep>,
}

/// Programs from the "background apps" list that are running and may be closed.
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
            })
        })
        .collect();
    let apps = closable_apps();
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
                "Programy dostaną prośbę o zamknięcie, tak jak po kliknięciu X, więc zapytają o niezapisane pliki. Po wyłączeniu optymalizacji RigCheck uruchomi je ponownie.",
                "Apps get a normal close request, like clicking X, so they will ask about unsaved files. When you switch optimization off, RigCheck starts them again.",
            ),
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
        let outcome = if id == CLOSE_APPS {
            close_apps()
        } else if let Some(r) = results.iter().find(|r| r.id == id && BOOST_FIXES.contains(&r.id)) {
            super::apply_result(r, true).map(|_| ())
        } else {
            continue;
        };
        if let Err(e) = outcome {
            errors.push(format!("{id}: {e}"));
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
    let changes = store::load()?;
    let mut errors = vec![];
    for c in changes.iter().rev().filter(|c| c.boost) {
        if let Err(e) = super::revert(&c.check_id) {
            errors.push(format!("{}: {e}", c.title));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

#[cfg(windows)]
fn close_apps() -> Result<(), String> {
    let apps = closable_apps();
    if apps.is_empty() {
        return Ok(());
    }
    let (undo, closed, still_running) = super::windows::close_apps(&apps);
    if closed.is_empty() {
        return Err(t(
            "Żaden program się nie zamknął (mogą czekać na Twoją odpowiedź).",
            "No app closed (they may be waiting for your answer).",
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
    let mut changes = store::load()?;
    super::record(
        &mut changes,
        Change {
            check_id: CLOSE_APPS.into(),
            title: t("Zamknięte programy w tle", "Closed background apps"),
            before: t(
                format!("Uruchomione: {}", apps.join(", ")),
                format!("Running: {}", apps.join(", ")),
            ),
            after,
            applied_at: store::now(),
            boost: true,
            undo,
        },
    )
}

#[cfg(not(windows))]
fn close_apps() -> Result<(), String> {
    Err(t(
        "Zamykanie programów działa tylko w Windows.",
        "Closing apps only works on Windows.",
    ))
}
