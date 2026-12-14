//! Live hardware readings for the small on-screen widget: CPU, GPU and RAM
//! usage plus temperatures where Windows lets us read them without a driver.
//!
//! Honest limits: GPU temperature comes from `nvidia-smi` (installed with the
//! NVIDIA driver). AMD/Intel GPU and most CPU temperatures need a kernel driver,
//! which RigCheck never installs, so those show "—".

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
}

struct State {
    sys: Option<System>,
    gpus: Option<Gpus>,
    components: Option<Components>,
    /// None = not tried yet, Some(false) = nvidia-smi is not available.
    nvidia_smi: Option<bool>,
}

/// The readers hold OS handles (PDH, WMI) that must stay on one thread, so a
/// single worker thread owns them and answers requests.
static WORKER: OnceLock<Mutex<mpsc::Sender<mpsc::Sender<HwStats>>>> = OnceLock::new();

pub fn stats() -> HwStats {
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
    if !sent {
        return HwStats::default();
    }
    rx.recv().unwrap_or_default()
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

    if let Some(gpus) = st.gpus.as_mut() {
        gpus.refresh(false);
        // The GPU with the most VRAM is the one games use.
        if let Some(g) = gpus.iter().max_by_key(|g| g.total_memory().unwrap_or(0)) {
            out.gpu_name = g.model().map(str::to_string);
            out.gpu_pct = g.usage();
            out.vram_used_gb = g.used_memory().map(|b| b as f32 / GB);
        }
    }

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
