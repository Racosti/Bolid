//! How full the RAM is right now and which programs use the most.
//! Honest note: "RAM cleaners" that empty memory are placebo; closing programs is what helps.

use super::{t, Category, CheckResult, Status};
use sysinfo::{ProcessesToUpdate, System};

const ID: &str = "ram_usage";
const CAT: Category = Category::Programs;

fn title() -> String {
    t("Zajęta pamięć RAM", "RAM in use")
}

pub fn check() -> CheckResult {
    let Ok(mut sys) = System::new() else {
        return CheckResult::unknown(
            ID,
            title(),
            CAT,
            t("Nie udało się odczytać pamięci.", "Could not read memory."),
        );
    };
    sys.refresh_memory();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let total = sys.total_memory();
    if total == 0 {
        return CheckResult::unknown(
            ID,
            title(),
            CAT,
            t("Nie udało się odczytać pamięci.", "Could not read memory."),
        );
    }
    let used = sys.used_memory();
    let pct = used * 100 / total;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let mut per_app: std::collections::BTreeMap<String, u64> = Default::default();
    for p in sys.processes().values() {
        *per_app
            .entry(p.name().to_string_lossy().to_string())
            .or_default() += p.memory();
    }
    let mut apps: Vec<(String, u64)> = per_app.into_iter().collect();
    apps.sort_by_key(|a| std::cmp::Reverse(a.1));

    let status = if pct >= 85 {
        Status::Warn
    } else if pct >= 70 {
        Status::Info
    } else {
        Status::Ok
    };
    let fixable = status == Status::Warn && !crate::fixes::boost::closable_without_browsers().is_empty();
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable,
        fix: None,
        status,
        found: t(
            format!("Zajęte {pct}% ({:.1} z {:.1} GB)", used as f64 / GB, total as f64 / GB),
            format!("{pct}% in use ({:.1} of {:.1} GB)", used as f64 / GB, total as f64 / GB),
        ),
        recommendation: match status {
            Status::Warn => t(
                "Pamięci jest mało. „Napraw” zamknie programy w tle, których gra nie potrzebuje. Możesz też zamknąć sam największe programy z listy.",
                "Memory is running low. \"Fix\" closes background apps the game doesn't need. You can also close the biggest apps below yourself.",
            ),
            Status::Info => t(
                "Jest jeszcze zapas, ale ciężkie gry mogą go potrzebować.",
                "There is some headroom, but heavy games may need it.",
            ),
            _ => super::nothing_to_change(),
        },
        details: t(
            "Gdy RAM się kończy, Windows przenosi dane na dysk i gra zaczyna się przycinać. Programy typu „czyszczenie RAM” tylko przenoszą dane na dysk i zwykle pogarszają sprawę, dlatego RigCheck ich nie udaje. Pomaga zamknięcie zbędnych programów.",
            "When RAM runs out, Windows moves data to disk and the game starts to stutter. \"RAM cleaner\" tools just push data to disk and usually make it worse, so RigCheck doesn't pretend to do that. Closing unneeded apps is what helps.",
        ),
        items: apps
            .into_iter()
            .take(6)
            .map(|(n, m)| format!("{n} – {} MB", m / (1024 * 1024)))
            .collect(),
    }
}
