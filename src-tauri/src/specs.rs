//! Basic specs for the "copy report for a forum" button. No serial numbers,
//! no user or computer names: only what helpers on a forum ask for.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
pub struct Specs {
    pub os: String,
    pub cpu: String,
    pub cores: usize,
    pub ram_gb: f64,
    pub gpus: Vec<String>,
    pub board: String,
}

pub fn read() -> Specs {
    let mut s = Specs::default();
    if let Ok(mut sys) = sysinfo::System::new() {
        sys.refresh_cpu_all();
        sys.refresh_memory();
        s.cpu = sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
        s.cores = sys.cpus().len();
        s.ram_gb = (sys.total_memory() as f64 / 1024f64.powi(3) * 10.0).round() / 10.0;
    }
    s.os = sysinfo::System::long_os_version().unwrap_or_default();
    platform::extra(&mut s);
    s
}

#[cfg(windows)]
mod platform {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Board {
        manufacturer: Option<String>,
        product: Option<String>,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Gpu {
        name: Option<String>,
        driver_version: Option<String>,
    }
    pub fn extra(s: &mut super::Specs) {
        let Ok(con) = crate::checks::wmi() else { return };
        if let Some(b) = con.raw_query::<Board>("SELECT Manufacturer, Product FROM Win32_BaseBoard").ok().and_then(|v| v.into_iter().next()) {
            s.board = [b.manufacturer, b.product].into_iter().flatten().collect::<Vec<_>>().join(" ");
        }
        s.gpus = con
            .raw_query::<Gpu>("SELECT Name, DriverVersion FROM Win32_VideoController")
            .unwrap_or_default()
            .into_iter()
            .filter_map(|g| g.name.map(|n| match g.driver_version {
                Some(d) => format!("{n} (driver {d})"),
                None => n,
            }))
            .collect();
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn extra(_: &mut super::Specs) {}
}
