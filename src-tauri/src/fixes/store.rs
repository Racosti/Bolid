//! Saved changes live in a readable JSON file so the user (or support) can see
//! exactly what Bolid changed: %APPDATA%\Bolid\changes.json.
//! Every apply/undo is also appended to %APPDATA%\Bolid\log.txt.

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

fn base() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

pub(crate) fn dir() -> PathBuf {
    base().join("Bolid")
}

/// The app used to be called RigCheck and kept its data in %APPDATA%\RigCheck.
/// On the first start of Bolid, move that folder over so the list of changes,
/// backups and measurements stay (and every change can still be undone).
pub(crate) fn migrate_from_rigcheck() {
    migrate_dir(&base().join("RigCheck"), &dir());
}

fn migrate_dir(old: &std::path::Path, new: &std::path::Path) {
    if new.exists() || !old.is_dir() {
        return;
    }
    // Rename keeps everything in one step. If the old app still holds a file
    // open, copy instead and leave the old folder as it is.
    if std::fs::rename(old, new).is_err() && copy_dir(old, new).is_err() {
        let _ = std::fs::remove_dir_all(new);
        return;
    }
    // Undo steps can hold absolute paths to backups in the old folder
    // (registry exports), so point them at the new one.
    let changes = new.join("changes.json");
    if let Ok(text) = std::fs::read_to_string(&changes) {
        let fixed = repoint_paths(&text, old, new);
        if fixed != text {
            let tmp = new.join("changes.json.tmp");
            if std::fs::write(&tmp, &fixed).is_ok() {
                let _ = std::fs::rename(&tmp, &changes);
            }
        }
    }
    let line = format!("Moved data from {} to {}", old.display(), new.display());
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(new.join("log.txt")) {
        let _ = writeln!(f, "{} {line}", now());
    }
}

/// Replace the old folder with the new one in JSON text (paths are escaped there).
fn repoint_paths(json: &str, old: &std::path::Path, new: &std::path::Path) -> String {
    let esc = |p: &std::path::Path| {
        let q = serde_json::to_string(&p.to_string_lossy()).unwrap_or_default();
        q.trim_matches('"').to_string()
    };
    let (o, n) = (esc(old), esc(new));
    if o.is_empty() {
        return json.to_string();
    }
    json.replace(&o, &n)
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let target = to.join(entry.file_name());
        if ty.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if ty.is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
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

/// One lock for every read-modify-write of changes.json. Fixes run in parallel
/// (e.g. "Fix everything" waiting for the admin prompt while the user switches
/// a startup app off), so each update reads the file again under this lock;
/// otherwise one would overwrite the other's record and lose its undo steps.
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Read the list, change it and save it, without another update in between.
pub fn update<R>(f: impl FnOnce(&mut Vec<Change>) -> Result<R, String>) -> Result<R, String> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut changes = load()?;
    let r = f(&mut changes)?;
    save(&changes)?;
    Ok(r)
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

    #[test]
    fn migrates_old_folder_and_repoints_backup_paths() {
        let root = std::env::temp_dir().join(format!("bolid-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let old = root.join("RigCheck");
        let new = root.join("Bolid");
        std::fs::create_dir_all(old.join("backup")).unwrap();
        std::fs::write(old.join("backup").join("k.reg"), "x").unwrap();
        let reg = old.join("backup").join("k.reg");
        let json = serde_json::to_string(&serde_json::json!([{ "file": reg.to_string_lossy() }])).unwrap();
        std::fs::write(old.join("changes.json"), &json).unwrap();

        migrate_dir(&old, &new);

        assert!(!old.exists());
        assert!(new.join("backup").join("k.reg").exists());
        let moved = std::fs::read_to_string(new.join("changes.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&moved).unwrap();
        assert_eq!(v[0]["file"], new.join("backup").join("k.reg").to_string_lossy().as_ref());
        // A second start changes nothing.
        migrate_dir(&old, &new);
        assert!(new.join("changes.json").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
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
