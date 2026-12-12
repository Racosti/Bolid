//! Drives: SSD or HDD, and is there enough free space?

use super::{t, Category, CheckResult, Status};
use sysinfo::{DiskKind, Disks};

const ID: &str = "storage";
const CAT: Category = Category::Hardware;
const GB: u64 = 1024 * 1024 * 1024;

fn title() -> String {
    t("Dyski", "Drives")
}

/// True when a drive is nearly full: under 10% or under 20 GB free.
pub fn is_low_space(free: u64, total: u64) -> bool {
    total > 0 && (free * 10 < total || free < 20 * GB)
}

pub fn check() -> CheckResult {
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return CheckResult::unknown(
            ID,
            title(),
            CAT,
            t(
                "Nie udało się odczytać listy dysków.",
                "Could not read the drive list.",
            ),
        );
    };
    let mut status = Status::Ok;
    let mut rec: Vec<String> = vec![];
    let mut has_hdd = false;
    let mut items = vec![];
    for d in disks.iter() {
        let mount = d.mount_point().display().to_string();
        let free = d.available_space();
        let total = d.total_space();
        let kind = match d.kind() {
            DiskKind::SSD => "SSD".to_string(),
            DiskKind::HDD => {
                has_hdd = true;
                "HDD".to_string()
            }
            _ => t("nieznany", "unknown"),
        };
        if is_low_space(free, total) {
            status = Status::Warn;
            rec.push(t(
                format!("Na dysku {mount} zostało mało miejsca. Zwolnij miejsce, bo Windows i gry potrzebują go na pliki tymczasowe i aktualizacje."),
                format!("Drive {mount} is nearly full. Free up space, because Windows and games need it for temporary files and updates."),
            ));
        }
        items.push(t(
            format!("{mount} – {kind}, wolne {} z {} GB", free / GB, total / GB),
            format!("{mount} – {kind}, {} of {} GB free", free / GB, total / GB),
        ));
    }
    if has_hdd {
        if status == Status::Ok {
            status = Status::Info;
        }
        rec.push(t(
            "Masz dysk HDD. Instaluj gry na SSD: szybciej się wczytują i mniej się przycinają.",
            "You have an HDD. Install games on an SSD: they load faster and stutter less.",
        ));
    }
    if rec.is_empty() {
        rec.push(super::nothing_to_change());
    }
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status,
        found: t(format!("Wykryte dyski: {}", items.len()), format!("Drives found: {}", items.len())),
        recommendation: rec.join(" "),
        details: t(
            "Wiele nowych gier wymaga SSD. Prawie pełny dysk spowalnia Windows i może psuć aktualizacje gier.",
            "Many new games require an SSD. A nearly full drive slows Windows down and can break game updates.",
        ),
        items,
    }
}

#[cfg(test)]
mod tests {
    use super::{is_low_space, GB};

    #[test]
    fn low_space_rules() {
        assert!(is_low_space(5 * GB, 1000 * GB));
        assert!(is_low_space(15 * GB, 100 * GB));
        assert!(!is_low_space(200 * GB, 1000 * GB));
    }
}
