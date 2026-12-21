//! Startup manager: programs that start with Windows.
//!
//! Switching an entry off works exactly like Task Manager → Startup apps: the
//! program's own registry entry stays, Windows just skips it. Bolid writes the
//! same "StartupApproved" flag Task Manager uses, saves the previous value, and
//! the change shows up in the list of changes with one-click undo.
//!
//! Entries for all users (HKLM, common Startup folder) need admin rights to
//! change, so they are shown but can only be changed in Task Manager.

use crate::i18n::t;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub command: String,
    /// Where Windows reads it from, in plain words.
    pub location: String,
    pub enabled: bool,
    /// Bolid can switch it without admin rights.
    pub can_toggle: bool,
}

const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";

/// Startup entries that only cost memory and CPU while gaming and are safe to
/// switch off in one click: they still start normally when opened by hand.
/// Matched against the entry name, lower case. Drivers, antivirus, Discord and
/// Steam are deliberately not here.
const OPTIONAL_STARTUP: &[&str] = &[
    "onedrive",
    "spotify",
    "teams",
    "skype",
    "dropbox",
    "googledrive",
    "google drive",
    "adobe",
    "creative cloud",
    "ccxprocess",
    "epicgameslauncher",
    "epic games",
    "eadesktop",
    "ea app",
    "ubisoft",
    "utorrent",
    "qbittorrent",
    "zoom",
    "slack",
    "icloud",
    "microsoftedgeautolaunch",
    "operabrowserassistant",
    "opera browser assistant",
    "cortana",
];

/// Is this startup entry on the "safe to switch off" list?
pub fn is_optional(name: &str) -> bool {
    let n = name.to_lowercase();
    OPTIONAL_STARTUP.iter().any(|o| n.contains(o))
}

/// Task Manager's flag: the first byte is odd when the entry is switched off.
pub fn is_enabled(flag: Option<&[u8]>) -> bool {
    flag.and_then(|b| b.first()).is_none_or(|b| b & 1 == 0)
}

/// The 12-byte value Task Manager writes: 02 = on, 03 = off, then the time it
/// was switched off (FILETIME) or zeros.
pub fn flag_bytes(enable: bool, filetime: u64) -> Vec<u8> {
    let mut v = vec![if enable { 2 } else { 3 }, 0, 0, 0];
    v.extend_from_slice(&if enable { 0u64 } else { filetime }.to_le_bytes());
    v
}

/// Current time as a Windows FILETIME (100 ns since 1601).
fn filetime_now() -> u64 {
    const EPOCH_DIFF_SECS: u64 = 11_644_473_600;
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (d.as_secs() + EPOCH_DIFF_SECS) * 10_000_000 + u64::from(d.subsec_nanos() / 100)
}

fn on_off(enabled: bool) -> String {
    if enabled {
        t("Włączony przy starcie", "Starts with Windows")
    } else {
        t("Wyłączony przy starcie", "Doesn't start with Windows")
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::{RegKey, HKEY};

    /// One place Windows starts programs from.
    pub struct Source {
        pub scope: &'static str,
        pub user: bool,
        pub approved_root: HKEY,
        pub approved_key: &'static str,
    }

    pub const SOURCES: [Source; 5] = [
        Source { scope: "user_run", user: true, approved_root: HKEY_CURRENT_USER, approved_key: "Run" },
        Source { scope: "user_folder", user: true, approved_root: HKEY_CURRENT_USER, approved_key: "StartupFolder" },
        Source { scope: "all_run", user: false, approved_root: HKEY_LOCAL_MACHINE, approved_key: "Run" },
        Source { scope: "all_run32", user: false, approved_root: HKEY_LOCAL_MACHINE, approved_key: "Run32" },
        Source { scope: "all_folder", user: false, approved_root: HKEY_LOCAL_MACHINE, approved_key: "StartupFolder" },
    ];

    fn location(scope: &str) -> String {
        match scope {
            "user_run" => t("Rejestr (Twoje konto)", "Registry (your account)"),
            "user_folder" => t("Folder Autostart (Twoje konto)", "Startup folder (your account)"),
            "all_folder" => t("Folder Autostart (wszyscy użytkownicy)", "Startup folder (all users)"),
            _ => t("Rejestr (wszyscy użytkownicy)", "Registry (all users)"),
        }
    }

    fn startup_folder(user: bool) -> Option<std::path::PathBuf> {
        let base = std::env::var_os(if user { "APPDATA" } else { "ProgramData" })?;
        Some(std::path::PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
    }

    fn flag(src: &Source, name: &str) -> Option<Vec<u8>> {
        RegKey::predef(src.approved_root)
            .open_subkey(format!(r"{APPROVED}\{}", src.approved_key))
            .and_then(|k| k.get_raw_value(name))
            .ok()
            .map(|v| v.bytes.to_vec())
    }

    /// (name, command) pairs from one source.
    fn items(src: &Source) -> Vec<(String, String)> {
        match src.scope {
            "user_folder" | "all_folder" => startup_folder(src.user)
                .and_then(|d| std::fs::read_dir(d).ok())
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| e.file_type().is_ok_and(|f| f.is_file()))
                        .map(|e| e.file_name().to_string_lossy().to_string())
                        .filter(|n| !n.eq_ignore_ascii_case("desktop.ini"))
                        .map(|n| (n.clone(), n))
                        .collect()
                })
                .unwrap_or_default(),
            scope => {
                let (root, path) = match scope {
                    "user_run" => (HKEY_CURRENT_USER, RUN),
                    "all_run" => (HKEY_LOCAL_MACHINE, RUN),
                    _ => (HKEY_LOCAL_MACHINE, RUN32),
                };
                RegKey::predef(root)
                    .open_subkey(path)
                    .map(|k| {
                        k.enum_values()
                            .flatten()
                            .map(|(name, v)| (name, v.to_string()))
                            .filter(|(name, _)| !name.is_empty())
                            .collect()
                    })
                    .unwrap_or_default()
            }
        }
    }

    pub fn list() -> Vec<Entry> {
        let mut out = vec![];
        for src in &SOURCES {
            for (name, command) in items(src) {
                let enabled = is_enabled(flag(src, &name).as_deref());
                out.push(Entry {
                    id: format!("{}|{name}", src.scope),
                    name: name
                        .trim_end_matches(".lnk")
                        .trim_end_matches(".url")
                        .to_string(),
                    command,
                    location: location(src.scope),
                    enabled,
                    can_toggle: src.user,
                });
            }
        }
        out.sort_by_key(|e| e.name.to_lowercase());
        out
    }

    /// Entries of the current user that start with Windows and are on the
    /// "safe to switch off" list: (id, name, approved key, value name).
    pub fn optional_enabled() -> Vec<(String, String, String, String)> {
        let mut out = vec![];
        for src in SOURCES.iter().filter(|s| s.user) {
            for (name, _) in items(src) {
                if is_optional(&name) && is_enabled(flag(src, &name).as_deref()) {
                    out.push((
                        format!("{}|{name}", src.scope),
                        name.trim_end_matches(".lnk").trim_end_matches(".url").to_string(),
                        format!(r"{APPROVED}\{}", src.approved_key),
                        name,
                    ));
                }
            }
        }
        out
    }

    /// Task Manager's "off" value for an entry switched off right now.
    pub fn off_flag() -> Vec<u8> {
        flag_bytes(false, filetime_now())
    }

    pub fn set_enabled(id: &str, enable: bool) -> Result<(), String> {
        let (scope, name) = id
            .split_once('|')
            .ok_or_else(|| t("Nieznany wpis.", "Unknown entry."))?;
        let src = SOURCES
            .iter()
            .find(|s| s.scope == scope)
            .ok_or_else(|| t("Nieznany wpis.", "Unknown entry."))?;
        if !src.user {
            return Err(t(
                "Ten program startuje dla wszystkich użytkowników. Zmiana wymaga uprawnień administratora: użyj Menedżera zadań → Aplikacje autostartu.",
                "This app starts for all users. Changing it needs admin rights: use Task Manager → Startup apps.",
            ));
        }
        if !items(src).iter().any(|(n, _)| n == name) {
            return Err(t("Tego wpisu już nie ma.", "This entry no longer exists."));
        }
        let change_id = format!("startup:{id}");
        // Switching back what Bolid switched = undo the recorded change.
        if crate::fixes::is_applied(&change_id) {
            crate::fixes::revert(&change_id)?;
            if is_enabled(flag(src, name).as_deref()) == enable {
                return Ok(());
            }
        }
        let now = is_enabled(flag(src, name).as_deref());
        if now == enable {
            return Ok(());
        }
        let display = name.trim_end_matches(".lnk").to_string();
        crate::fixes::apply_reg_change(
            &change_id,
            t(format!("Autostart: {display}"), format!("Startup: {display}")),
            on_off(now),
            on_off(enable),
            &format!(r"{APPROVED}\{}", src.approved_key),
            name,
            crate::fixes::RegVal::Binary(flag_bytes(enable, filetime_now())),
        )
        .map(|_| ())
    }
}

/// Bolid's own startup entry: starts hidden in the tray, for automatic mode.
/// The installer's uninstaller removes a value with exactly this name.
#[cfg(windows)]
mod own {
    use super::*;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    const NAME: &str = "Bolid";
    const CHANGE: &str = "bolid_autorun";

    fn command() -> Result<String, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(format!("\"{}\" {}", exe.display(), crate::TRAY_ARG))
    }

    fn current() -> Option<String> {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN).ok()?.get_value(NAME).ok()
    }

    pub fn own_enabled() -> bool {
        current().is_some() && list().iter().any(|e| e.id == format!("user_run|{NAME}") && e.enabled)
    }

    pub fn set_own(enable: bool) -> Result<(), String> {
        if crate::fixes::is_applied(CHANGE) {
            crate::fixes::revert(CHANGE)?;
        }
        if !enable {
            // Our own entry from an earlier install, without a recorded change.
            if current().is_some() {
                RegKey::predef(HKEY_CURRENT_USER)
                    .open_subkey_with_flags(RUN, KEY_SET_VALUE)
                    .and_then(|k| k.delete_value(NAME))
                    .map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        crate::fixes::apply_reg_change(
            CHANGE,
            t("Autostart: Bolid", "Startup: Bolid"),
            on_off(false),
            t("Startuje z Windows, ukryty przy zegarze", "Starts with Windows, hidden by the clock"),
            RUN,
            NAME,
            crate::fixes::RegVal::String(command()?),
        )?;
        // Switched off in Task Manager earlier: that flag outlives the entry.
        if !own_enabled() {
            set_enabled(&format!("user_run|{NAME}"), true)?;
        }
        Ok(())
    }
}

#[cfg(windows)]
pub use own::{own_enabled, set_own};

#[cfg(not(windows))]
pub fn own_enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_own(_enable: bool) -> Result<(), String> {
    Err(t("To działa tylko w Windows.", "This only works on Windows."))
}

#[cfg(windows)]
pub use win::{list, off_flag, optional_enabled, set_enabled};

/// Names of the startup entries a one-click fix would switch off.
#[cfg(windows)]
pub fn optional_names() -> Vec<String> {
    optional_enabled().into_iter().map(|e| e.1).collect()
}

#[cfg(not(windows))]
pub fn optional_names() -> Vec<String> {
    vec![]
}

#[cfg(not(windows))]
pub fn list() -> Vec<Entry> {
    let _ = (filetime_now(), on_off(true), APPROVED, RUN, RUN32);
    vec![]
}

#[cfg(not(windows))]
pub fn set_enabled(_id: &str, _enable: bool) -> Result<(), String> {
    Err(t("To działa tylko w Windows.", "This only works on Windows."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_task_manager_flag() {
        assert!(is_enabled(None));
        assert!(is_enabled(Some(&[2, 0, 0, 0])));
        assert!(is_enabled(Some(&[6, 0])));
        assert!(!is_enabled(Some(&[3, 0, 0, 0])));
        assert!(!is_enabled(Some(&[7])));
    }

    #[test]
    fn writes_task_manager_flag() {
        let on = flag_bytes(true, 123);
        assert_eq!(on.len(), 12);
        assert_eq!(on[0], 2);
        assert!(on[1..].iter().all(|b| *b == 0));
        let off = flag_bytes(false, 0x0102);
        assert_eq!(off[0], 3);
        assert_eq!(&off[4..6], &[2, 1]);
        assert!(!is_enabled(Some(&off)));
    }
}

#[cfg(test)]
mod optional_tests {
    use super::is_optional;

    #[test]
    fn safe_list_skips_gaming_and_drivers() {
        assert!(is_optional("OneDrive"));
        assert!(is_optional("MicrosoftEdgeAutoLaunch_0123ABC"));
        assert!(is_optional("Spotify Web Helper"));
        assert!(!is_optional("Discord"));
        assert!(!is_optional("Steam"));
        assert!(!is_optional("RtkAudUService"));
        assert!(!is_optional("SecurityHealth"));
    }
}
