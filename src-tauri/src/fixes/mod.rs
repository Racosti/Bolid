//! Fixes: every change RigCheck makes is
//! 1. shown to the user first (`FixPreview`),
//! 2. recorded with the previous value before anything is written (`Change`),
//! 3. revertable one by one or all at once.
//!
//! Only per-user settings are changed (no admin rights, no BIOS, no drivers).

use crate::checks::{t, CheckResult};
use serde::{Deserialize, Serialize};

pub mod boost;
mod store;
#[cfg(windows)]
mod windows;

pub use store::Change;
pub(crate) use store::now;

#[derive(Debug, Clone, Serialize)]
pub struct FixPreview {
    pub before: String,
    pub after: String,
    /// Anything the user should know: when it takes effect, side effects.
    pub note: String,
}

/// One step needed to undo a change.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Undo {
    /// Put a value under HKEY_CURRENT_USER back. `None` means it did not exist.
    RegValue {
        path: String,
        name: String,
        previous: Option<RegVal>,
    },
    /// Switch back to the previous power plan.
    PowerPlan { guid: String },
    /// Restore mouse acceleration (threshold1, threshold2, acceleration).
    Mouse { values: [i32; 3] },
    /// Put a process's CPU priority back, if that process is still running.
    Priority { pid: u32, exe: String, previous: u32 },
    /// Start a program again that RigCheck closed for game optimization,
    /// with the arguments it was running with (e.g. "start minimized").
    Relaunch {
        exe: String,
        #[serde(default)]
        args: Vec<String>,
    },
    /// Put deleted registry keys back from a backup made with `reg export`.
    RegImport { file: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum RegVal {
    Dword(u32),
    String(String),
    Binary(Vec<u8>),
}

/// What the fix for a check would do, or None if RigCheck can't fix it itself.
pub fn preview(r: &CheckResult) -> Option<FixPreview> {
    if !r.fixable {
        return None;
    }
    let (after, note) = match r.id {
        "game_mode" => (t("Włączony", "On"), t("Działa od razu.", "Takes effect immediately.")),
        "game_dvr" => (
            t("Nagrywanie w tle wyłączone", "Background recording off"),
            t(
                "Ręczne nagrywanie (Win+Alt+R) nadal będzie działać.",
                "Manual recording (Win+Alt+R) keeps working.",
            ),
        ),
        "windowed_games" => (
            t("Optymalizacje gier w oknie: włączone", "Optimizations for windowed games: on"),
            t(
                "Działa po ponownym uruchomieniu gry.",
                "Takes effect after restarting the game.",
            ),
        ),
        "mouse_acceleration" => (
            t("„Zwiększ precyzję wskaźnika” wyłączone", "\"Enhance pointer precision\" off"),
            t(
                "Działa od razu. Kursor może się wydawać wolniejszy, dopóki się nie przyzwyczaisz.",
                "Takes effect immediately. The cursor may feel slower until you get used to it.",
            ),
        ),
        "power_plan" => (
            t("Wysoka wydajność", "High performance"),
            t(
                "Komputer zużyje więcej prądu, a laptop szybciej rozładuje baterię. Najlepiej cofnąć po graniu.",
                "The PC uses more power and a laptop's battery drains faster. Best undone after playing.",
            ),
        ),
        "game_priority" => (
            t("Priorytet: Wysoki", "Priority: High"),
            t(
                "Działa od razu i znika samo po zamknięciu gry.",
                "Takes effect immediately and goes away when the game closes.",
            ),
        ),
        _ => return None,
    };
    Some(FixPreview {
        before: r.found.clone(),
        after,
        note,
    })
}

/// Apply the fix for one check. The previous value is saved before anything changes.
pub fn apply(check_id: &str) -> Result<Change, String> {
    // Re-run the checks right now so the preview and the saved "before" are current.
    let current = crate::checks::run_all()
        .into_iter()
        .find(|r| r.id == check_id)
        .ok_or_else(|| t("Nieznane sprawdzenie.", "Unknown check."))?;
    apply_result(&current, false)
}

/// Apply the fix for a fresh check result. `boost` marks changes made by game optimization.
pub(crate) fn apply_result(current: &CheckResult, boost: bool) -> Result<Change, String> {
    let check_id = current.id;
    prune_finished();
    let mut changes = store::load()?;
    if changes.iter().any(|c| c.check_id == check_id) {
        return Err(t(
            "Ta zmiana jest już zastosowana. Cofnij ją, zanim zastosujesz ponownie.",
            "This change is already applied. Undo it before applying again.",
        ));
    }
    let preview = preview(current).ok_or_else(|| {
        t(
            "Tu nie ma nic do naprawienia.",
            "There is nothing to fix here.",
        )
    })?;

    let undo = apply_platform(check_id)?;
    let change = Change {
        check_id: check_id.to_string(),
        title: current.title.clone(),
        before: preview.before,
        after: preview.after,
        applied_at: store::now(),
        boost,
        undo,
    };
    record(&mut changes, change.clone())?;
    Ok(change)
}

/// Save a change that has just been made and log it.
pub(crate) fn record(changes: &mut Vec<Change>, change: Change) -> Result<(), String> {
    changes.push(change.clone());
    store::save(changes)?;
    store::log(&format!(
        "APPLY {}: {} -> {}",
        change.check_id, change.before, change.after
    ));
    Ok(())
}

/// Undo one change.
pub fn revert(check_id: &str) -> Result<(), String> {
    let mut changes = store::load()?;
    let Some(pos) = changes.iter().position(|c| c.check_id == check_id) else {
        return Err(t("Nie ma takiej zmiany.", "No such change."));
    };
    revert_platform(&changes[pos].undo)?;
    let c = changes.remove(pos);
    store::save(&changes)?;
    store::log(&format!("UNDO {}: back to {}", c.check_id, c.before));
    Ok(())
}

/// Undo everything, newest first. Keeps going if one step fails and reports it.
pub fn revert_all() -> Result<(), String> {
    let changes = store::load()?;
    let mut errors = vec![];
    for c in changes.iter().rev() {
        if let Err(e) = revert(&c.check_id) {
            errors.push(format!("{}: {e}", c.title));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

pub fn list() -> Result<Vec<Change>, String> {
    prune_finished();
    store::load()
}

/// Drop changes that ended on their own: a raised game priority goes away when
/// the game closes, so there is nothing left to undo and it may be set again
/// for the next game.
pub(crate) fn prune_finished() {
    let Ok(changes) = store::load() else { return };
    let keep: Vec<Change> = changes
        .iter()
        .filter(|c| !c.undo.iter().all(finished))
        .cloned()
        .collect();
    if keep.len() != changes.len() {
        for c in changes.iter().filter(|c| c.undo.iter().all(finished)) {
            store::log(&format!("ENDED {}: the program closed, nothing to undo", c.check_id));
        }
        let _ = store::save(&keep);
    }
}

fn finished(u: &Undo) -> bool {
    match u {
        #[cfg(windows)]
        Undo::Priority { pid, exe, .. } => !windows::is_running(*pid, exe),
        _ => false,
    }
}

/// Is a change with this id recorded (and not undone yet)?
pub(crate) fn is_applied(id: &str) -> bool {
    store::load().is_ok_and(|c| c.iter().any(|c| c.check_id == id))
}

/// Append a line to RigCheck's log file.
pub(crate) fn log(line: &str) {
    store::log(line)
}

/// Record a change that has already been made, with the steps that undo it.
pub(crate) fn record_done(id: &str, title: String, before: String, after: String, undo: Vec<Undo>) -> Result<Change, String> {
    let mut changes = store::load()?;
    let change = Change {
        check_id: id.to_string(),
        title,
        before,
        after,
        applied_at: store::now(),
        boost: false,
        undo,
    };
    record(&mut changes, change.clone())?;
    Ok(change)
}

/// Folder where RigCheck keeps backups (e.g. registry exports).
pub(crate) fn backup_dir() -> std::path::PathBuf {
    store::dir().join("backup")
}

/// Write one value under HKEY_CURRENT_USER as a recorded change that can be
/// undone from the list of changes. Used by the startup manager.
#[cfg(windows)]
pub(crate) fn apply_reg_change(
    id: &str,
    title: String,
    before: String,
    after: String,
    path: &str,
    name: &str,
    value: RegVal,
) -> Result<Change, String> {
    let mut changes = store::load()?;
    if changes.iter().any(|c| c.check_id == id) {
        return Err(t(
            "Ta zmiana jest już zastosowana. Cofnij ją, zanim zastosujesz ponownie.",
            "This change is already applied. Undo it before applying again.",
        ));
    }
    let undo = windows::set_value(path, name, value)?;
    let change = Change {
        check_id: id.to_string(),
        title,
        before,
        after,
        applied_at: store::now(),
        boost: false,
        undo: vec![undo],
    };
    record(&mut changes, change.clone())?;
    Ok(change)
}

#[cfg(windows)]
fn apply_platform(check_id: &str) -> Result<Vec<Undo>, String> {
    windows::apply(check_id)
}

#[cfg(windows)]
fn revert_platform(undo: &[Undo]) -> Result<(), String> {
    windows::revert(undo)
}

#[cfg(not(windows))]
fn apply_platform(_: &str) -> Result<Vec<Undo>, String> {
    Err(t(
        "Naprawy działają tylko w Windows.",
        "Fixes only work on Windows.",
    ))
}

#[cfg(not(windows))]
fn revert_platform(_: &[Undo]) -> Result<(), String> {
    Err(t(
        "Cofanie działa tylko w Windows.",
        "Undo only works on Windows.",
    ))
}
