//! Cooling log: the same short CPU load test, repeated over months, to see if
//! cooling gets worse (dust, dried paste, a tired laptop fan).
//!
//! CPU temperature usually needs a kernel driver, which Bolid never installs,
//! so the main number is one Windows always gives: how fast the CPU really runs
//! under full load ("% Processor Performance") and how much work it gets done.
//! When cooling degrades, the CPU slows down to stay cool, and both drop.
//! Results go to %APPDATA%\Bolid\cooling.json.

use crate::i18n::t;
use serde::{Deserialize, Serialize};

/// Total test time; the second half is measured (the first warms the cooler up).
pub const SECS: u64 = 90;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoolingRun {
    pub at: u64,
    /// Work done per second in the measured half (arbitrary units, compare only on this PC).
    pub score: f64,
    /// Average real clock as % of the base clock under load.
    pub perf_pct: Option<f64>,
    /// Lowest "% Performance Limit" (below 100 = held back by heat or power).
    pub min_limit: Option<f64>,
    pub cpu_temp: Option<f64>,
    pub on_battery: bool,
    pub plan: String,
    /// Laptop: plugged in, yet the battery drained under load. None = can't say.
    #[serde(default)]
    pub weak_charger: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CoolingReport {
    pub runs: Vec<CoolingRun>,
    /// Plain-language comparison with the first comparable run.
    pub verdict: String,
    /// Days since the last run (None = never).
    pub days_since: Option<u64>,
}

/* ---------- Pure parts (tested) ---------- */

/// Compare the latest run with the first one made in the same conditions.
pub fn verdict(runs: &[CoolingRun]) -> String {
    let Some(last) = runs.last() else {
        return t(
            "Zrób pierwszy test teraz, gdy komputer chłodzi dobrze. Za miesiąc lub dwa powtórz go, a Bolid pokaże, czy chłodzenie się pogorszyło.",
            "Run the first test now, while cooling is fine. Repeat it in a month or two and Bolid will show whether cooling got worse.",
        );
    };
    let base = runs.iter().find(|r| r.on_battery == last.on_battery && r.plan == last.plan);
    let Some(base) = base.filter(|b| b.at != last.at) else {
        return t(
            "To pierwszy wynik w tych warunkach (zasilanie, plan zasilania). Powtórz test za kilka tygodni w podobnej temperaturze w pokoju.",
            "This is the first result in these conditions (power source, power plan). Repeat the test in a few weeks at a similar room temperature.",
        );
    };
    let pct = |a: f64, b: f64| if b > 0.0 { 100.0 * (a - b) / b } else { 0.0 };
    let score = pct(last.score, base.score);
    let when = days(last.at.saturating_sub(base.at));
    let temp = match (last.cpu_temp, base.cpu_temp) {
        (Some(a), Some(b)) => t(format!(" Temperatura CPU: {b:.0} → {a:.0}°C."), format!(" CPU temperature: {b:.0} → {a:.0}°C.")),
        _ => String::new(),
    };
    if score <= -8.0 {
        t(
            format!("Procesor pod obciążeniem robi o {:.0}% mniej niż {when} temu, bo zwalnia, żeby się nie przegrzać.{temp} To typowy znak kurzu w radiatorze lub zaschniętej pasty. Wyczyść wentylatory i filtry; w laptopie przyda się serwis.", -score),
            format!("Under load the CPU does {:.0}% less work than {when} ago, because it slows down to stay cool.{temp} A typical sign of dust in the heatsink or dried paste. Clean the fans and filters; a laptop may need a service.", -score),
        )
    } else if score <= -4.0 {
        t(
            format!("Wynik jest o {:.0}% niższy niż {when} temu.{temp} To może być cieplejszy pokój, ale warto zajrzeć do filtrów i wentylatorów.", -score),
            format!("The result is {:.0}% lower than {when} ago.{temp} It may be a warmer room, but check the filters and fans.", -score),
        )
    } else {
        t(
            format!("Chłodzenie trzyma poziom sprzed {when} (różnica {score:+.0}%).{temp}"),
            format!("Cooling holds the level of {when} ago (difference {score:+.0}%).{temp}"),
        )
    }
}

fn days(secs: u64) -> String {
    let d = secs / 86_400;
    if d < 1 {
        t("kilku godzin", "a few hours")
    } else {
        t(format!("{d} dni"), format!("{d} days"))
    }
}

/// A bit of floating-point and integer work that cannot be optimised away.
pub fn work(seed: u64, rounds: u32) -> u64 {
    let mut x = seed | 1;
    let mut f = 1.000_1f64;
    for _ in 0..rounds {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        f = f * 1.000_000_1 + (x & 0xff) as f64 * 1e-9;
    }
    x ^ f.to_bits()
}

/* ---------- Saved results ---------- */

fn file() -> std::path::PathBuf {
    crate::fixes::data_dir().join("cooling.json")
}

pub fn history() -> Vec<CoolingRun> {
    std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn report() -> CoolingReport {
    let runs = history();
    let days_since = runs.last().map(|r| crate::fixes::now().saturating_sub(r.at) / 86_400);
    let mut verdict = verdict(&runs);
    if runs.last().and_then(|r| r.weak_charger) == Some(true) {
        verdict = format!("{verdict} {}", crate::gameperf::charger_note());
    }
    CoolingReport { verdict, runs, days_since }
}

/// Keep the latest 24 runs, and always the first one for each power source and
/// plan: every later run is compared with it.
fn trim(all: &mut Vec<CoolingRun>) {
    let recent = all.len().saturating_sub(24);
    let mut bases: Vec<(bool, String)> = vec![];
    let mut i = 0;
    all.retain(|r| {
        let key = (r.on_battery, r.plan.clone());
        let base = !bases.contains(&key);
        if base {
            bases.push(key);
        }
        i += 1;
        base || i > recent
    });
}

fn save(r: &CoolingRun) {
    let mut all = history();
    all.push(r.clone());
    trim(&mut all);
    let f = file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(s) = serde_json::to_string_pretty(&all) {
        let _ = std::fs::write(f, s);
    }
}

/// Run the test: full load on every logical CPU for `SECS`, measuring the second half.
pub fn run() -> Result<CoolingReport, String> {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Arc;
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let stop = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicU64::new(0));
    let workers: Vec<_> = (0..threads)
        .map(|i| {
            let (stop, done) = (stop.clone(), done.clone());
            std::thread::spawn(move || {
                let mut acc = i as u64;
                while !stop.load(Ordering::Relaxed) {
                    acc = acc.wrapping_add(work(acc, 200_000));
                    done.fetch_add(1, Ordering::Relaxed);
                }
                acc
            })
        })
        .collect();
    let mut q = crate::pdh::Query::open();
    let idx = q.as_mut().map(|q| (q.add(r"\Processor Information(_Total)\% Processor Performance"), q.add(r"\Processor Information(_Total)\% Performance Limit")));
    let half = std::time::Duration::from_secs(SECS / 2);
    std::thread::sleep(half);
    let start_count = done.load(Ordering::Relaxed);
    let start = std::time::Instant::now();
    let (mut perf, mut limit, mut temps, mut power) = (vec![], vec![], vec![], vec![]);
    let mut comps = sysinfo::Components::new_with_refreshed_list().ok();
    if let Some(q) = &q {
        q.collect();
    }
    while start.elapsed() < half {
        std::thread::sleep(std::time::Duration::from_secs(1));
        if let (Some(q), Some((p, l))) = (&q, idx) {
            if q.collect() {
                perf.extend(q.first(p));
                limit.extend(q.first(l));
            }
        }
        power.extend(crate::battery::read());
        if let Some(c) = comps.as_mut() {
            c.refresh(false);
            temps.extend(c.iter().filter_map(|c| c.temperature()).filter(|t| *t > 0.0 && *t < 120.0).reduce(f32::max));
        }
    }
    let secs = start.elapsed().as_secs_f64();
    let count = done.load(Ordering::Relaxed) - start_count;
    stop.store(true, Ordering::Relaxed);
    for w in workers {
        let _ = w.join();
    }
    let avg = |v: &[f64]| (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64);
    let (on_battery, plan) = platform::power();
    let run = CoolingRun {
        at: crate::fixes::now(),
        score: count as f64 / secs,
        perf_pct: avg(&perf),
        min_limit: limit.iter().copied().reduce(f64::min),
        cpu_temp: temps.iter().copied().reduce(f32::max).map(f64::from),
        on_battery,
        plan,
        weak_charger: crate::battery::weak_charger(&power),
    };
    save(&run);
    Ok(report())
}

#[cfg(windows)]
mod platform {
    pub fn power() -> (bool, String) {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct B {
            battery_status: Option<u16>,
        }
        let on_battery = crate::checks::wmi()
            .ok()
            .and_then(|c| c.raw_query::<B>("SELECT BatteryStatus FROM Win32_Battery").ok())
            .and_then(|b| b.first().and_then(|b| b.battery_status))
            .is_some_and(|s| s == 1);
        (on_battery, crate::checks::power_plan::active_guid().unwrap_or_default())
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn power() -> (bool, String) {
        (false, String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(at: u64, score: f64) -> CoolingRun {
        CoolingRun { at, score, perf_pct: None, min_limit: None, cpu_temp: None, on_battery: false, plan: "p".into(), weak_charger: None }
    }

    #[test]
    fn first_run_is_never_dropped() {
        let mut all: Vec<_> = (0..40).map(|i| r(i, 100.0 - i as f64)).collect();
        trim(&mut all);
        assert_eq!((all.len(), all[0].at, all[1].at), (25, 0, 16));
        trim(&mut all);
        assert_eq!((all.len(), all[0].at), (25, 0));
    }

    #[test]
    fn compares_with_first_run() {
        crate::i18n::set_language("en");
        assert!(verdict(&[]).starts_with("Run the first test"));
        assert!(verdict(&[r(0, 100.0)]).starts_with("This is the first"));
        let worse = verdict(&[r(0, 100.0), r(60 * 86_400, 85.0)]);
        assert!(worse.contains("15% less") && worse.contains("60 days"), "{worse}");
        assert!(verdict(&[r(0, 100.0), r(86_400, 99.0)]).starts_with("Cooling holds"));
        let mut battery = r(10, 50.0);
        battery.on_battery = true;
        assert!(verdict(&[r(0, 100.0), battery]).starts_with("This is the first"));
        assert_ne!(work(1, 1000), work(2, 1000));
    }
}
