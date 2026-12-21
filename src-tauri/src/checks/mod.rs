//! Every check lives in its own module and only *reads* the system.
//!
//! Later versions add `apply` and `revert` next to each check. The rule stays
//! the same: a change is shown to the user before it happens, the previous
//! value is saved, and one click puts it back.

use serde::Serialize;

pub(crate) use crate::i18n::t;

pub(crate) mod anticheat;
pub(crate) mod background;
mod cpu_health;
pub(crate) mod cpu_scheduling;
mod disk_health;
pub(crate) mod display;
mod game_dvr;
mod games_drive;
pub(crate) mod game_priority;
mod game_mode;
mod gpu_scheduling;
mod memory;
mod memory_integrity;
pub(crate) mod monitor_gpu;
mod mouse;
pub(crate) mod network;
pub(crate) mod power_plan;
mod power_source;
mod ram_usage;
mod rebar;
pub(crate) mod startup;
mod storage;
pub(crate) mod windowed_games;
mod windows_version;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Setting is already good for gaming.
    Ok,
    /// Something is probably holding performance back.
    Warn,
    /// Useful information, no action needed.
    Info,
    /// The check could not read the value (or is not supported here).
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Hardware,
    Windows,
    Graphics,
    Programs,
    Network,
    Security,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckResult {
    /// Stable id, used later to apply and revert changes.
    pub id: &'static str,
    pub title: String,
    pub category: Category,
    /// Set by the check when Bolid can fix this itself (with preview and undo).
    #[serde(skip)]
    pub fixable: bool,
    /// What the fix would change, shown to the user before anything happens.
    pub fix: Option<crate::fixes::FixPreview>,
    pub status: Status,
    /// What Bolid found on this PC.
    pub found: String,
    /// What we recommend, in plain words.
    pub recommendation: String,
    /// Why it matters and what the trade-off is. Honest, no "+200 FPS".
    pub details: String,
    /// Extra lines (e.g. list of processes or memory modules).
    pub items: Vec<String>,
}

impl CheckResult {
    pub fn unknown(
        id: &'static str,
        title: String,
        category: Category,
        why: impl Into<String>,
    ) -> Self {
        Self {
            id,
            title,
            category,
            fixable: false,
            fix: None,
            status: Status::Unknown,
            found: why.into(),
            recommendation: String::new(),
            details: String::new(),
            items: vec![],
        }
    }

    #[allow(dead_code)] // used only by the non-Windows stubs
    pub fn windows_only(id: &'static str, title: String, category: Category) -> Self {
        Self::unknown(
            id,
            title,
            category,
            t(
                "Ta funkcja działa tylko w Windows.",
                "This check only works on Windows.",
            ),
        )
    }
}

pub fn run_all() -> Vec<CheckResult> {
    let mut results = vec![
        memory::check(),
        cpu_health::check(),
        cpu_scheduling::check(),
        ram_usage::check(),
        storage::check(),
        disk_health::check(),
        games_drive::check(),
        power_source::check(),
        windows_version::check(),
        power_plan::check(),
        game_mode::check(),
        game_dvr::check(),
        gpu_scheduling::check(),
        windowed_games::check(),
        display::check(),
        monitor_gpu::check(),
        rebar::check(),
        network::check(),
        mouse::check(),
        memory_integrity::check(),
        anticheat::check(),
        background::check(),
        game_priority::check(),
        startup::check(),
    ];
    for r in &mut results {
        r.fix = crate::fixes::preview(r);
    }
    results
}

/// Only the checks whose fixes belong to game optimization. Automatic mode uses
/// this when a game starts, so the game doesn't compete with a full check.
pub fn run_boost() -> Vec<CheckResult> {
    let mut results = vec![
        power_plan::check(),
        game_mode::check(),
        game_dvr::check(),
        windowed_games::check(),
        game_priority::check(),
    ];
    for r in &mut results {
        r.fix = crate::fixes::preview(r);
    }
    results
}

/// Small helper for WMI queries, Windows only.
#[cfg(windows)]
pub(crate) fn wmi() -> Result<wmi::WMIConnection, String> {
    wmi::WMIConnection::new().map_err(|e| {
        t(
            format!("Nie udało się połączyć z WMI: {e}"),
            format!("Could not connect to WMI: {e}"),
        )
    })
}

/// Read a DWORD from the registry, Windows only.
#[cfg(windows)]
pub(crate) fn reg_dword(root: winreg::HKEY, path: &str, name: &str) -> Option<u32> {
    winreg::RegKey::predef(root)
        .open_subkey(path)
        .and_then(|k| k.get_value::<u32, _>(name))
        .ok()
}

/// Read a string from the registry, Windows only.
#[cfg(windows)]
pub(crate) fn reg_string(root: winreg::HKEY, path: &str, name: &str) -> Option<String> {
    winreg::RegKey::predef(root)
        .open_subkey(path)
        .and_then(|k| k.get_value::<String, _>(name))
        .ok()
}

pub(crate) fn nothing_to_change() -> String {
    t("Nic do zmiany.", "Nothing to change.")
}
