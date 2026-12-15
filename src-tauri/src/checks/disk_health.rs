//! Drive health as the drive itself reports it (SMART), read through Windows
//! Storage (no admin, no driver). A failing drive causes multi-second freezes in games.

use super::{t, Category, CheckResult, Status};

const ID: &str = "disk_health";
const CAT: Category = Category::Hardware;

fn title() -> String {
    t("Stan zdrowia dysków", "Drive health")
}

/// MSFT_PhysicalDisk.HealthStatus: 0 healthy, 1 warning, 2 unhealthy, 5 unknown.
pub fn health_name(code: u16) -> String {
    match code {
        0 => t("dobry", "healthy"),
        1 => t("ostrzeżenie", "warning"),
        2 => t("zły – dysk może wkrótce paść", "unhealthy – the drive may fail soon"),
        _ => t("nieznany", "unknown"),
    }
}

/// MSFT_PhysicalDisk.MediaType: 3 HDD, 4 SSD, 5 SCM.
pub fn media_name(code: u16) -> &'static str {
    match code {
        3 => "HDD",
        4 => "SSD",
        5 => "SCM",
        _ => "",
    }
}

/// MSFT_PhysicalDisk.BusType (only the common ones).
pub fn bus_name(code: u16) -> &'static str {
    match code {
        7 => "USB",
        11 => "SATA",
        17 => "NVMe",
        8 => "RAID",
        _ => "",
    }
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Disk {
        friendly_name: Option<String>,
        media_type: Option<u16>,
        health_status: Option<u16>,
        bus_type: Option<u16>,
        size: Option<u64>,
    }
    let con = match wmi::WMIConnection::with_namespace_path(r"ROOT\Microsoft\Windows\Storage") {
        Ok(c) => c,
        Err(e) => return CheckResult::unknown(ID, title(), CAT, t(format!("Nie udało się odczytać dysków: {e}"), format!("Could not read the drives: {e}"))),
    };
    let disks: Vec<Disk> = match con.raw_query("SELECT FriendlyName, MediaType, HealthStatus, BusType, Size FROM MSFT_PhysicalDisk") {
        Ok(d) => d,
        Err(e) => return CheckResult::unknown(ID, title(), CAT, t(format!("Błąd odczytu: {e}"), format!("Read error: {e}"))),
    };
    let mut status = Status::Ok;
    let mut bad = vec![];
    let items = disks
        .iter()
        .map(|d| {
            let name = d.friendly_name.as_deref().unwrap_or("?");
            let h = d.health_status.unwrap_or(5);
            if h == 1 || h == 2 {
                status = Status::Warn;
                bad.push(name.to_string());
            }
            let kind = [media_name(d.media_type.unwrap_or(0)), bus_name(d.bus_type.unwrap_or(0))]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            let gb = d.size.unwrap_or(0) / 1_000_000_000;
            t(
                format!("{name} ({kind}, {gb} GB) – stan: {}", health_name(h)),
                format!("{name} ({kind}, {gb} GB) – health: {}", health_name(h)),
            )
        })
        .collect::<Vec<_>>();
    let (found, recommendation) = if bad.is_empty() {
        (
            t(format!("Wszystkie dyski ({}) zgłaszają dobry stan", disks.len()), format!("All drives ({}) report good health", disks.len())),
            super::nothing_to_change(),
        )
    } else {
        (
            t(format!("Dysk zgłasza problem: {}", bad.join(", ")), format!("A drive reports a problem: {}", bad.join(", "))),
            t(
                "Zrób od razu kopię ważnych plików. Szczegóły pokaże darmowy CrystalDiskInfo. Dysk z ostrzeżeniem warto wymienić, zanim padnie.",
                "Back up important files right away. The free CrystalDiskInfo shows the details. A drive with a warning is worth replacing before it fails.",
            ),
        )
    };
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
            "Umierający dysk powoduje zawieszki na kilka sekund, błędy przy wczytywaniu i uszkodzone pliki gier. Windows odczytuje stan z samego dysku (SMART); to wczesne ostrzeżenie, ale nie gwarancja.",
            "A dying drive causes freezes of several seconds, load errors and corrupted game files. Windows reads the state from the drive itself (SMART); it's an early warning, not a guarantee.",
        ),
        items,
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        crate::i18n::set_language("en");
        assert_eq!(super::health_name(0), "healthy");
        assert_eq!(super::media_name(4), "SSD");
        assert_eq!(super::bus_name(17), "NVMe");
    }
}
