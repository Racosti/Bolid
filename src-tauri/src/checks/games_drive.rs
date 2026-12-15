//! Games installed on a hard disk (HDD) instead of an SSD. New games stream
//! textures all the time; on an HDD that shows as stutter and late textures.

use super::{t, Category, CheckResult, Status};

const ID: &str = "games_drive";
const CAT: Category = Category::Hardware;

fn title() -> String {
    t("Gry na dysku SSD", "Games on an SSD")
}

/// Status and lines for (game name, drive kind) pairs. `has_ssd`: the PC has an SSD to move them to.
pub fn judge(games: &[(String, String)], has_ssd: bool) -> (Status, String, String, Vec<String>) {
    let on_hdd: Vec<String> = games.iter().filter(|(_, k)| k == "HDD").map(|(n, _)| n.clone()).collect();
    if games.is_empty() {
        return (
            Status::Info,
            t("Nie znaleziono gier ze Steam, Epic ani GOG", "No Steam, Epic or GOG games found"),
            super::nothing_to_change(),
            vec![],
        );
    }
    if on_hdd.is_empty() {
        return (
            Status::Ok,
            t(format!("Żadna z {} gier nie leży na dysku HDD", games.len()), format!("None of {} games is on a hard disk", games.len())),
            super::nothing_to_change(),
            vec![],
        );
    }
    let rec = if has_ssd {
        t(
            "Przenieś te gry na SSD. W Steam: Ustawienia → Magazyn → zaznacz grę → Przenieś. W Epic i GOG trzeba przeinstalować grę na innym dysku.",
            "Move these games to the SSD. In Steam: Settings → Storage → select the game → Move. In Epic and GOG reinstall the game on the other drive.",
        )
    } else {
        t(
            "W tym komputerze nie ma dysku SSD. Tani dysk SSD (nawet 500 GB) na gry to jedna z najbardziej odczuwalnych zmian.",
            "This PC has no SSD. A cheap SSD (even 500 GB) for games is one of the most noticeable upgrades.",
        )
    };
    (
        if has_ssd { Status::Warn } else { Status::Info },
        t(format!("Gry na dysku HDD: {} z {}", on_hdd.len(), games.len()), format!("Games on a hard disk: {} of {}", on_hdd.len(), games.len())),
        rec,
        on_hdd,
    )
}

pub fn check() -> CheckResult {
    let games: Vec<(String, String)> = crate::games::list_basic().into_iter().map(|g| (g.name, g.drive)).collect();
    let has_ssd = sysinfo::Disks::new_with_refreshed_list()
        .map(|d| d.iter().any(|d| d.kind() == sysinfo::DiskKind::SSD))
        .unwrap_or(false);
    let (status, found, recommendation, items) = judge(&games, has_ssd);
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status,
        found,
        recommendation,
        details: t(
            "Nowe gry doczytują tekstury w trakcie grania. Z dysku HDD trwa to dłużej, więc pojawiają się przycięcia i rozmyte tekstury. Wiele nowych gier wręcz wymaga SSD.",
            "New games load textures while you play. From a hard disk that takes longer, which shows as stutter and blurry textures. Many new games require an SSD.",
        ),
        items,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdd_games_warn_only_when_there_is_an_ssd() {
        crate::i18n::set_language("en");
        let g = vec![("A".to_string(), "HDD".to_string()), ("B".to_string(), "SSD".to_string())];
        assert_eq!(judge(&g, true).0, Status::Warn);
        assert_eq!(judge(&g, true).3, vec!["A".to_string()]);
        assert_eq!(judge(&g, false).0, Status::Info);
        assert_eq!(judge(&g[1..], true).0, Status::Ok);
        assert_eq!(judge(&[], true).0, Status::Info);
    }
}
