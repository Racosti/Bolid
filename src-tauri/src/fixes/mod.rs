//! Fixes: every change Bolid makes is
//! 1. shown to the user first (`FixPreview`),
//! 2. recorded with the previous value (`Change`), and undone at once if that
//!    record can't be saved,
//! 3. revertable one by one or all at once.
//!
//! Per-user settings by default. The few fixes that need admin rights (marked
//! `admin`) let Windows ask for permission, make a system restore point first
//! and can be undone the same way. Never BIOS, never drivers.

use crate::checks::{t, CheckResult};
use serde::{Deserialize, Serialize};

pub mod boost;
pub mod display_guard;
mod store;
#[cfg(windows)]
mod windows;

pub use store::{Change, Health};
pub(crate) use store::{now, set_aside, write_file};

#[derive(Debug, Clone, Serialize)]
pub struct FixPreview {
    pub before: String,
    pub after: String,
    /// Anything the user should know: when it takes effect, side effects.
    pub note: String,
    /// Windows will ask for administrator permission; Bolid makes a system
    /// restore point first.
    pub admin: bool,
    /// Off by default in "Fix everything": a personal preference, not a problem.
    pub optional: bool,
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
    /// Start a program again that Bolid closed for game optimization,
    /// with the arguments it was running with (e.g. "start minimized").
    Relaunch {
        exe: String,
        #[serde(default)]
        args: Vec<String>,
    },
    /// Put deleted registry keys back from a backup made with `reg export`.
    RegImport { file: String },
    /// Put a DWORD under HKEY_LOCAL_MACHINE back (needs the admin prompt).
    /// `None` means it did not exist.
    HklmDword {
        path: String,
        name: String,
        previous: Option<u32>,
    },
    /// Put a display back to its previous refresh rate.
    Refresh {
        device: String,
        width: u32,
        height: u32,
        hz: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum RegVal {
    Dword(u32),
    String(String),
    Binary(Vec<u8>),
}

/// Fixes that need the Windows admin prompt (and get a restore point first).
const ADMIN_FIXES: &[&str] = &["gpu_scheduling"];

/// Fixes left unticked in "Fix everything": personal preference, not a problem.
const OPTIONAL_FIXES: &[&str] = &["mouse_acceleration"];

/// What the fix for a check would do, or None if Bolid can't fix it itself.
pub fn preview(r: &CheckResult) -> Option<FixPreview> {
    if !r.fixable {
        return None;
    }
    let names = |v: Vec<String>| v.join(", ");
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
        "gpu_scheduling" => (
            t("Włączone (po ponownym uruchomieniu komputera)", "On (after restarting the PC)"),
            t(
                "Windows zapyta o zgodę administratora. Przed zmianą Bolid utworzy punkt przywracania systemu (jeśli ochrona systemu jest włączona). Zmiana zadziała po ponownym uruchomieniu komputera.",
                "Windows will ask for administrator permission. Before the change Bolid creates a system restore point (if System Protection is on). Takes effect after restarting the PC.",
            ),
        ),
        "display" => (
            crate::checks::display::plan_text(&crate::checks::display::plans()),
            t(
                "Działa od razu, ekran na chwilę mignie. Potem Bolid zapyta, czy obraz jest w porządku; jeśli nie odpowiesz w 15 sekund (np. ekran zgasł), sam wróci do poprzedniego odświeżania.",
                "Takes effect immediately; the screen blinks once. Then Bolid asks whether the picture is fine; if you don't answer within 15 seconds (e.g. the screen went dark), it goes back to the previous refresh rate on its own.",
            ),
        ),
        "background_apps" | "ram_usage" => (
            t(
                format!("Zamknięte: {}", names(boost::closable_without_browsers())),
                format!("Closed: {}", names(boost::closable_without_browsers())),
            ),
            t(
                "Programy dostaną prośbę o zamknięcie, tak jak po kliknięciu X, więc zapytają o niezapisane pliki. Przeglądarek nie zamykam. Cofnięcie uruchomi je ponownie.",
                "Apps get a normal close request, like clicking X, so they will ask about unsaved files. Browsers are left open. Undo starts them again.",
            ),
        ),
        "network" => (
            t(
                format!("Zamknięte na czas gry: {}", names(crate::checks::network::bandwidth_apps_running())),
                format!("Closed while you play: {}", names(crate::checks::network::bandwidth_apps_running())),
            ),
            t(
                "Synchronizacja i torrenty wznowią się po cofnięciu zmiany (Bolid uruchomi te programy ponownie). Wi-Fi nie da się zamienić na kabel programem.",
                "Sync and torrents resume when you undo the change (Bolid starts these apps again). Software can't turn Wi-Fi into a cable.",
            ),
        ),
        "startup_apps" => (
            t(
                format!("Nie startują z Windows: {}", names(crate::autostart::optional_names())),
                format!("Don't start with Windows: {}", names(crate::autostart::optional_names())),
            ),
            t(
                "Tylko programy z bezpiecznej listy (chmura, komunikatory, launchery, torrenty). Nic nie jest odinstalowane, otworzysz je normalnie z menu Start. Sterowników, antywirusa, Discorda i Steama nie ruszam.",
                "Only apps from a safe list (cloud sync, chat, launchers, torrents). Nothing is uninstalled; open them from the Start menu as usual. Drivers, antivirus, Discord and Steam are left alone.",
            ),
        ),
        "cpu_scheduling" => (
            t(
                "Plan zasilania „Zrównoważony” i nagrywanie gier włączone (Windows znów parkuje rdzenie)",
                "\"Balanced\" power plan and game capture on (Windows parks the cores again)",
            ),
            t(
                "Sterownika chipsetu AMD Bolid nie instaluje: jeśli go brakuje, pobierz go z amd.com.",
                "Bolid doesn't install the AMD chipset driver: if it's missing, get it from amd.com.",
            ),
        ),
        _ => return None,
    };
    Some(FixPreview {
        before: r.found.clone(),
        after,
        note,
        admin: ADMIN_FIXES.contains(&r.id),
        optional: OPTIONAL_FIXES.contains(&r.id),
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

/// "Fix everything": apply the fixes the user left ticked, checking the PC only
/// once. Keeps going when one fails; returns the titles that worked and the
/// errors.
pub fn apply_many(ids: &[String]) -> (Vec<String>, Vec<String>) {
    let results = crate::checks::run_all();
    let mut done = vec![];
    let mut errors = vec![];
    // Two cards may offer the same step (closing background apps); do it once.
    let mut closed_apps = false;
    for id in display_last(ids) {
        let Some(r) = results.iter().find(|r| r.id == id.as_str()) else { continue };
        if matches!(r.id, "background_apps" | "ram_usage") {
            if closed_apps {
                continue;
            }
            closed_apps = true;
        }
        match apply_result(r, false) {
            Ok(_) => done.push(r.title.clone()),
            Err(e) => errors.push(format!("{}: {e}", r.title)),
        }
    }
    (done, errors)
}

/// The refresh rate goes last: it waits only 15 s for "keep it?", and that
/// question can't appear before every other fix is done.
fn display_last(ids: &[String]) -> Vec<&String> {
    let (display, mut order): (Vec<_>, Vec<_>) = ids.iter().partition(|id| *id == "display");
    order.extend(display);
    order
}

/// Apply the fix for a fresh check result. `boost` marks changes made by game optimization.
pub(crate) fn apply_result(current: &CheckResult, boost: bool) -> Result<Change, String> {
    let check_id = current.id;
    prune_finished();
    ready()?;
    if is_applied(check_id) {
        return Err(already_applied());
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
    record(change.clone())?;
    if check_id == "display" {
        display_guard::start();
    }
    Ok(change)
}

/// Can a change be recorded? Asked before anything is touched, so a damaged
/// list never leads to a change that has to be taken back at once.
pub(crate) fn ready() -> Result<(), String> {
    store::load().map(|_| ())
}

fn already_applied() -> String {
    t(
        "Ta zmiana jest już zastosowana. Cofnij ją, zanim zastosujesz ponownie.",
        "This change is already applied. Undo it before applying again.",
    )
}

/// Save a change that has just been made and log it. If it can't be saved,
/// the change is undone right away: nothing may stay changed without a record.
pub(crate) fn record(change: Change) -> Result<(), String> {
    let saved = store::update(|changes| {
        changes.push(change.clone());
        Ok(())
    });
    if let Err(e) = saved {
        let undone = revert_platform(&change.undo);
        store::log(&format!(
            "NOT SAVED {}: {e}; undone right away: {}",
            change.check_id,
            if undone.is_ok() { "yes" } else { "no" }
        ));
        return Err(match undone {
            Ok(()) => t(
                format!("Nie udało się zapisać kopii zmiany ({e}), więc ją cofnąłem. Nic nie zostało zmienione."),
                format!("Could not save the backup of this change ({e}), so it was undone. Nothing was changed."),
            ),
            Err(u) => t(
                format!("Nie udało się zapisać kopii zmiany ({e}) ani jej cofnąć ({u})."),
                format!("Could not save the backup of this change ({e}) nor undo it ({u})."),
            ),
        });
    }
    store::log(&format!(
        "APPLY {}: {} -> {}",
        change.check_id, change.before, change.after
    ));
    Ok(())
}

/// Undo one change.
pub fn revert(check_id: &str) -> Result<(), String> {
    revert_with(check_id, true)
}

/// Undo one change. Without `relaunch`, programs Bolid closed stay closed:
/// after a restart of the PC nobody expects them to pop up.
pub(crate) fn revert_with(check_id: &str, relaunch: bool) -> Result<(), String> {
    let changes = store::load()?;
    let Some(c) = changes.into_iter().find(|c| c.check_id == check_id) else {
        return Err(t("Nie ma takiej zmiany.", "No such change."));
    };
    // Undo can wait for an admin prompt, so the list is not locked meanwhile;
    // the entry is removed afterwards from the list as it is then.
    let steps: Vec<Undo> = c.undo.iter().filter(|u| relaunch || !matches!(u, Undo::Relaunch { .. })).cloned().collect();
    revert_platform(&steps)?;
    store::update(|changes| {
        changes.retain(|x| x.check_id != check_id);
        Ok(())
    })?;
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
    let _ = store::update(|changes| {
        for c in changes.iter().filter(|c| c.undo.iter().all(finished)) {
            store::log(&format!("ENDED {}: the program closed, nothing to undo", c.check_id));
        }
        changes.retain(|c| !c.undo.iter().all(finished));
        Ok(())
    });
}

/// Is a setting really back after an undo?
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Read back: the value is the one from before.
    Back,
    /// The user changed it during the game, so it was left alone.
    Left,
    /// The user undid it by hand.
    ByHand,
    /// It ended together with the game (its priority).
    Ended,
    /// An app that did not start again: the user can open it.
    Closed,
    /// Still changed and still on the list of changes.
    Failed,
    /// Off the list, but reading it back gave something else.
    Unsure,
}

/// The outcome of a whole change: its worst step.
fn worst(steps: &[Outcome]) -> Outcome {
    use Outcome::*;
    [Failed, Unsure, Closed, Left, ByHand, Back, Ended].into_iter().find(|o| steps.contains(o)).unwrap_or(Back)
}

/// Read back what an undo should have restored.
pub(crate) fn outcome(c: &Change) -> Outcome {
    // Without a readable list nobody knows that it was undone.
    if ready().is_err() || is_applied(&c.check_id) {
        return Outcome::Failed;
    }
    worst(&outcomes(&c.undo))
}

/// Apps closed by this change that are not running again (exe names).
pub(crate) fn not_restarted(c: &Change) -> Vec<String> {
    c.undo
        .iter()
        .filter(|u| outcomes(std::slice::from_ref(u)) == [Outcome::Closed])
        .filter_map(|u| match u {
            Undo::Relaunch { exe, .. } => exe.rsplit(['\\', '/']).next().map(String::from),
            _ => None,
        })
        .collect()
}

#[cfg(windows)]
fn outcomes(undo: &[Undo]) -> Vec<Outcome> {
    windows::outcomes(undo)
}

#[cfg(not(windows))]
fn outcomes(undo: &[Undo]) -> Vec<Outcome> {
    undo.iter().map(|_| Outcome::Unsure).collect()
}

/// Changes made by game optimization that are still in place.
pub(crate) fn boost_changes() -> Vec<Change> {
    store::load().unwrap_or_default().into_iter().filter(|c| c.boost).collect()
}

/// Is the list of changes itself healthy?
pub fn health() -> Health {
    // Repairs a damaged list from its copy, so the answer is up to date.
    prune_finished();
    store::health()
}

pub fn notice_seen() {
    store::notice_seen()
}

pub fn start_over() -> Result<(), String> {
    store::start_over()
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

/// Append a line to Bolid's log file.
pub(crate) fn log(line: &str) {
    store::log(line)
}

/// Record a change that has already been made, with the steps that undo it.
pub(crate) fn record_done(id: &str, title: String, before: String, after: String, undo: Vec<Undo>) -> Result<Change, String> {
    let change = Change {
        check_id: id.to_string(),
        title,
        before,
        after,
        applied_at: store::now(),
        boost: false,
        undo,
    };
    record(change.clone())?;
    Ok(change)
}

/// Folder where Bolid keeps its data (%APPDATA%\Bolid).
pub(crate) fn data_dir() -> std::path::PathBuf {
    store::dir()
}

/// Move data left by the app's old name (RigCheck) into Bolid's folder.
pub(crate) fn migrate_old_data() {
    store::migrate_from_rigcheck()
}

/// Folder where Bolid keeps backups (e.g. registry exports).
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
    ready()?;
    if is_applied(id) {
        return Err(already_applied());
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
    record(change.clone())?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_rate_is_applied_last() {
        let ids = ["display", "game_mode", "network"].map(String::from);
        assert_eq!(display_last(&ids), ["game_mode", "network", "display"]);
    }

    #[test]
    fn one_bad_step_decides() {
        use Outcome::*;
        assert_eq!(worst(&[Back, Closed]), Closed);
        assert_eq!(worst(&[Back, Unsure, Ended]), Unsure);
        assert_eq!(worst(&[Ended]), Ended);
    }
}
