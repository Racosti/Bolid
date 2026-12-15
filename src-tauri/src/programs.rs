//! Installed programs, biggest first, with their own uninstaller.
//!
//! RigCheck never removes files itself: "Uninstall" starts the program's own
//! uninstaller (the same one Windows Settings uses), which asks its own questions.
//! The command is looked up again in the registry at click time; the UI only
//! sends an id, never a command.

use crate::i18n::t;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// Size reported by the installer, in bytes (may be missing or rough).
    pub size: Option<u64>,
    /// YYYY-MM-DD when known.
    pub installed: Option<String>,
    pub can_uninstall: bool,
}

/// What RigCheck remembers about a program when its uninstaller is started,
/// so it can look for leftovers once the program is gone.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub install_location: String,
}

static UNINSTALLED: std::sync::Mutex<Vec<Snapshot>> = std::sync::Mutex::new(Vec::new());

pub fn snapshot(id: &str) -> Option<Snapshot> {
    UNINSTALLED.lock().ok()?.iter().find(|s| s.id == id).cloned()
}

#[cfg_attr(not(windows), allow(dead_code))]
fn remember(s: Snapshot) {
    if let Ok(mut v) = UNINSTALLED.lock() {
        v.retain(|x| x.id != s.id);
        v.push(s);
    }
}

/// "20240131" → "2024-01-31".
pub fn format_date(s: &str) -> Option<String> {
    let s = s.trim();
    (s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("{}-{}-{}", &s[..4], &s[4..6], &s[6..]))
}

/// Windows updates and hotfixes are listed under the same key; hide them.
pub fn is_update(name: &str, release_type: &str) -> bool {
    let rt = release_type.to_lowercase();
    rt.contains("update") || rt.contains("hotfix") || name.starts_with("KB") && name[2..].starts_with(|c: char| c.is_ascii_digit())
}

#[cfg(windows)]
mod win {
    use super::*;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
    use winreg::{RegKey, HKEY};

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

    /// (id prefix, root, view flag)
    const SOURCES: [(&str, HKEY, u32); 3] = [
        ("m64", HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        ("m32", HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
        ("u", HKEY_CURRENT_USER, 0),
    ];

    fn open(src: &str, sub: Option<&str>) -> Option<RegKey> {
        let (_, root, view) = SOURCES.iter().find(|s| s.0 == src)?;
        let path = match sub {
            Some(s) => format!(r"{UNINSTALL}\{s}"),
            None => UNINSTALL.to_string(),
        };
        RegKey::predef(*root).open_subkey_with_flags(path, KEY_READ | view).ok()
    }

    fn s(k: &RegKey, name: &str) -> String {
        k.get_value::<String, _>(name).unwrap_or_default()
    }

    pub fn list() -> Vec<Program> {
        let mut out: Vec<Program> = vec![];
        for (src, _, _) in SOURCES {
            let Some(root) = open(src, None) else { continue };
            for sub in root.enum_keys().flatten() {
                let Ok(k) = root.open_subkey(&sub) else { continue };
                let name = s(&k, "DisplayName");
                if name.trim().is_empty()
                    || k.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1
                    || !s(&k, "ParentKeyName").is_empty()
                    || is_update(&name, &s(&k, "ReleaseType"))
                {
                    continue;
                }
                let version = s(&k, "DisplayVersion");
                // The same program is often listed in both views.
                if out.iter().any(|p| p.name == name && p.version == version) {
                    continue;
                }
                out.push(Program {
                    id: format!("{src}|{sub}"),
                    publisher: s(&k, "Publisher"),
                    size: k
                        .get_value::<u32, _>("EstimatedSize")
                        .ok()
                        .filter(|kb| *kb > 0)
                        .map(|kb| u64::from(kb) * 1024),
                    installed: format_date(&s(&k, "InstallDate")),
                    can_uninstall: !s(&k, "UninstallString").trim().is_empty(),
                    name,
                    version,
                });
            }
        }
        out.sort_by_key(|p| p.name.to_lowercase());
        out
    }

    pub fn uninstall(id: &str) -> Result<(), String> {
        let (src, sub) = id
            .split_once('|')
            .ok_or_else(|| t("Nieznany program.", "Unknown program."))?;
        let k = open(src, Some(sub)).ok_or_else(|| {
            t(
                "Tego programu już nie ma na liście. Odśwież listę.",
                "This program is no longer listed. Refresh the list.",
            )
        })?;
        let cmd = s(&k, "UninstallString");
        if cmd.trim().is_empty() {
            return Err(t(
                "Ten program nie ma deinstalatora. Spróbuj w Ustawieniach Windows → Aplikacje.",
                "This program has no uninstaller. Try Windows Settings → Apps.",
            ));
        }
        remember(Snapshot {
            id: id.to_string(),
            name: s(&k, "DisplayName"),
            publisher: s(&k, "Publisher"),
            install_location: s(&k, "InstallLocation"),
        });
        let (exe, args) = crate::shell::split_command(&cmd);
        crate::fixes::log(&format!("UNINSTALL started: {} ({cmd})", s(&k, "DisplayName")));
        crate::shell::open(&exe, &args)
    }

    /// Is the program with this id still in the list of installed programs?
    pub fn is_installed(id: &str) -> bool {
        id.split_once('|').is_some_and(|(src, sub)| open(src, Some(sub)).is_some())
    }

    /// Install folders of every program still installed (never offered as leftovers).
    pub fn install_locations() -> Vec<String> {
        let mut out = vec![];
        for (src, _, _) in SOURCES {
            let Some(root) = open(src, None) else { continue };
            for sub in root.enum_keys().flatten() {
                if let Ok(k) = root.open_subkey(&sub) {
                    let loc = s(&k, "InstallLocation");
                    if !loc.trim().is_empty() {
                        out.push(loc.trim().trim_matches('"').to_string());
                    }
                }
            }
        }
        out
    }
}

#[cfg(windows)]
pub use win::{install_locations, is_installed, list, uninstall};

#[cfg(not(windows))]
pub fn list() -> Vec<Program> {
    vec![]
}

#[cfg(not(windows))]
pub fn is_installed(_id: &str) -> bool {
    false
}

#[cfg(not(windows))]
pub fn install_locations() -> Vec<String> {
    vec![]
}

#[cfg(not(windows))]
pub fn uninstall(_id: &str) -> Result<(), String> {
    Err(t("To działa tylko w Windows.", "This only works on Windows."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(format_date("20240131").as_deref(), Some("2024-01-31"));
        assert_eq!(format_date("2024"), None);
        assert_eq!(format_date(""), None);
    }

    #[test]
    fn hides_updates() {
        assert!(is_update("KB5034441", ""));
        assert!(is_update("Something", "Security Update"));
        assert!(!is_update("KeePass", ""));
        assert!(!is_update("Steam", ""));
    }
}
