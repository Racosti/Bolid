//! Saved changes live in a readable JSON file so the user (or support) can see
//! exactly what Bolid changed: %APPDATA%\Bolid\changes.json.
//! Every apply/undo is also appended to %APPDATA%\Bolid\log.txt.

use super::Undo;
use crate::i18n::t;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Second copy of changes.json, written together with it. Used when the main
/// file can't be read: without the old values nothing could be undone.
const BACKUP: &str = "changes.bak.json";
/// Holds the time of the copy that was used, until the user has seen the notice.
const NOTICE: &str = "changes.recovered";

enum Read {
    Good(Vec<Change>),
    Missing,
    /// The file is there but is not a list of changes.
    Damaged,
}

/// Errors are for a file that can't be opened right now (e.g. held by an
/// antivirus). That is not damage, so nothing is replaced then.
fn read(path: &Path) -> Result<Read, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(match std::str::from_utf8(&bytes).ok().and_then(|s| from_json(s).ok()) {
            Some(c) => Read::Good(c),
            None => Read::Damaged,
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Read::Missing),
        Err(e) => Err(e.to_string()),
    }
}

struct Loaded {
    changes: Vec<Change>,
    /// The main file is unusable, so this is the copy.
    from_backup: bool,
    has_backup: bool,
}

fn load_in(dir: &Path) -> Result<Loaded, String> {
    let main = read(&dir.join("changes.json"))?;
    let backup = read(&dir.join(BACKUP));
    let has_backup = matches!(backup, Ok(Read::Good(_)));
    match (main, backup) {
        (Read::Good(changes), _) => Ok(Loaded { changes, from_backup: false, has_backup }),
        (_, Ok(Read::Good(changes))) => Ok(Loaded { changes, from_backup: true, has_backup }),
        (Read::Missing, Ok(Read::Missing)) => Ok(Loaded { changes: vec![], from_backup: false, has_backup }),
        // Never pretend the list is empty: something may still be changed.
        _ => Err(t(
            "Lista zmian i jej kopia są uszkodzone, więc Bolid nie wie, co cofnąć. Do czasu założenia nowej listy (strona Historia zmian) niczego nie zmienię.",
            "The list of changes and its copy are damaged, so Bolid doesn't know what to undo. Until a new list is started (Change history page) nothing will be changed.",
        )),
    }
}

/// Only reads. A damaged file is replaced in `update`, under the lock.
pub fn load() -> Result<Vec<Change>, String> {
    load_in(&dir()).map(|l| l.changes)
}

/// One lock for every read-modify-write of changes.json. Fixes run in parallel
/// (e.g. "Fix everything" waiting for the admin prompt while the user switches
/// a startup app off), so each update reads the file again under this lock;
/// otherwise one would overwrite the other's record and lose its undo steps.
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Read the list, change it and save it, without another update in between.
pub fn update<R>(f: impl FnOnce(&mut Vec<Change>) -> Result<R, String>) -> Result<R, String> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    update_in(&dir(), f)
}

fn update_in<R>(dir: &Path, f: impl FnOnce(&mut Vec<Change>) -> Result<R, String>) -> Result<R, String> {
    let Loaded { changes: before, from_backup, has_backup } = load_in(dir)?;
    let mut changes = before.clone();
    let r = f(&mut changes)?;
    if changes == before && !from_backup && (has_backup || changes.is_empty()) {
        return Ok(r);
    }
    if from_backup {
        let at = modified(&dir.join(BACKUP));
        set_aside(dir, "changes.json")?;
        let _ = std::fs::write(dir.join(NOTICE), at.to_string());
    }
    save_in(dir, &changes)?;
    Ok(r)
}

/// Keep a damaged file for a closer look instead of overwriting it.
pub(crate) fn set_aside(dir: &Path, name: &str) -> Result<(), String> {
    let stem = name.trim_end_matches(".json");
    match std::fs::rename(dir.join(name), dir.join(format!("{stem}.damaged-{}.json", now()))) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

fn modified(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn save_in(dir: &Path, changes: &[Change]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = to_json(changes)?;
    // The copy goes first. If it can't be written, an old one must not stay
    // behind: undoing from it could bring back something undone long ago.
    if write_file(&dir.join(BACKUP), &text).is_err() {
        let _ = std::fs::remove_file(dir.join(BACKUP));
    }
    write_file(&dir.join("changes.json"), &text)
}

/// Temp file, flushed to the drive, then renamed: a crash or power cut can
/// never leave a half-written list.
pub(crate) fn write_file(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let tmp = path.with_extension("json.tmp");
    let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    f.write_all(text.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// What the user should know about the list itself.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Health {
    /// The list was damaged and restored from a copy made at this time.
    pub recovered_at: Option<u64>,
    /// Both files are damaged: undo and fixes are blocked until a new list is started.
    pub broken: bool,
}

pub fn health() -> Health {
    health_in(&dir())
}

fn health_in(dir: &Path) -> Health {
    let notice = std::fs::read_to_string(dir.join(NOTICE)).ok();
    let damaged = |name| matches!(read(&dir.join(name)), Ok(Read::Damaged));
    Health {
        recovered_at: notice.map(|s| s.trim().parse().unwrap_or(0)),
        broken: load_in(dir).is_err() && (damaged("changes.json") || damaged(BACKUP)),
    }
}

pub fn notice_seen() {
    let _ = std::fs::remove_file(dir().join(NOTICE));
}

/// Start an empty list after both files were damaged. The old files stay next to it.
pub fn start_over() -> Result<(), String> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    start_over_in(&dir())?;
    log("NEW LIST: the damaged list of changes was set aside");
    Ok(())
}

fn start_over_in(dir: &Path) -> Result<(), String> {
    if !health_in(dir).broken {
        return Ok(());
    }
    set_aside(dir, "changes.json")?;
    set_aside(dir, BACKUP)?;
    save_in(dir, &[])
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

    fn change(id: &str) -> Change {
        Change {
            check_id: id.into(),
            title: id.into(),
            before: String::new(),
            after: String::new(),
            applied_at: 1,
            boost: false,
            undo: vec![Undo::PowerPlan { guid: "abc".into() }],
        }
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bolid-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn add(dir: &Path, id: &str) -> Result<(), String> {
        update_in(dir, |c| {
            c.push(change(id));
            Ok(())
        })
    }

    fn ids(dir: &Path) -> Vec<String> {
        load_in(dir).unwrap().changes.into_iter().map(|c| c.check_id).collect()
    }

    fn set_aside_files(dir: &Path) -> usize {
        std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".damaged-")).count()
    }

    #[test]
    fn damaged_list_comes_back_from_the_copy() {
        let d = folder("damaged");
        add(&d, "a").unwrap();
        add(&d, "b").unwrap();
        for bad in [&b"[{\"check_id\":"[..], b"", b"\xff\xfe\x00"] {
            std::fs::write(d.join("changes.json"), bad).unwrap();
            assert_eq!(ids(&d), ["a", "b"], "reading alone already uses the copy");
            assert_eq!(std::fs::read(d.join("changes.json")).unwrap(), bad, "reading writes nothing");
        }
        // An update that changes nothing still repairs the file.
        update_in(&d, |_| Ok(())).unwrap();
        assert!(matches!(read(&d.join("changes.json")), Ok(Read::Good(c)) if c.len() == 2));
        assert_eq!(set_aside_files(&d), 1);
        assert!(health_in(&d).recovered_at.is_some_and(|t| t > 0));
        add(&d, "c").unwrap();
        assert_eq!(ids(&d), ["a", "b", "c"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn both_damaged_is_an_error_not_an_empty_list() {
        let d = folder("both");
        add(&d, "a").unwrap();
        std::fs::write(d.join("changes.json"), "x").unwrap();
        std::fs::write(d.join(BACKUP), "x").unwrap();
        assert!(load_in(&d).is_err());
        assert!(add(&d, "b").is_err(), "no new change without a list to record it in");
        assert!(health_in(&d).broken);
        start_over_in(&d).unwrap();
        assert_eq!(set_aside_files(&d), 2);
        assert_eq!(health_in(&d), Health::default());
        add(&d, "b").unwrap();
        assert_eq!(ids(&d), ["b"]);
        start_over_in(&d).unwrap();
        assert_eq!(ids(&d), ["b"], "a healthy list is never thrown away");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn list_from_an_older_version_gets_a_copy() {
        let d = folder("old");
        assert!(load_in(&d).unwrap().changes.is_empty());
        std::fs::write(d.join("changes.json"), to_json(&[change("a")]).unwrap()).unwrap();
        update_in(&d, |_| Ok(())).unwrap();
        assert!(matches!(read(&d.join(BACKUP)), Ok(Read::Good(c)) if c.len() == 1));
        assert_eq!(health_in(&d), Health::default());
        let _ = std::fs::remove_dir_all(&d);
    }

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
