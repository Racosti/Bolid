//! Honest smoothness measurement of the running game, plus throttling.
//!
//! FPS and frame times come from Intel PresentMon (open source, MIT), bundled
//! with Bolid. It reads Windows' own frame events (ETW), so it needs
//! administrator rights: Windows shows its usual prompt. If the user says no,
//! Bolid still measures throttling, which needs no admin:
//! - CPU: Windows' "% Performance Limit" counter (below 100 = held back by
//!   heat or power limits),
//! - NVIDIA GPU: the reasons nvidia-smi reports for lower clocks.
//!
//! Results are saved to %APPDATA%\Bolid\measurements.json so the user can
//! compare with and without game optimization.

use crate::i18n::t;
use serde::{Deserialize, Serialize};

pub const SECONDS: u64 = 30;
/// Time to get back into the game after the admin prompt.
pub const GET_READY: u64 = 10;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FpsStats {
    pub frames: usize,
    pub avg_fps: f64,
    /// 1% low: FPS at the slowest 1% of frames.
    pub low1_fps: f64,
    pub max_frame_ms: f64,
    /// Frames that took much longer than the ones around them (visible hitches).
    pub stutters: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Throttle {
    pub samples: usize,
    /// Share of samples (0–100) where the CPU was held back below 95% of its limit.
    pub cpu_limited_pct: f64,
    /// Lowest "% Performance Limit" seen.
    pub cpu_min_limit: Option<f64>,
    /// NVIDIA: share of samples with each reason. None = no NVIDIA data.
    pub gpu_thermal_pct: Option<f64>,
    pub gpu_power_pct: Option<f64>,
    pub gpu_max_temp: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Measurement {
    pub at: u64,
    pub game: String,
    pub seconds: u64,
    /// Was game optimization on during the measurement.
    pub boost: bool,
    pub fps: Option<FpsStats>,
    pub throttle: Throttle,
    /// Plain-language notes (why there is no FPS, what throttling means).
    pub notes: Vec<String>,
    /// Graphics card and its driver version at the time (driver watch).
    #[serde(default)]
    pub gpu: Option<String>,
    #[serde(default)]
    pub driver: Option<String>,
    /// Windows build with update number, e.g. "26100.4652".
    #[serde(default)]
    pub os_build: Option<String>,
    /// Overlays and capture tools that were running.
    #[serde(default)]
    pub overlays: Vec<String>,
    /// Likely causes of the hitches ("stutter detective").
    #[serde(default)]
    pub causes: Vec<String>,
    /// Sync, latency and bottleneck advice.
    #[serde(default)]
    pub advice: Vec<String>,
    /// Average latency in ms and which PresentMon metric it is.
    #[serde(default)]
    pub latency_ms: Option<f64>,
    #[serde(default)]
    pub latency_kind: Option<String>,
    /// "gpu", "cpu" or "cap" (FPS held by a limit / V-Sync).
    #[serde(default)]
    pub bound: Option<String>,
    /// What else held the game back, for the upgrade advice: "vram", "ram".
    #[serde(default)]
    pub limits: Vec<String>,
    /// Laptop: plugged in, yet the battery drained under load. None = can't say.
    #[serde(default)]
    pub weak_charger: Option<bool>,
    /// The game was not in front for a noticeable part of the measurement, so
    /// the numbers are shown but never compared.
    #[serde(default)]
    pub unfocused: bool,
}

/* ---------- Pure parts (tested) ---------- */

/// Stats from frame times in milliseconds.
pub fn fps_stats(frames: &[f64]) -> Option<FpsStats> {
    let ft: Vec<f64> = frames.iter().copied().filter(|v| v.is_finite() && *v > 0.0).collect();
    if ft.len() < 10 {
        return None;
    }
    let total: f64 = ft.iter().sum();
    let mut sorted = ft.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    // 1% low as the average of the slowest 1% of frames.
    let n1 = (sorted.len() / 100).max(1);
    let slow: f64 = sorted.iter().rev().take(n1).sum::<f64>() / n1 as f64;
    let median = sorted[sorted.len() / 2];
    // A hitch: a frame over twice the median and at least 8 ms longer (felt, not noise).
    let stutters = ft.iter().filter(|&&v| v > median * 2.0 && v - median >= 8.0).count();
    Some(FpsStats {
        frames: ft.len(),
        avg_fps: 1000.0 * ft.len() as f64 / total,
        low1_fps: 1000.0 / slow,
        max_frame_ms: *sorted.last().unwrap_or(&0.0),
        stutters,
    })
}

/// One frame from PresentMon.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Frame {
    /// ms since the first frame (end of this frame).
    pub t: f64,
    pub ft: f64,
    pub gpu_busy: Option<f64>,
    pub latency: Option<f64>,
    pub mode: String,
    pub tearing: Option<bool>,
}

/// Frames from a PresentMon CSV, plus the name of the latency column found.
/// Takes the swap chain with the most frames.
pub fn parse_frames(csv: &str) -> (Vec<Frame>, Option<String>) {
    let mut lines = csv.lines();
    let Some(header) = lines.next() else { return (vec![], None) };
    let cols: Vec<&str> = header.split(',').map(str::trim).collect();
    let find = |names: &[&str]| cols.iter().position(|c| names.iter().any(|n| c.eq_ignore_ascii_case(n)));
    let Some(ft) = find(&["FrameTime", "MsBetweenPresents"]) else { return (vec![], None) };
    let chain = find(&["SwapChainAddress"]);
    let gpu = find(&["GPUBusy", "MsGPUBusy", "MsGPUActive"]);
    let mode = find(&["PresentMode"]);
    let tear = find(&["AllowsTearing"]);
    // Best latency metric available: PC latency needs Reflex-style markers,
    // display latency is always there in PresentMon 2.
    let lat_names = ["PCLatency", "MsPCLatency", "AllInputToPhotonLatency", "MsAllInputToPhotonLatency", "DisplayLatency", "MsDisplayLatency"];
    let lat_cols: Vec<(usize, &str)> = lat_names.iter().filter_map(|n| find(&[n]).map(|i| (i, *n))).collect();
    let mut by_chain: std::collections::HashMap<String, Vec<Vec<&str>>> = Default::default();
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        if f.get(ft).and_then(|v| v.trim().parse::<f64>().ok()).is_none() {
            continue;
        }
        let key = chain.and_then(|c| f.get(c)).unwrap_or(&"").to_string();
        by_chain.entry(key).or_default().push(f);
    }
    let Some(rows) = by_chain.into_values().max_by_key(Vec::len) else { return (vec![], None) };
    let num = |f: &[&str], i: Option<usize>| i.and_then(|i| f.get(i)).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite());
    // Use the first latency column that has numbers in most rows.
    let lat = lat_cols
        .into_iter()
        .find(|(i, _)| rows.iter().filter(|f| num(f, Some(*i)).is_some()).count() * 2 >= rows.len());
    let mut t = 0.0;
    let frames = rows
        .iter()
        .map(|f| {
            let ftv = num(f, Some(ft)).unwrap_or(0.0);
            t += ftv;
            Frame {
                t,
                ft: ftv,
                gpu_busy: num(f, gpu),
                latency: lat.and_then(|(i, _)| num(f, Some(i))),
                mode: mode.and_then(|i| f.get(i)).map(|s| s.trim().to_string()).unwrap_or_default(),
                tearing: tear.and_then(|i| f.get(i)).map(|s| s.trim() == "1"),
            }
        })
        .collect();
    (frames, lat.map(|(_, n)| n.trim_start_matches("Ms").to_string()))
}

/// Frame times from a PresentMon CSV. Takes the swap chain with the most frames.
#[cfg(test)]
pub fn parse_presentmon(csv: &str) -> Vec<f64> {
    parse_frames(csv).0.into_iter().map(|f| f.ft).collect()
}

/* ---------- Stutter detective ---------- */

/// What the PC was doing, sampled twice a second during the measurement.
#[derive(Debug, Clone, Default)]
pub struct Sample {
    /// ms since sampling started.
    pub t: f64,
    pub cpu_limit: Option<f64>,
    /// % of CPU time spent in drivers' deferred calls (what LatencyMon watches).
    pub dpc: Option<f64>,
    /// Pages read back from disk per second (RAM full).
    pub pages_in: Option<f64>,
    /// Game's graphics memory in bytes: dedicated (on the card) and shared (system RAM).
    pub vram_ded: Option<f64>,
    pub vram_shared: Option<f64>,
    /// Game's disk traffic in bytes per second.
    pub read_bps: f64,
    pub write_bps: f64,
    /// The busiest other program and its CPU use (% of one core).
    pub other: Option<(String, f64)>,
    /// Average load of the first and second half of the logical CPUs.
    pub halves: Option<(f64, f64)>,
}

/// PresentMon starts tracing a moment after sampling starts.
const PM_OFFSET_MS: f64 = 700.0;

/// End times (ms) of the hitch frames, same rule as `fps_stats`.
pub fn stutter_times(frames: &[Frame]) -> Vec<f64> {
    if frames.len() < 10 {
        return vec![];
    }
    let mut sorted: Vec<f64> = frames.iter().map(|f| f.ft).collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let median = sorted[sorted.len() / 2];
    frames.iter().filter(|f| f.ft > median * 2.0 && f.ft - median >= 8.0).map(|f| f.t).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Cause {
    Vram,
    Paging,
    DiskRead,
    DiskWrite,
    OtherApp,
    Drivers,
    Throttle,
    Unknown,
}

/// Which cause fits the samples around one hitch, most specific first.
pub fn cause_at(window: &[&Sample], vram_total: Option<f64>) -> (Cause, Option<String>) {
    const MB: f64 = 1024.0 * 1024.0;
    let max = |f: &dyn Fn(&Sample) -> Option<f64>| window.iter().filter_map(|s| f(s)).reduce(f64::max);
    let ded = max(&|s| s.vram_ded);
    let shared = max(&|s| s.vram_shared).unwrap_or(0.0);
    let vram_full = match (ded, vram_total) {
        (Some(d), Some(total)) if total > 0.0 => d >= total * 0.9 && shared >= 300.0 * MB,
        _ => shared >= 600.0 * MB,
    };
    if vram_full {
        return (Cause::Vram, None);
    }
    if max(&|s| s.pages_in).unwrap_or(0.0) >= 300.0 {
        return (Cause::Paging, None);
    }
    if max(&|s| Some(s.read_bps)).unwrap_or(0.0) >= 80.0 * MB {
        return (Cause::DiskRead, None);
    }
    if max(&|s| Some(s.write_bps)).unwrap_or(0.0) >= 8.0 * MB {
        return (Cause::DiskWrite, None);
    }
    if let Some((name, _)) = window
        .iter()
        .filter_map(|s| s.other.clone())
        .filter(|o| o.1 >= 80.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
    {
        return (Cause::OtherApp, Some(name));
    }
    if max(&|s| s.dpc).unwrap_or(0.0) >= 4.0 {
        return (Cause::Drivers, None);
    }
    if window.iter().filter_map(|s| s.cpu_limit).any(|l| l < 85.0) {
        return (Cause::Throttle, None);
    }
    (Cause::Unknown, None)
}

/// Likely hitch causes, most frequent first: (cause, hitches, programs involved).
fn hitch_causes(frames: &[Frame], samples: &[Sample], vram_total: Option<f64>) -> Vec<(Cause, usize, Vec<String>)> {
    let hitches = stutter_times(frames);
    if hitches.is_empty() || samples.is_empty() {
        return vec![];
    }
    let mut counts: std::collections::BTreeMap<Cause, (usize, Vec<String>)> = Default::default();
    for t in &hitches {
        let at = t + PM_OFFSET_MS;
        let window: Vec<&Sample> = samples.iter().filter(|s| s.t >= at - 1000.0 && s.t <= at + 1000.0).collect();
        let (c, who) = cause_at(&window, vram_total);
        let e = counts.entry(c).or_default();
        e.0 += 1;
        if let Some(w) = who {
            if !e.1.contains(&w) {
                e.1.push(w);
            }
        }
    }
    let total = hitches.len();
    let mut list: Vec<(Cause, usize, Vec<String>)> = counts.into_iter().map(|(c, (n, w))| (c, n, w)).collect();
    list.sort_by_key(|x| std::cmp::Reverse(x.1));
    list.into_iter()
        .filter(|(c, n, _)| *c == Cause::Unknown || *n >= 2 || *n * 3 >= total)
        .collect()
}

/// The same list in plain language.
pub fn diagnose(frames: &[Frame], samples: &[Sample], vram_total: Option<f64>) -> Vec<String> {
    let total = stutter_times(frames).len();
    hitch_causes(frames, samples, vram_total)
        .into_iter()
        .map(|(c, n, who)| cause_text(c, n, total, &who.join(", ")))
        .collect()
}

/// The causes that a hardware upgrade could remove, for the upgrade advice.
fn memory_limits(frames: &[Frame], samples: &[Sample], vram_total: Option<f64>) -> Vec<String> {
    hitch_causes(frames, samples, vram_total)
        .into_iter()
        .filter_map(|(c, _, _)| match c {
            Cause::Vram => Some("vram".to_string()),
            Cause::Paging => Some("ram".to_string()),
            _ => None,
        })
        .collect()
}

fn cause_text(c: Cause, n: usize, total: usize, who: &str) -> String {
    let lead = t(format!("{n} z {total} przycięć: "), format!("{n} of {total} hitches: "));
    let rest = match c {
        Cause::Vram => t(
            "zabrakło pamięci karty graficznej (VRAM), więc gra przeniosła część danych do wolniejszej pamięci RAM. Obniż jakość tekstur o jeden poziom albo rozdzielczość cieni.",
            "the graphics card ran out of memory (VRAM), so the game moved some data into slower system RAM. Lower texture quality by one step, or shadow resolution.",
        ),
        Cause::Paging => t(
            "zabrakło pamięci RAM i Windows doczytywał dane z dysku. Zamknij przeglądarkę i inne programy albo dołóż RAM.",
            "system RAM ran out and Windows read data back from the disk. Close the browser and other apps, or add RAM.",
        ),
        Cause::DiskRead => t(
            "gra w tym momencie mocno wczytywała dane z dysku (nowy obszar mapy). Na dysku HDD to typowe; na SSD przycięcia z tego powodu są krótsze.",
            "the game was loading a lot of data from disk at that moment (a new map area). Typical on a hard drive; on an SSD these hitches are shorter.",
        ),
        Cause::DiskWrite => t(
            "gra w tym czasie zapisywała dane, najczęściej budowała pamięć shaderów. Takie przycięcia zwykle znikają po kilku uruchomieniach i wracają po aktualizacji sterownika lub gry.",
            "the game was writing data at that time, usually building its shader cache. These hitches usually fade after a few sessions and return after a driver or game update.",
        ),
        Cause::OtherApp => t(
            format!("w tym momencie inny program mocno obciążał procesor: {who}. Zamknij go na czas gry."),
            format!("another program was using a lot of CPU at that moment: {who}. Close it while gaming."),
        ),
        Cause::Drivers => t(
            "sterowniki zajmowały procesor (wysokie DPC). Częste przyczyny: sterownik Wi-Fi lub karty sieciowej, audio, stary sterownik chipsetu. Zaktualizuj je; szczegóły pokaże program LatencyMon.",
            "drivers were holding the CPU (high DPC time). Common culprits: Wi-Fi or network, audio, an old chipset driver. Update them; LatencyMon shows the details.",
        ),
        Cause::Throttle => t(
            "procesor w tej chwili zwalniał przez temperaturę lub limit mocy.",
            "the CPU was slowing down from heat or a power limit at that moment.",
        ),
        Cause::Unknown => t(
            "nie widać przyczyny po stronie komputera. To zwykle sama gra (kompilacja shaderów w locie, wczytywanie świata) albo sieć.",
            "no cause visible on the PC side. Usually the game itself (shader compilation on the fly, world streaming) or the network.",
        ),
    };
    format!("{lead}{rest}")
}

/* ---------- Sync, latency and bottleneck advice ---------- */

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Advice {
    pub bound: Option<String>,
    pub latency_ms: Option<f64>,
    pub notes: Vec<String>,
}

pub fn advise(frames: &[Frame], refresh_hz: Option<u32>) -> Advice {
    let mut a = Advice::default();
    if frames.len() < 10 {
        return a;
    }
    let n = frames.len() as f64;
    let avg_ft = frames.iter().map(|f| f.ft).sum::<f64>() / n;
    let fps = 1000.0 / avg_ft;
    let lats: Vec<f64> = frames.iter().filter_map(|f| f.latency).collect();
    if !lats.is_empty() {
        a.latency_ms = Some(lats.iter().sum::<f64>() / lats.len() as f64);
    }
    // Held by a cap: almost every frame takes the same time, near a common limit.
    let steady = frames.iter().filter(|f| (f.ft - avg_ft).abs() <= avg_ft * 0.08).count() as f64 / n >= 0.9;
    let near_refresh = refresh_hz.is_some_and(|hz| (fps - hz as f64).abs() <= hz as f64 * 0.03);
    let gpu: Vec<f64> = frames.iter().filter_map(|f| f.gpu_busy).collect();
    let gpu_share = (gpu.len() * 2 >= frames.len()).then(|| gpu.iter().sum::<f64>() / gpu.len() as f64 / avg_ft);
    if steady && (near_refresh || [30.0, 60.0, 120.0, 144.0, 165.0, 240.0].iter().any(|c| (fps - c).abs() <= c * 0.02)) {
        a.bound = Some("cap".into());
        a.notes.push(t(
            format!("FPS trzyma się równo {fps:.0}: działa limit klatek lub V-Sync. Karta ma zapas, więc to dobry, płynny stan."),
            format!("FPS holds steady at {fps:.0}: a frame limit or V-Sync is active. The card has headroom, which is a good, smooth state."),
        ));
    } else if let Some(share) = gpu_share {
        if share >= 0.9 {
            a.bound = Some("gpu".into());
            a.notes.push(t(
                "Ogranicza karta graficzna (pracuje cały czas). Więcej FPS dadzą niższe ustawienia grafiki albo DLSS/FSR/XeSS. Gdy karta jest w 100% zajęta, rośnie opóźnienie: włącz NVIDIA Reflex / AMD Anti-Lag albo ustaw limit FPS trochę poniżej obecnych wyników.",
                "The graphics card is the limit (busy all the time). Lower graphics settings or DLSS/FSR/XeSS give more FPS. When the card is 100% busy, latency goes up: turn on NVIDIA Reflex / AMD Anti-Lag or cap FPS slightly below what you get now.",
            ));
        } else if share <= 0.75 {
            a.bound = Some("cpu".into());
            a.notes.push(t(
                "Ogranicza procesor (karta czeka na kolejne klatki). Obniżanie grafiki niewiele da; pomogą ustawienia obciążające CPU (zasięg widzenia, tłum, fizyka) i zamknięcie programów w tle.",
                "The processor is the limit (the card waits for frames). Lowering graphics won't help much; settings that load the CPU (view distance, crowds, physics) and closing background apps will.",
            ));
        }
    }
    if let Some(hz) = refresh_hz.filter(|h| *h >= 50) {
        let tearing = frames.iter().filter(|f| f.tearing == Some(true)).count() * 2 >= frames.len();
        if fps > hz as f64 * 1.02 && tearing {
            let cap = hz.saturating_sub(3);
            a.notes.push(t(
                format!("FPS ({fps:.0}) jest powyżej odświeżania monitora ({hz} Hz), więc G-Sync/FreeSync nie działa i obraz może się rozrywać. Jeśli masz G-Sync/FreeSync: ustaw limit FPS na {cap} i V-Sync w panelu sterownika (zalecenie Blur Busters) albo włącz Reflex/Anti-Lag, które robią to samo."),
                format!("FPS ({fps:.0}) is above the monitor's refresh rate ({hz} Hz), so G-Sync/FreeSync is not active and the image may tear. If you have G-Sync/FreeSync: cap FPS at {cap} and turn on V-Sync in the driver panel (Blur Busters' advice), or enable Reflex/Anti-Lag, which do the same."),
            ));
        }
    }
    let composed = frames.iter().filter(|f| f.mode.to_lowercase().starts_with("composed")).count() * 2 >= frames.len();
    if composed {
        a.notes.push(t(
            "Obraz gry przechodzi przez kompozytor Windows (tryb „Composed”), co dodaje opóźnienie. Ustaw w grze pełny ekran albo włącz „Optymalizacje gier w oknie” (karta na stronie Sprawdzenie).",
            "The game's image goes through the Windows compositor (\"Composed\" mode), which adds latency. Use fullscreen in the game, or turn on \"Optimizations for windowed games\" (card on the Checkup page).",
        ));
    }
    a
}

/* ---------- Overlays, driver ---------- */

/// Overlays and capture tools that hook into games. (exe, name)
pub const OVERLAYS: &[(&str, &str)] = &[
    ("gameoverlayui.exe", "Steam"),
    ("nvidia overlay.exe", "NVIDIA"),
    ("rtss.exe", "RivaTuner (RTSS)"),
    ("msiafterburner.exe", "MSI Afterburner"),
    ("gamebar.exe", "Xbox Game Bar"),
    ("discord.exe", "Discord"),
    ("medal.exe", "Medal"),
    ("overwolf.exe", "Overwolf"),
    ("obs64.exe", "OBS"),
];

pub fn overlays_in(names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = OVERLAYS
        .iter()
        .filter(|(exe, _)| names.iter().any(|n| n.eq_ignore_ascii_case(exe)))
        .map(|(_, label)| label.to_string())
        .collect();
    out.dedup();
    out
}

/// Windows driver version to the version people know: NVIDIA 32.0.15.7247 -> 572.47.
pub fn nice_driver(gpu: &str, version: &str) -> String {
    if gpu.to_lowercase().contains("nvidia") {
        let digits: String = version.chars().filter(char::is_ascii_digit).collect();
        if digits.len() >= 5 {
            let last = &digits[digits.len() - 5..];
            return format!("{}.{}", &last[..3], &last[3..]);
        }
    }
    version.to_string()
}

/// Per-half CPU loads -> note for dual-CCD Ryzen X3D (first half = CCD0 with the V-Cache).
pub fn ccd_note(samples: &[Sample]) -> Option<String> {
    let h: Vec<(f64, f64)> = samples.iter().filter_map(|s| s.halves).collect();
    if h.len() < 4 {
        return None;
    }
    let a = h.iter().map(|x| x.0).sum::<f64>() / h.len() as f64;
    let b = h.iter().map(|x| x.1).sum::<f64>() / h.len() as f64;
    Some(if b > a + 15.0 {
        t(
            format!("Gra działała głównie na rdzeniach BEZ 3D V-Cache (CCD0: {a:.0}%, CCD1: {b:.0}%). Sprawdź kartę „Rdzenie dla gier” na stronie Sprawdzenie i zaznacz w Game Bar (Win+G) „Zapamiętaj, że to gra”."),
            format!("The game ran mostly on the cores WITHOUT 3D V-Cache (CCD0: {a:.0}%, CCD1: {b:.0}%). See the \"Cores for games\" card on the Checkup page and tick \"Remember this is a game\" in Game Bar (Win+G)."),
        )
    } else {
        t(
            format!("Gra działała na rdzeniach z 3D V-Cache (CCD0: {a:.0}%, CCD1: {b:.0}%). Tak ma być."),
            format!("The game ran on the 3D V-Cache cores (CCD0: {a:.0}%, CCD1: {b:.0}%). As it should."),
        )
    })
}

/// nvidia-smi "clocks_throttle_reasons.active" bitmask, e.g. "0x0000000000000004".
pub fn parse_reasons(s: &str) -> Option<u64> {
    let s = s.trim();
    u64::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}
pub const SW_POWER_CAP: u64 = 0x4;
pub const THERMAL: u64 = 0x20 | 0x40; // software + hardware thermal slowdown
pub const HW_SLOWDOWN: u64 = 0x8 | 0x80;

/// Summarize samples. `cpu`: % Performance Limit values; `gpu`: (reasons, temperature).
pub fn summarize(cpu: &[f64], gpu: &[(u64, f64)]) -> Throttle {
    let pct = |n: usize, of: usize| if of == 0 { 0.0 } else { 100.0 * n as f64 / of as f64 };
    Throttle {
        samples: cpu.len().max(gpu.len()),
        cpu_limited_pct: pct(cpu.iter().filter(|&&v| v < 95.0).count(), cpu.len()),
        cpu_min_limit: cpu.iter().copied().reduce(f64::min),
        gpu_thermal_pct: (!gpu.is_empty()).then(|| pct(gpu.iter().filter(|g| g.0 & (THERMAL | HW_SLOWDOWN) != 0).count(), gpu.len())),
        gpu_power_pct: (!gpu.is_empty()).then(|| pct(gpu.iter().filter(|g| g.0 & SW_POWER_CAP != 0).count(), gpu.len())),
        gpu_max_temp: gpu.iter().map(|g| g.1).reduce(f64::max),
    }
}

/// What the throttling numbers mean, in plain words.
pub fn throttle_notes(th: &Throttle) -> Vec<String> {
    let mut out = vec![];
    if th.cpu_limited_pct >= 20.0 {
        out.push(t(
            format!("Procesor był przyhamowany przez {:.0}% czasu (najniżej do {:.0}% swojej mocy). Zwykle to temperatura lub limit zasilania: wyczyść kurz, sprawdź chłodzenie i pastę, w laptopie użyj podstawki i zasilacza.", th.cpu_limited_pct, th.cpu_min_limit.unwrap_or(0.0)),
            format!("The processor was held back {:.0}% of the time (down to {:.0}% of its power). Usually heat or a power limit: clean the dust, check cooling and paste; on a laptop use a stand and the charger.", th.cpu_limited_pct, th.cpu_min_limit.unwrap_or(0.0)),
        ));
    } else if th.cpu_min_limit.is_some() {
        out.push(t("Procesor nie zwalniał.", "The processor did not slow down."));
    }
    match th.gpu_thermal_pct {
        Some(p) if p >= 10.0 => out.push(t(
            format!("Karta graficzna zwalniała z powodu temperatury przez {p:.0}% czasu{}. Sprawdź wentylatory i przepływ powietrza w obudowie.", th.gpu_max_temp.map(|v| format!(" (maks. {v:.0}°C)")).unwrap_or_default()),
            format!("The graphics card slowed down because of heat {p:.0}% of the time{}. Check the fans and airflow in the case.", th.gpu_max_temp.map(|v| format!(" (max {v:.0}°C)")).unwrap_or_default()),
        )),
        Some(_) => out.push(t(
            format!("Karta graficzna nie zwalniała z powodu temperatury{}.", th.gpu_max_temp.map(|v| format!(" (maks. {v:.0}°C)")).unwrap_or_default()),
            format!("The graphics card did not slow down from heat{}.", th.gpu_max_temp.map(|v| format!(" (max {v:.0}°C)")).unwrap_or_default()),
        )),
        None => out.push(t(
            "Powody zwalniania karty można odczytać tylko dla kart NVIDIA (bez instalowania sterowników jądra).",
            "Reasons for GPU slowdowns can only be read on NVIDIA cards (without installing kernel drivers).",
        )),
    }
    if th.gpu_power_pct.is_some_and(|p| p >= 50.0) {
        out.push(t(
            "Karta pracowała na swoim limicie mocy. To normalne przy pełnym obciążeniu, a nie usterka.",
            "The graphics card ran at its power limit. That is normal at full load, not a fault.",
        ));
    }
    out
}

/// For a laptop whose battery drains under load although it is plugged in.
pub fn charger_note() -> String {
    t(
        "Laptop był podłączony, a mimo to bateria się rozładowywała: zasilacz daje mniej prądu, niż potrzeba pod obciążeniem. Użyj oryginalnego zasilacza (nie słabszego USB-C). Jeśli to oryginalny, tak może działać tryb najwyższej wydajności.",
        "The laptop was plugged in, yet the battery drained: the charger delivers less power than the load needs. Use the original charger (not a weaker USB-C one). If it is the original, the highest performance mode may simply work this way.",
    )
}

/* ---------- Saved results ---------- */

fn file() -> std::path::PathBuf {
    crate::fixes::data_dir().join("measurements.json")
}

pub fn history() -> Vec<Measurement> {
    std::fs::read_to_string(file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Keep the last 10 measurements of each game, so measuring one game often
/// doesn't push the others out, and at most 200 in total.
fn trim(all: &mut Vec<Measurement>) {
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut kept: Vec<Measurement> = vec![];
    for m in all.drain(..).rev() {
        let n = seen.entry(m.game.to_lowercase()).or_default();
        *n += 1;
        if *n <= 10 && kept.len() < 200 {
            kept.push(m);
        }
    }
    kept.reverse();
    *all = kept;
}

/// Was the game out of focus long enough to spoil the numbers? Known only
/// where Windows could say which window is in front.
fn lost_focus(focus: &[bool]) -> bool {
    let away = focus.iter().filter(|f| !**f).count();
    away * 10 > focus.len()
}

fn save(m: &Measurement) {
    let mut all = history();
    all.push(m.clone());
    trim(&mut all);
    let f = file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(s) = serde_json::to_string_pretty(&all) {
        let _ = std::fs::write(f, s);
    }
}

/// Measure the running game for `SECONDS`. `presentmon`: path of the bundled exe.
/// `phase` is told how many seconds are left to get ready (after the admin
/// prompt), then 0 when recording starts.
pub fn measure(presentmon: Option<std::path::PathBuf>, phase: impl Fn(u64)) -> Result<Measurement, String> {
    let (pid, exe, _) = crate::checks::game_priority::running_game().ok_or_else(|| {
        t(
            "Nie widzę uruchomionej gry. Włącz grę (ze Steam, Epic, GOG, Xbox, EA, Ubisoft, Riot lub Battle.net), zagraj chwilę i wtedy kliknij pomiar.",
            "No running game found. Start a game (from Steam, Epic, GOG, Xbox, EA, Ubisoft, Riot or Battle.net), play for a moment, then click measure.",
        )
    })?;
    let boost = crate::fixes::list().map(|c| c.iter().any(|c| c.boost)).unwrap_or(false);
    let mut notes = vec![];

    let csv = std::env::temp_dir().join(format!("bolid-frames-{}.csv", crate::fixes::now()));
    let _ = std::fs::remove_file(&csv);
    let started = match &presentmon {
        Some(pm) if pm.is_file() => platform::start_presentmon(pm, &exe, &csv),
        _ => Err(t("Brak programu PresentMon w instalacji Bolida.", "PresentMon is missing from the Bolid install.")),
    };
    if let Err(e) = &started {
        notes.push(e.clone());
    }

    let x3d = crate::cpuinfo::dual_ccd_x3d(&crate::cpuinfo::get().name);
    // PresentMon waits the same time (`--delay`), so both start together.
    phase(GET_READY);
    std::thread::sleep(std::time::Duration::from_secs(GET_READY));
    phase(0);
    platform::beep(false);
    let run = platform::sample(SECONDS, pid, x3d);
    platform::beep(true);
    if let Ok(handle) = started {
        platform::wait(handle, 40);
    }
    let (frames, latency_kind) = std::fs::read_to_string(&csv).map(|s| parse_frames(&s)).unwrap_or_default();
    let _ = std::fs::remove_file(&csv);
    if !run.alive {
        let _ = std::fs::remove_file(&csv);
        return Err(t(
            "Gra zamknęła się w trakcie pomiaru, więc niczego nie zapisałem.",
            "The game closed during the measurement, so nothing was saved.",
        ));
    }
    let unfocused = lost_focus(&run.focus);
    if unfocused {
        notes.push(t(
            "Przez część pomiaru gra nie była na pierwszym planie, więc wynik jest niepewny i nie porównuję go z innymi. Zmierz jeszcze raz bez przełączania okien.",
            "The game was not in front for part of the measurement, so the result is unreliable and is not compared with others. Measure again without switching windows.",
        ));
    }
    let ft: Vec<f64> = frames.iter().map(|f| f.ft).collect();
    let fps = fps_stats(&ft);
    if fps.is_none() && notes.is_empty() {
        notes.push(t(
            "PresentMon nie zapisał klatek. Gra musi być na pierwszym planie i rysować obraz (nie w menu pauzy ani zminimalizowana).",
            "PresentMon recorded no frames. The game must be in the foreground and rendering (not paused or minimized).",
        ));
    }
    let throttle = summarize(&run.cpu, &run.gpu);
    notes.extend(throttle_notes(&throttle));
    let weak_charger = crate::battery::weak_charger(&run.power);
    if weak_charger == Some(true) {
        notes.push(charger_note());
    }
    let causes = diagnose(&frames, &run.samples, run.vram_total);
    let mut adv = advise(&frames, run.refresh_hz);
    if x3d {
        adv.notes.extend(ccd_note(&run.samples));
    }
    let (gpu, driver) = gpu_now().unzip();
    let os = crate::cpuinfo::get().os_build_full.clone();
    let m = Measurement {
        at: crate::fixes::now(),
        game: exe,
        seconds: SECONDS,
        boost,
        fps,
        throttle,
        notes,
        gpu,
        driver,
        os_build: (!os.is_empty()).then_some(os),
        overlays: overlays_in(&run.processes),
        causes,
        advice: adv.notes,
        latency_ms: adv.latency_ms,
        latency_kind: adv.latency_ms.and(latency_kind),
        bound: adv.bound,
        limits: memory_limits(&frames, &run.samples, run.vram_total),
        weak_charger,
        unfocused,
    };
    save(&m);
    Ok(m)
}

/// What the sampler collected.
#[derive(Default)]
pub struct Run {
    pub cpu: Vec<f64>,
    pub gpu: Vec<(u64, f64)>,
    pub samples: Vec<Sample>,
    pub processes: Vec<String>,
    pub vram_total: Option<f64>,
    pub refresh_hz: Option<u32>,
    /// Laptop power, once a second (empty on a desktop PC).
    pub power: Vec<crate::battery::Reading>,
    /// Was the game's window in front, twice a second.
    pub focus: Vec<bool>,
    /// Was the game still running at the end.
    pub alive: bool,
}

/// Graphics driver now, for the driver watch.
#[derive(Debug, Clone, Serialize)]
pub struct DriverWatch {
    pub gpu: Option<String>,
    pub driver: Option<String>,
    pub os_build: Option<String>,
    /// Latest measurement that recorded a driver: (game, driver, windows build, time).
    pub last_game: Option<String>,
    pub last_driver: Option<String>,
    pub last_os: Option<String>,
    pub last_at: Option<u64>,
    pub driver_changed: bool,
    pub os_changed: bool,
    /// "nvidia", "amd", "intel" or "" for the driver archive link.
    pub vendor: String,
    /// What to do about shaders after a driver change (empty = nothing).
    pub tip: String,
}

/// After a new driver games rebuild their shaders, which feels like stutter.
/// NVIDIA can do that in idle time (Auto Shader Compilation, driver 595.97+).
pub fn shader_tip(vendor: &str, driver: Option<&str>, driver_changed: bool) -> String {
    if !driver_changed {
        return String::new();
    }
    let mut s = t(
        "Po zmianie sterownika gry budują pamięć shaderów od nowa, więc przycięcia w pierwszych minutach są normalne. Zmierz dopiero po chwili gry.",
        "After a driver change games rebuild their shader cache, so hitches in the first minutes are normal. Measure after playing for a while.",
    );
    let version = driver.and_then(|d| d.parse::<f64>().ok()).unwrap_or(0.0);
    if vendor == "nvidia" && version >= 595.97 {
        s += &t(
            " W NVIDIA App (Grafika → Ustawienia globalne → Pamięć shaderów) możesz włączyć „Auto Shader Compilation”: karta zrobi to w wolnym czasie. Działa dla gier DX12, które były już uruchamiane.",
            " In the NVIDIA App (Graphics → Global Settings → Shader Cache) you can turn on \"Auto Shader Compilation\": the card then does it in idle time. Works for DX12 games you have already run.",
        );
    }
    s
}

pub fn vendor_of(gpu: &str) -> &'static str {
    let g = gpu.to_lowercase();
    if g.contains("nvidia") || g.contains("geforce") {
        "nvidia"
    } else if g.contains("amd") || g.contains("radeon") {
        "amd"
    } else if g.contains("intel") {
        "intel"
    } else {
        ""
    }
}

pub fn watch_from(now_gpu: Option<String>, now_driver: Option<String>, now_os: Option<String>, history: &[Measurement]) -> DriverWatch {
    let last = history.iter().rev().find(|m| m.driver.is_some());
    let driver_changed = matches!((&now_driver, last.and_then(|m| m.driver.as_ref())), (Some(a), Some(b)) if a != b);
    let os_changed = matches!((&now_os, last.and_then(|m| m.os_build.as_ref())), (Some(a), Some(b)) if a != b);
    let vendor = now_gpu.as_deref().map(vendor_of).unwrap_or("");
    DriverWatch {
        tip: shader_tip(vendor, now_driver.as_deref(), driver_changed),
        vendor: vendor.to_string(),
        gpu: now_gpu,
        driver: now_driver,
        os_build: now_os,
        last_game: last.map(|m| m.game.clone()),
        last_driver: last.and_then(|m| m.driver.clone()),
        last_os: last.and_then(|m| m.os_build.clone()),
        last_at: last.map(|m| m.at),
        driver_changed,
        os_changed,
    }
}

/// The main graphics card and its driver version as people know it.
pub fn gpu_now() -> Option<(String, String)> {
    let (g, v) = platform::gpu_driver()?;
    let d = nice_driver(&g, &v);
    Some((g, d))
}

pub fn driver_watch() -> DriverWatch {
    let (gpu, driver) = gpu_now().unzip();
    let os = crate::cpuinfo::get().os_build_full.clone();
    watch_from(gpu, driver, (!os.is_empty()).then_some(os), &history())
}

#[cfg(windows)]
mod platform {
    use super::{Run, Sample};
    use crate::i18n::t;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};

    pub struct Proc(HANDLE);
    // SAFETY: a process handle can be waited on from any thread.
    unsafe impl Send for Proc {}

    /// Start PresentMon for the game. Asks for admin rights (UAC) unless Bolid already has them.
    pub fn start_presentmon(pm: &Path, exe: &str, csv: &Path) -> Result<Proc, String> {
        let args = format!(
            "--process_name \"{exe}\" --output_file \"{}\" --delay {} --timed {} --terminate_after_timed --no_console_stats --stop_existing_session --session_name Bolid_PresentMon",
            csv.display(),
            super::GET_READY,
            super::SECONDS
        );
        match crate::shell::run_elevated(&pm.display().to_string(), &args) {
            Some(h) => Ok(Proc(h)),
            None => Err(t(
                "Bez zgody administratora nie da się zmierzyć FPS (Windows udostępnia dane o klatkach tylko adminowi). Zmierzyłem za to, czy sprzęt zwalnia.",
                "Without administrator permission FPS can't be measured (Windows only gives frame data to admins). Throttling was measured instead.",
            )),
        }
    }

    pub fn wait(p: Proc, extra_secs: u32) {
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        // SAFETY: valid process handle, closed right after.
        unsafe {
            WaitForSingleObject(p.0, extra_secs * 1000);
            CloseHandle(p.0);
        }
    }

    /// A short sound, because the player looks at the game: higher at the start,
    /// lower at the end.
    pub fn beep(end: bool) {
        // SAFETY: plain call. It returns when the sound ends, so keep it short.
        unsafe {
            windows_sys::Win32::System::Diagnostics::Debug::Beep(if end { 440 } else { 880 }, 150);
        }
    }

    /// Sample twice a second: CPU limit, drivers' DPC time, paging, the game's
    /// VRAM and disk traffic, the busiest other program; NVIDIA reasons once a second.
    pub fn sample(seconds: u64, game_pid: u32, halves: bool) -> Run {
        use sysinfo::{Gpus, Pid, ProcessRefreshKind, ProcessesToUpdate, System};
        let mut run = Run::default();
        let mut q = crate::pdh::Query::open();
        let idx = q.as_mut().map(|q| {
            (
                q.add(r"\Processor Information(_Total)\% Performance Limit"),
                q.add(r"\Processor(_Total)\% DPC Time"),
                q.add(r"\Memory\Pages Input/sec"),
                q.add(r"\GPU Process Memory(*)\Dedicated Usage"),
                q.add(r"\GPU Process Memory(*)\Shared Usage"),
            )
        });
        if let Some(q) = &q {
            q.collect();
        }
        let mut sys = System::new().ok();
        let kind = ProcessRefreshKind::nothing().with_cpu().with_disk_usage();
        if let Some(sys) = sys.as_mut() {
            sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
            sys.refresh_cpu_usage();
            run.processes = sys.processes().values().map(|p| p.name().to_string_lossy().to_lowercase()).collect();
        }
        run.vram_total = Gpus::new_with_refreshed_list()
            .ok()
            .and_then(|g| g.iter().filter_map(|g| g.total_memory()).max())
            .map(|b| b as f64);
        run.refresh_hz = refresh_rate();
        let prefix = format!("pid_{game_pid}_");
        let me = std::process::id();
        let tick = std::time::Duration::from_millis(500);
        let start = std::time::Instant::now();
        let end = start + std::time::Duration::from_secs(seconds);
        let mut nvidia = true;
        let mut n = 0u32;
        let mut last = std::time::Instant::now();
        while std::time::Instant::now() < end {
            let began = std::time::Instant::now();
            std::thread::sleep(tick.saturating_sub(began.elapsed()));
            let secs = last.elapsed().as_secs_f64().max(0.1);
            last = std::time::Instant::now();
            let mut s = Sample { t: start.elapsed().as_secs_f64() * 1000.0, ..Default::default() };
            if let (Some(q), Some((limit, dpc, pages, ded, shared))) = (&q, idx) {
                if q.collect() {
                    s.cpu_limit = q.first(limit);
                    s.dpc = q.first(dpc);
                    s.pages_in = q.first(pages);
                    s.vram_ded = q.sum_prefix(ded, &prefix);
                    s.vram_shared = q.sum_prefix(shared, &prefix);
                }
            }
            if let Some(sys) = sys.as_mut() {
                sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
                if let Some(p) = sys.process(Pid::from_u32(game_pid)) {
                    let d = p.disk_usage();
                    s.read_bps = d.read_bytes as f64 / secs;
                    s.write_bps = d.written_bytes as f64 / secs;
                }
                s.other = sys
                    .processes()
                    .values()
                    .filter(|p| p.pid().as_u32() != game_pid && p.pid().as_u32() != me && p.pid().as_u32() > 4)
                    .map(|p| (p.name().to_string_lossy().to_string(), p.cpu_usage() as f64))
                    .filter(|(n, _)| !n.eq_ignore_ascii_case("system idle process"))
                    .max_by(|a, b| a.1.total_cmp(&b.1));
                if halves {
                    sys.refresh_cpu_usage();
                    let loads: Vec<f64> = sys.cpus().iter().map(|c| c.usage() as f64).collect();
                    if loads.len() >= 4 {
                        let h = loads.len() / 2;
                        let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
                        s.halves = Some((avg(&loads[..h]), avg(&loads[h..])));
                    }
                }
            }
            if let Some(l) = s.cpu_limit {
                run.cpu.push(l);
            }
            n += 1;
            if n.is_multiple_of(2) {
                run.power.extend(crate::battery::read());
            }
            if nvidia && n.is_multiple_of(2) {
                match nvidia_reasons() {
                    Some(g) => run.gpu.push(g),
                    None => nvidia = false,
                }
            }
            let front = crate::auto::foreground_pid();
            // Some games show their window from a second copy of themselves.
            let name = |pid| sys.as_ref().and_then(|s| s.process(Pid::from_u32(pid))).map(|p| p.name());
            run.focus.extend(front.map(|p| p == game_pid || (name(p).is_some() && name(p) == name(game_pid))));
            run.samples.push(s);
        }
        // Without process data there is no reason to call the result off.
        run.alive = sys.as_ref().is_none_or(|s| s.process(Pid::from_u32(game_pid)).is_some());
        run
    }

    /// Refresh rate of the main display.
    fn refresh_rate() -> Option<u32> {
        use windows_sys::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
        // SAFETY: zeroed DEVMODEW with dmSize set, as the API requires.
        unsafe {
            let mut dm: DEVMODEW = std::mem::zeroed();
            dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            (EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) != 0 && dm.dmDisplayFrequency > 1)
                .then_some(dm.dmDisplayFrequency)
        }
    }

    /// The real graphics card (not a virtual one) with the most memory: (name, Windows driver version).
    pub fn gpu_driver() -> Option<(String, String)> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Vc {
            name: Option<String>,
            driver_version: Option<String>,
            #[serde(rename = "AdapterRAM")]
            adapter_ram: Option<u64>,
        }
        let con = crate::checks::wmi().ok()?;
        let list: Vec<Vc> = con.raw_query("SELECT Name, DriverVersion, AdapterRAM FROM Win32_VideoController").ok()?;
        list.into_iter()
            .filter(|v| v.name.as_deref().is_some_and(|n| !crate::games::is_virtual_gpu(n)))
            .max_by_key(|v| {
                let n = v.name.clone().unwrap_or_default().to_lowercase();
                // Integrated graphics report shared memory; prefer a discrete card.
                (n.contains("nvidia") || n.contains("radeon rx") || n.contains("arc"), v.adapter_ram.unwrap_or(0))
            })
            .and_then(|v| Some((v.name?, v.driver_version?)))
    }

    fn nvidia_reasons() -> Option<(u64, f64)> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let o = std::process::Command::new("nvidia-smi")
            .args(["--query-gpu=clocks_throttle_reasons.active,temperature.gpu", "--format=csv,noheader,nounits"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        if !o.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&o.stdout);
        let line = s.lines().next()?;
        let (r, temp) = line.split_once(',')?;
        Some((super::parse_reasons(r)?, temp.trim().parse().ok()?))
    }
}

#[cfg(not(windows))]
mod platform {
    use super::Run;
    use std::path::Path;
    pub struct Proc;
    pub fn start_presentmon(_: &Path, _: &str, _: &Path) -> Result<Proc, String> {
        Err(crate::i18n::t("To działa tylko w Windows.", "This only works on Windows."))
    }
    pub fn wait(_: Proc, _: u32) {}
    pub fn beep(_: bool) {}
    pub fn sample(_: u64, _: u32, _: bool) -> Run {
        Run::default()
    }
    pub fn gpu_driver() -> Option<(String, String)> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_from_frame_times() {
        // 99 frames at 10 ms and one 50 ms hitch.
        let mut f = vec![10.0; 99];
        f.push(50.0);
        let s = fps_stats(&f).unwrap();
        assert_eq!(s.frames, 100);
        assert!((s.avg_fps - 1000.0 * 100.0 / 1040.0).abs() < 0.01);
        assert!((s.low1_fps - 20.0).abs() < 0.01);
        assert_eq!(s.max_frame_ms, 50.0);
        assert_eq!(s.stutters, 1);
        assert!(fps_stats(&[16.0; 5]).is_none());
    }

    #[test]
    fn parses_presentmon_csv() {
        let csv = "Application,ProcessID,SwapChainAddress,PresentRuntime,FrameTime,CPUBusy\n\
                   game.exe,1,0xA,DXGI,16.6,3\n\
                   game.exe,1,0xA,DXGI,16.8,3\n\
                   game.exe,1,0xB,DXGI,100,3\n\
                   game.exe,1,0xA,DXGI,NA,3\n";
        assert_eq!(parse_presentmon(csv), vec![16.6, 16.8]);
        let v1 = "Application,SwapChainAddress,MsBetweenPresents\ng.exe,0x1,8.3\n";
        assert_eq!(parse_presentmon(v1), vec![8.3]);
        assert!(parse_presentmon("").is_empty());
    }

    #[test]
    fn focus_loss_is_noticed() {
        assert!(!lost_focus(&[]));
        let mut f = vec![true; 60];
        f[..6].fill(false);
        assert!(!lost_focus(&f), "3 s of 30 is fine");
        f[..7].fill(false);
        assert!(lost_focus(&f));
    }

    #[test]
    fn throttle_summary() {
        crate::i18n::set_language("en");
        assert_eq!(parse_reasons("0x0000000000000004"), Some(4));
        let th = summarize(&[100.0, 80.0, 70.0, 100.0], &[(0x40, 88.0), (0x4, 80.0)]);
        assert_eq!(th.cpu_limited_pct, 50.0);
        assert_eq!(th.cpu_min_limit, Some(70.0));
        assert_eq!(th.gpu_thermal_pct, Some(50.0));
        assert_eq!(th.gpu_power_pct, Some(50.0));
        assert_eq!(th.gpu_max_temp, Some(88.0));
        let notes = throttle_notes(&th);
        assert!(notes[0].contains("held back 50%"));
        assert!(notes[1].contains("heat 50%"));
        assert!(summarize(&[], &[]).gpu_thermal_pct.is_none());
    }

    fn frames(fts: &[f64]) -> Vec<Frame> {
        let mut t = 0.0;
        fts.iter()
            .map(|&ft| {
                t += ft;
                Frame { t, ft, ..Default::default() }
            })
            .collect()
    }

    #[test]
    fn parses_presentmon2_columns() {
        let csv = "Application,SwapChainAddress,PresentMode,AllowsTearing,FrameTime,GPUBusy,DisplayLatency\n\
                   g.exe,0x1,Hardware: Independent Flip,1,10,9.5,20\n\
                   g.exe,0x1,Hardware: Independent Flip,1,12,11,NA\n\
                   g.exe,0x1,Hardware: Independent Flip,1,10,9,22\n";
        let (f, lat) = parse_frames(csv);
        assert_eq!(f.len(), 3);
        assert_eq!(f[1].t, 22.0);
        assert_eq!(f[0].gpu_busy, Some(9.5));
        assert_eq!(f[0].tearing, Some(true));
        assert_eq!(f[1].latency, None);
        assert_eq!(lat.as_deref(), Some("DisplayLatency"));
    }

    #[test]
    fn detective_finds_vram_and_unknown() {
        crate::i18n::set_language("en");
        // 200 frames at 10 ms with hitches at ~1 s and ~1.5 s.
        let mut ft = vec![10.0; 200];
        ft[100] = 60.0;
        ft[150] = 60.0;
        let f = frames(&ft);
        assert_eq!(stutter_times(&f).len(), 2);
        const GB: f64 = 1024.0 * 1024.0 * 1024.0;
        let samples: Vec<Sample> = (0..10)
            .map(|i| Sample { t: i as f64 * 500.0, vram_ded: Some(7.8 * GB), vram_shared: Some(0.6 * GB), ..Default::default() })
            .collect();
        let d = diagnose(&f, &samples, Some(8.0 * GB));
        assert_eq!(d.len(), 1);
        assert!(d[0].starts_with("2 of 2 hitches") && d[0].contains("VRAM"));
        assert_eq!(memory_limits(&f, &samples, Some(8.0 * GB)), vec!["vram"]);
        let quiet: Vec<Sample> = (0..10).map(|i| Sample { t: i as f64 * 500.0, ..Default::default() }).collect();
        assert!(diagnose(&f, &quiet, None)[0].contains("no cause visible"));
        let busy: Vec<Sample> = (0..10)
            .map(|i| Sample { t: i as f64 * 500.0, other: Some(("chrome.exe".into(), 150.0)), ..Default::default() })
            .collect();
        assert!(diagnose(&f, &busy, None)[0].contains("chrome.exe"));
        assert!(diagnose(&frames(&[10.0; 50]), &quiet, None).is_empty());
    }

    #[test]
    fn advice_bound_and_vrr() {
        crate::i18n::set_language("en");
        let gpu_bound: Vec<Frame> = (0..100)
            .map(|i| Frame { t: i as f64 * 5.0, ft: if i % 2 == 0 { 4.0 } else { 6.0 }, gpu_busy: Some(4.9), tearing: Some(true), latency: Some(15.0), ..Default::default() })
            .collect();
        let a = advise(&gpu_bound, Some(144));
        assert_eq!(a.bound.as_deref(), Some("gpu"));
        assert_eq!(a.latency_ms, Some(15.0));
        assert!(a.notes.iter().any(|n| n.contains("cap FPS at 141")));
        let capped: Vec<Frame> = (0..100).map(|_| Frame { ft: 1000.0 / 60.0, gpu_busy: Some(5.0), ..Default::default() }).collect();
        assert_eq!(advise(&capped, Some(144)).bound.as_deref(), Some("cap"));
        let composed: Vec<Frame> = (0..100).map(|i| Frame { ft: 8.0 + (i % 3) as f64, mode: "Composed: Flip".into(), ..Default::default() }).collect();
        assert!(advise(&composed, None).notes.iter().any(|n| n.contains("Composed")));
    }

    #[test]
    fn driver_and_overlays() {
        assert_eq!(nice_driver("NVIDIA GeForce RTX 4070", "32.0.15.7247"), "572.47");
        assert_eq!(nice_driver("AMD Radeon RX 7800 XT", "32.0.12011.1036"), "32.0.12011.1036");
        assert_eq!(overlays_in(&["gameoverlayui.exe".into(), "Discord.exe".into()]), vec!["Steam", "Discord"]);
        let m = |d: &str| Measurement {
            at: 1,
            game: "g.exe".into(),
            seconds: 30,
            boost: false,
            fps: None,
            throttle: Throttle::default(),
            notes: vec![],
            gpu: None,
            driver: Some(d.into()),
            os_build: Some("26100.1".into()),
            overlays: vec![],
            causes: vec![],
            advice: vec![],
            latency_ms: None,
            latency_kind: None,
            bound: None,
            limits: vec![],
            weak_charger: None,
            unfocused: false,
        };
        let mut many: Vec<_> = (0..40).map(|_| m("1")).collect();
        many.insert(0, Measurement { game: "Other.exe".into(), ..m("1") });
        many.push(Measurement { at: 9, ..m("1") });
        trim(&mut many);
        assert_eq!((many.len(), many[0].game.as_str(), many[10].at), (11, "Other.exe", 9), "one game doesn't push out another");
        let w = watch_from(Some("NVIDIA GeForce".into()), Some("621.47".into()), Some("26100.1".into()), &[m("617.42")]);
        assert!(w.driver_changed && !w.os_changed);
        assert_eq!(w.vendor, "nvidia");
        assert!(w.tip.contains("Auto Shader Compilation"));
        assert!(!shader_tip("nvidia", Some("572.47"), true).contains("Auto Shader"));
        assert!(!shader_tip("amd", Some("32.0.12011.1036"), true).is_empty());
        assert!(shader_tip("nvidia", Some("621.47"), false).is_empty());
        assert_eq!(w.last_driver.as_deref(), Some("617.42"));
        // Old saved files without the new fields still load.
        let old = r#"[{"at":1,"game":"g","seconds":30,"boost":false,"fps":null,"throttle":{"samples":0,"cpu_limited_pct":0.0,"cpu_min_limit":null,"gpu_thermal_pct":null,"gpu_power_pct":null,"gpu_max_temp":null},"notes":[]}]"#;
        assert_eq!(serde_json::from_str::<Vec<Measurement>>(old).unwrap().len(), 1);
    }
}
