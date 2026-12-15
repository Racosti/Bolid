//! Disk space: drives, which of your folders are biggest, and your largest
//! files. Read-only: RigCheck only shows them and can open their folder in
//! Explorer, where you decide what to delete.

use crate::i18n::t;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
pub struct Drive {
    pub mount: String,
    pub name: String,
    pub kind: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Sized {
    pub name: String,
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Usage {
    /// Top-level folders of your user folder, biggest first.
    pub folders: Vec<Sized>,
    /// Biggest single files, biggest first.
    pub files: Vec<Sized>,
    /// The scan stopped early because it took too long.
    pub partial: bool,
}

pub fn drives() -> Vec<Drive> {
    use sysinfo::{DiskKind, Disks};
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return vec![];
    };
    disks
        .iter()
        .filter(|d| d.total_space() > 0)
        .map(|d| Drive {
            mount: d.mount_point().display().to_string(),
            name: d.name().to_string_lossy().to_string(),
            kind: match d.kind() {
                DiskKind::SSD => "SSD".into(),
                DiskKind::HDD => "HDD".into(),
                _ => String::new(),
            },
            total: d.total_space(),
            free: d.available_space(),
        })
        .collect()
}

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

const MIN_FILE: u64 = 100 * 1024 * 1024;
const MAX_FILES: usize = 30;

struct Walk {
    deadline: Instant,
    partial: bool,
    files: Vec<Sized>,
}

impl Walk {
    fn dir(&mut self, dir: &Path) -> u64 {
        if Instant::now() > self.deadline {
            self.partial = true;
            return 0;
        }
        let Ok(rd) = std::fs::read_dir(dir) else {
            return 0;
        };
        let mut total = 0;
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                total += self.dir(&e.path());
            } else if ft.is_file() {
                let len = e.metadata().map(|m| m.len()).unwrap_or(0);
                total += len;
                if len >= MIN_FILE {
                    self.add_file(&e.path(), len);
                }
            }
        }
        total
    }

    fn add_file(&mut self, p: &Path, size: u64) {
        self.files.push(Sized {
            name: p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            path: p.display().to_string(),
            size,
        });
        if self.files.len() > MAX_FILES * 2 {
            self.trim();
        }
    }

    fn trim(&mut self) {
        self.files.sort_by_key(|x| std::cmp::Reverse(x.size));
        self.files.truncate(MAX_FILES);
    }
}

/// Sizes of the folders in `root` and the biggest files in it, within `limit`.
/// `AppData` is skipped: it holds program data, not your files.
pub fn scan_dir(root: &Path, limit: Duration) -> Usage {
    let mut w = Walk {
        deadline: Instant::now() + limit,
        partial: false,
        files: vec![],
    };
    let mut folders = vec![];
    let mut loose = 0;
    if let Ok(rd) = std::fs::read_dir(root) {
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if ft.is_dir() {
                if name.eq_ignore_ascii_case("AppData") || name.starts_with('.') {
                    continue;
                }
                let size = w.dir(&e.path());
                if size > 0 {
                    folders.push(Sized { name, path: e.path().display().to_string(), size });
                }
            } else if ft.is_file() {
                let len = e.metadata().map(|m| m.len()).unwrap_or(0);
                loose += len;
                if len >= MIN_FILE {
                    w.add_file(&e.path(), len);
                }
            }
        }
    }
    let _ = loose;
    folders.sort_by_key(|x| std::cmp::Reverse(x.size));
    w.trim();
    Usage {
        folders,
        files: w.files,
        partial: w.partial,
    }
}

/// Scan your user folder (at most 30 seconds).
pub fn usage() -> Usage {
    match home() {
        Some(h) => scan_dir(&h, Duration::from_secs(30)),
        None => Usage::default(),
    }
}

/// Open Explorer with the file selected. Only paths inside your user folder.
pub fn reveal(path: &str) -> Result<(), String> {
    let p = PathBuf::from(path);
    let inside = home().is_some_and(|h| p.starts_with(h));
    if !inside || !p.exists() {
        return Err(t("Tego pliku już nie ma.", "This file no longer exists."));
    }
    let arg = if p.is_dir() {
        format!("\"{}\"", p.display())
    } else {
        format!("/select,\"{}\"", p.display())
    };
    crate::shell::open("explorer.exe", &arg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_big_folders_and_files() {
        let d = std::env::temp_dir().join(format!("rigcheck-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Videos/sub")).unwrap();
        std::fs::create_dir_all(d.join("AppData")).unwrap();
        std::fs::create_dir_all(d.join("Empty")).unwrap();
        let f = std::fs::File::create(d.join("Videos/sub/big.mkv")).unwrap();
        f.set_len(MIN_FILE + 1).unwrap(); // sparse, no real disk use
        std::fs::write(d.join("AppData/x"), [0u8; 10]).unwrap();
        let u = scan_dir(&d, Duration::from_secs(10));
        assert_eq!(u.folders.len(), 1);
        assert_eq!(u.folders[0].name, "Videos");
        assert_eq!(u.files.len(), 1);
        assert_eq!(u.files[0].name, "big.mkv");
        assert!(!u.partial);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
