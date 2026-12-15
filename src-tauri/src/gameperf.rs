//! Honest smoothness measurement of the running game, plus throttling.
//!
//! FPS and frame times come from Intel PresentMon (open source, MIT), bundled
//! with RigCheck. It reads Windows' own frame events (ETW), so it needs
//! administrator rights: Windows shows its usual prompt. If the user says no,
//! RigCheck still measures throttling, which needs no admin:
//! - CPU: Windows' "% Performance Limit" counter (below 100 = held back by
//!   heat or power limits),
//! - NVIDIA GPU: the reasons nvidia-smi reports for lower clocks.
//!
//! Results are saved to %APPDATA%\RigCheck\measurements.json so the user can
//! compare with and without game optimization.

use crate::i18n::t;
use serde::{Deserialize, Serialize};

pub const SECONDS: u64 = 30;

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

/// Frame times from a PresentMon CSV. Takes the swap chain with the most frames.
pub fn parse_presentmon(csv: &str) -> Vec<f64> {
    let mut lines = csv.lines();
    let Some(header) = lines.next() else { return vec![] };
    let cols: Vec<&str> = header.split(',').map(str::trim).collect();
    let find = |names: &[&str]| cols.iter().position(|c| names.iter().any(|n| c.eq_ignore_ascii_case(n)));
    let Some(ft) = find(&["FrameTime", "MsBetweenPresents"]) else { return vec![] };
    let chain = find(&["SwapChainAddress"]);
    let mut by_chain: std::collections::HashMap<String, Vec<f64>> = Default::default();
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        let Some(v) = f.get(ft).and_then(|v| v.trim().parse::<f64>().ok()) else { continue };
        let key = chain.and_then(|c| f.get(c)).unwrap_or(&"").to_string();
        by_chain.entry(key).or_default().push(v);
    }
    by_chain.into_values().max_by_key(Vec::len).unwrap_or_default()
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

/* ---------- Saved results ---------- */

fn file() -> std::path::PathBuf {
    std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("RigCheck")
        .join("measurements.json")
}

pub fn history() -> Vec<Measurement> {
    std::fs::read_to_string(file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(m: &Measurement) {
    let mut all = history();
    all.push(m.clone());
    let skip = all.len().saturating_sub(30);
    let all: Vec<_> = all.into_iter().skip(skip).collect();
    let f = file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(s) = serde_json::to_string_pretty(&all) {
        let _ = std::fs::write(f, s);
    }
}

/// Measure the running game for `SECONDS`. `presentmon`: path of the bundled exe.
pub fn measure(presentmon: Option<std::path::PathBuf>) -> Result<Measurement, String> {
    let (_, exe, _) = crate::checks::game_priority::running_game().ok_or_else(|| {
        t(
            "Nie widzę uruchomionej gry. Włącz grę (ze Steam, Epic, GOG, Xbox, EA, Ubisoft, Riot lub Battle.net), zagraj chwilę i wtedy kliknij pomiar.",
            "No running game found. Start a game (from Steam, Epic, GOG, Xbox, EA, Ubisoft, Riot or Battle.net), play for a moment, then click measure.",
        )
    })?;
    let boost = crate::fixes::list().map(|c| c.iter().any(|c| c.boost)).unwrap_or(false);
    let mut notes = vec![];

    let csv = std::env::temp_dir().join(format!("rigcheck-frames-{}.csv", crate::fixes::now()));
    let _ = std::fs::remove_file(&csv);
    let started = match &presentmon {
        Some(pm) if pm.is_file() => platform::start_presentmon(pm, &exe, &csv),
        _ => Err(t("Brak programu PresentMon w instalacji RigCheck.", "PresentMon is missing from the RigCheck install.")),
    };
    if let Err(e) = &started {
        notes.push(e.clone());
    }

    let (cpu, gpu) = platform::sample(SECONDS);
    if let Ok(handle) = started {
        platform::wait(handle, 40);
    }
    let fps = std::fs::read_to_string(&csv).ok().and_then(|s| fps_stats(&parse_presentmon(&s)));
    let _ = std::fs::remove_file(&csv);
    if fps.is_none() && notes.is_empty() {
        notes.push(t(
            "PresentMon nie zapisał klatek. Gra musi być na pierwszym planie i rysować obraz (nie w menu pauzy ani zminimalizowana).",
            "PresentMon recorded no frames. The game must be in the foreground and rendering (not paused or minimized).",
        ));
    }
    let throttle = summarize(&cpu, &gpu);
    notes.extend(throttle_notes(&throttle));
    let m = Measurement {
        at: crate::fixes::now(),
        game: exe,
        seconds: SECONDS,
        boost,
        fps,
        throttle,
        notes,
    };
    save(&m);
    Ok(m)
}

#[cfg(windows)]
mod platform {
    use crate::i18n::t;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};

    pub struct Proc(HANDLE);
    // SAFETY: a process handle can be waited on from any thread.
    unsafe impl Send for Proc {}

    /// Start PresentMon for the game. Asks for admin rights (UAC) unless RigCheck already has them.
    pub fn start_presentmon(pm: &Path, exe: &str, csv: &Path) -> Result<Proc, String> {
        use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let args = format!(
            "--process_name \"{exe}\" --output_file \"{}\" --timed {} --terminate_after_timed --no_console_stats --stop_existing_session --session_name RigCheck_PresentMon",
            csv.display(),
            super::SECONDS
        );
        // SAFETY: simple query of the current token.
        let admin = unsafe { IsUserAnAdmin() } != 0;
        let (verb, file, params) = (wide(if admin { "open" } else { "runas" }), wide(&pm.display().to_string()), wide(&args));
        // SAFETY: zeroed struct with cbSize set; strings live until the call returns.
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params.as_ptr();
        info.nShow = SW_HIDE;
        // SAFETY: info is fully initialised above.
        if unsafe { ShellExecuteExW(&mut info) } == 0 || info.hProcess.is_null() {
            return Err(t(
                "Bez zgody administratora nie da się zmierzyć FPS (Windows udostępnia dane o klatkach tylko adminowi). Zmierzyłem za to, czy sprzęt zwalnia.",
                "Without administrator permission FPS can't be measured (Windows only gives frame data to admins). Throttling was measured instead.",
            ));
        }
        Ok(Proc(info.hProcess))
    }

    pub fn wait(p: Proc, extra_secs: u32) {
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        // SAFETY: valid process handle, closed right after.
        unsafe {
            WaitForSingleObject(p.0, extra_secs * 1000);
            CloseHandle(p.0);
        }
    }

    /// Sample CPU limit and NVIDIA reasons once a second.
    pub fn sample(seconds: u64) -> (Vec<f64>, Vec<(u64, f64)>) {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct P {
            percent_performance_limit: Option<u32>,
        }
        let con = crate::checks::wmi().ok();
        let mut cpu = vec![];
        let mut gpu = vec![];
        let mut nvidia = true;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
        while std::time::Instant::now() < end {
            let tick = std::time::Instant::now();
            if let Some(c) = &con {
                if let Ok(v) = c.raw_query::<P>("SELECT PercentPerformanceLimit FROM Win32_PerfFormattedData_Counters_ProcessorInformation WHERE Name='_Total'") {
                    if let Some(l) = v.first().and_then(|p| p.percent_performance_limit) {
                        cpu.push(l as f64);
                    }
                }
            }
            if nvidia {
                match nvidia_reasons() {
                    Some(g) => gpu.push(g),
                    None => nvidia = false,
                }
            }
            let spent = tick.elapsed();
            if spent < std::time::Duration::from_secs(1) {
                std::thread::sleep(std::time::Duration::from_secs(1) - spent);
            }
        }
        (cpu, gpu)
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
    use std::path::Path;
    pub struct Proc;
    pub fn start_presentmon(_: &Path, _: &str, _: &Path) -> Result<Proc, String> {
        Err(crate::i18n::t("To działa tylko w Windows.", "This only works on Windows."))
    }
    pub fn wait(_: Proc, _: u32) {}
    pub fn sample(_: u64) -> (Vec<f64>, Vec<(u64, f64)>) {
        (vec![], vec![])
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
}
