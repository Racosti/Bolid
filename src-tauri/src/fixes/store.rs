//! Saved changes live in a readable JSON file so the user (or support) can see
//! exactly what RigCheck changed: %APPDATA%\RigCheck\changes.json.
//! Every apply/undo is also appended to %APPDATA%\RigCheck\log.txt.

use super::Undo;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Change {
    pub check_id: String,
    pub title: String,
    pub before: String,
    pub after: String,
    /// Unix time in seconds.
    pub applied_at: u64,
    /// Made by "Game optimization" (switched off together).
    #[serde(default)]
    pub boost: bool,
    pub undo: Vec<Undo>,
}

pub(crate) fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("RigCheck")
}

fn file() -> PathBuf {
    dir().join("changes.json")
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn load() -> Result<Vec<Change>, String> {
    match std::fs::read_to_string(file()) {
        Ok(s) => from_json(&s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}

pub fn save(changes: &[Change]) -> Result<(), String> {
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    // Write to a temp file first so a crash can never leave a half-written backup.
    let tmp = dir().join("changes.json.tmp");
    std::fs::write(&tmp, to_json(changes)?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file()).map_err(|e| e.to_string())
}

pub fn log(line: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(dir());
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir().join("log.txt"))
    {
        let _ = writeln!(f, "{} {line}", now());
    }
}

pub fn to_json(changes: &[Change]) -> Result<String, String> {
    serde_json::to_string_pretty(changes).map_err(|e| e.to_string())
}

pub fn from_json(s: &str) -> Result<Vec<Change>, String> {
    serde_json::from_str(s).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixes::RegVal;

    #[test]
    fn round_trips_changes() {
        let changes = vec![Change {
            check_id: "game_mode".into(),
            title: "Game Mode".into(),
            before: "Off".into(),
            after: "On".into(),
            applied_at: 1,
            boost: false,
            undo: vec![
                Undo::RegValue {
                    path: r"Software\Microsoft\GameBar".into(),
                    name: "AutoGameModeEnabled".into(),
                    previous: Some(RegVal::Dword(0)),
                },
                Undo::RegValue {
                    path: "x".into(),
                    name: "y".into(),
                    previous: None,
                },
                Undo::PowerPlan { guid: "abc".into() },
                Undo::Mouse { values: [6, 10, 1] },
            ],
        }];
        let json = to_json(&changes).unwrap();
        assert_eq!(from_json(&json).unwrap(), changes);
    }
}
