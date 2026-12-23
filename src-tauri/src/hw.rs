//! Live hardware readings for the small on-screen widget: CPU, GPU and RAM
//! usage plus temperatures where Windows lets us read them without a driver.
//!
//! Honest limits: GPU temperature comes from `nvidia-smi` (installed with the
//! NVIDIA driver). AMD/Intel GPU and most CPU temperatures need a kernel driver,
//! which Bolid never installs, so those show "—".

use serde::Serialize;
use std::sync::{mpsc, Mutex, OnceLock};
use sysinfo::{Components, Gpus, System};

#[derive(Debug, Clone, Serialize, Default)]
pub struct HwStats {
    pub cpu_pct: f32,
    pub cpu_temp: Option<f32>,
    pub ram_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub gpu_name: Option<String>,
    pub gpu_pct: Option<f32>,
    pub gpu_temp: Option<f32>,
    pub vram_used_gb: Option<f32>,
    /// Size of the card's own memory. None for integrated graphics, which use RAM.
    pub vram_total_gb: Option<f32>,
}

struct State {
    sys: Option<System>,
    gpus: Option<Gpus>,
    components: Option<Components>,
    /// None = not tried yet, Some(false) = nvidia-smi is not available.
    nvidia_smi: Option<bool>,
    /// Windows' own "GPU Adapter Memory" counters (what Task Manager shows).
    gpu_mem: Option<gpu_mem::Query>,
}

/// The readers hold OS handles (PDH, WMI) that must stay on one thread, so a
/// single worker thread owns them and answers requests.
static WORKER: OnceLock<Mutex<mpsc::Sender<mpsc::Sender<HwStats>>>> = OnceLock::new();

pub fn stats() -> HwStats {
    ask().and_then(|rx| rx.recv().ok()).unwrap_or_default()
}

/// Like `stats`, but gives up when a reader hangs (e.g. nvidia-smi).
pub fn stats_within(limit: std::time::Duration) -> Option<HwStats> {
    ask()?.recv_timeout(limit).ok()
}

/// Ask the worker thread; the answer comes on the channel.
fn ask() -> Option<mpsc::Receiver<HwStats>> {
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<mpsc::Sender<HwStats>>();
        std::thread::spawn(move || {
            let mut st: Option<State> = None;
            for reply in rx {
                let st = st.get_or_insert_with(|| State {
                    sys: System::new().ok(),
                    gpus: Gpus::new_with_refreshed_list().ok(),
                    components: Components::new_with_refreshed_list().ok(),
                    nvidia_smi: None,
                    gpu_mem: gpu_mem::Query::open(),
                });
                let _ = reply.send(read(st));
            }
        });
        Mutex::new(tx)
    });
    let (tx, rx) = mpsc::channel();
    let sent = worker
        .lock()
        .map(|w| w.send(tx).is_ok())
        .unwrap_or(false);
    sent.then_some(rx)
}

fn read(st: &mut State) -> HwStats {
    const GB: f32 = 1024.0 * 1024.0 * 1024.0;
    let mut out = HwStats::default();
    if let Some(sys) = st.sys.as_mut() {
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let total = sys.total_memory() as f32;
        let used = sys.used_memory() as f32;
        out.cpu_pct = sys.global_cpu_usage();
        out.ram_pct = if total > 0.0 { used * 100.0 / total } else { 0.0 };
        out.ram_used_gb = used / GB;
        out.ram_total_gb = total / GB;
    }

    let mut card = 0;
    if let Some(gpus) = st.gpus.as_mut() {
        gpus.refresh(false);
        // The GPU with the most VRAM is the one games use.
        if let Some(g) = gpus.iter().max_by_key(|g| g.total_memory().unwrap_or(0)) {
            out.gpu_name = g.model().map(str::to_string);
            out.gpu_pct = g.usage();
            card = g.total_memory().unwrap_or(0);
        }
    }
    // sysinfo only counts Bolid's own GPU memory, so the system-wide
    // counters are used instead. Integrated graphics have (almost) no
    // dedicated memory and use shared RAM, so that is shown for them.
    out.vram_used_gb = st.gpu_mem.as_ref().and_then(|q| q.read()).map(|(dedicated, shared)| {
        let own = dedicated >= 256.0 * 1024.0 * 1024.0;
        if own && card >= 2 << 30 {
            out.vram_total_gb = Some(card as f32 / GB);
        }
        (if own { dedicated } else { shared }) as f32 / GB
    });

    if let Some(c) = st.components.as_mut() {
        c.refresh(false);
        out.cpu_temp = c
            .iter()
            .filter_map(|c| c.temperature())
            .filter(|t| *t > 0.0 && *t < 120.0)
            .reduce(f32::max);
    }

    if st.nvidia_smi != Some(false) {
        match nvidia_smi() {
            Some((temp, util)) => {
                st.nvidia_smi = Some(true);
                out.gpu_temp = Some(temp);
                out.gpu_pct = out.gpu_pct.or(Some(util));
            }
            None => {
                if st.nvidia_smi.is_none() {
                    st.nvidia_smi = Some(false);
                }
            }
        }
    }
    out
}

#[cfg(windows)]
mod gpu_mem {
    use windows_sys::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
        PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
    };

    pub struct Query {
        query: PDH_HQUERY,
        dedicated: PDH_HCOUNTER,
        shared: PDH_HCOUNTER,
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    impl Query {
        pub fn open() -> Option<Self> {
            let dedicated_path = wide(r"\GPU Adapter Memory(*)\Dedicated Usage");
            let shared_path = wide(r"\GPU Adapter Memory(*)\Shared Usage");
            // SAFETY: plain PDH calls with valid out-pointers; the query is
            // closed again on any failure and in Drop.
            unsafe {
                let mut query: PDH_HQUERY = std::ptr::null_mut();
                if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                    return None;
                }
                let mut dedicated: PDH_HCOUNTER = std::ptr::null_mut();
                let mut shared: PDH_HCOUNTER = std::ptr::null_mut();
                if PdhAddEnglishCounterW(query, dedicated_path.as_ptr(), 0, &mut dedicated) != 0
                    || PdhAddEnglishCounterW(query, shared_path.as_ptr(), 0, &mut shared) != 0
                {
                    PdhCloseQuery(query);
                    return None;
                }
                Some(Query { query, dedicated, shared })
            }
        }

        /// Bytes in use on the busiest adapter: (dedicated, shared).
        pub fn read(&self) -> Option<(f64, f64)> {
            // SAFETY: the handles stay valid until Drop.
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return None;
                }
                Some((largest(self.dedicated)?, largest(self.shared)?))
            }
        }
    }

    impl Drop for Query {
        fn drop(&mut self) {
            // SAFETY: the query was opened in `open` and is closed only here.
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }

    /// Largest value over all instances (one per GPU) of a counter.
    unsafe fn largest(counter: PDH_HCOUNTER) -> Option<f64> {
        let mut size = 0u32;
        let mut count = 0u32;
        let first = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut());
        if first != PDH_MORE_DATA || size == 0 {
            return None;
        }
        let item = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        // The buffer also holds the instance names after the items.
        let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> =
            (0..(size as usize).div_ceil(item)).map(|_| Default::default()).collect();
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, buf.as_mut_ptr()) != 0 {
            return None;
        }
        buf.iter()
            .take(count as usize)
            // 0 = valid data, 1 = valid new data.
            .filter(|i| i.FmtValue.CStatus <= 1)
            .map(|i| i.FmtValue.Anonymous.doubleValue)
            .reduce(f64::max)
    }
}

#[cfg(not(windows))]
mod gpu_mem {
    pub struct Query;
    impl Query {
        pub fn open() -> Option<Self> {
            None
        }
        pub fn read(&self) -> Option<(f64, f64)> {
            None
        }
    }
}

/// Parses "65, 37" (temperature, utilization) from nvidia-smi.
pub fn parse_nvidia_smi(out: &str) -> Option<(f32, f32)> {
    let line = out.lines().next()?;
    let mut parts = line.split(',').map(|p| p.trim().parse::<f32>().ok());
    Some((parts.next()??, parts.next()??))
}

#[cfg(windows)]
fn nvidia_smi() -> Option<(f32, f32)> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let o = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=temperature.gpu,utilization.gpu",
            "--format=csv,noheader,nounits",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| parse_nvidia_smi(&String::from_utf8_lossy(&o.stdout)))
        .flatten()
}

#[cfg(not(windows))]
fn nvidia_smi() -> Option<(f32, f32)> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_nvidia_smi() {
        assert_eq!(super::parse_nvidia_smi("65, 37\n"), Some((65.0, 37.0)));
        assert_eq!(super::parse_nvidia_smi("[N/A], 3"), None);
        assert_eq!(super::parse_nvidia_smi(""), None);
    }
}
