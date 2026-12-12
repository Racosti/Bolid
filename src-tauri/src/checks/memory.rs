//! RAM: is the memory running at the speed it was sold for (XMP / EXPO)?

use super::{CheckResult, Status};

const ID: &str = "memory_speed";
const TITLE: &str = "Taktowanie pamięci RAM";
const CAT: &str = "Sprzęt";

/// Default (JEDEC) speeds that boards use when XMP/EXPO is off.
fn is_jedec_default(mts: u32, ddr_gen: u32) -> bool {
    match ddr_gen {
        4 => mts <= 2666,
        5 => mts <= 4800,
        _ => false,
    }
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Module {
        speed: Option<u32>,
        configured_clock_speed: Option<u32>,
        capacity: Option<u64>,
        part_number: Option<String>,
        manufacturer: Option<String>,
        #[serde(rename = "SMBIOSMemoryType")]
        smbios_memory_type: Option<u32>,
    }

    let con = match super::wmi() {
        Ok(c) => c,
        Err(e) => return CheckResult::unknown(ID, TITLE, CAT, e),
    };
    let modules: Vec<Module> = match con.raw_query(
        "SELECT Speed, ConfiguredClockSpeed, Capacity, PartNumber, Manufacturer, SMBIOSMemoryType FROM Win32_PhysicalMemory",
    ) {
        Ok(m) => m,
        Err(e) => return CheckResult::unknown(ID, TITLE, CAT, format!("Błąd odczytu: {e}")),
    };
    if modules.is_empty() {
        return CheckResult::unknown(ID, TITLE, CAT, "Windows nie zwrócił informacji o modułach RAM.");
    }

    let ddr_gen = match modules[0].smbios_memory_type {
        Some(26) => 4,
        Some(34) => 5,
        _ => 0,
    };
    let configured = modules.iter().filter_map(|m| m.configured_clock_speed).min().unwrap_or(0);
    let total_gb: u64 = modules.iter().filter_map(|m| m.capacity).sum::<u64>() / (1024 * 1024 * 1024);

    let items = modules
        .iter()
        .map(|m| {
            format!(
                "{} {} – {} GB, teraz {} MT/s (Windows podaje {} MT/s jako znamionowe)",
                m.manufacturer.as_deref().unwrap_or("?").trim(),
                m.part_number.as_deref().unwrap_or("?").trim(),
                m.capacity.unwrap_or(0) / (1024 * 1024 * 1024),
                m.configured_clock_speed.unwrap_or(0),
                m.speed.unwrap_or(0),
            )
        })
        .collect();

    let gen_txt = if ddr_gen > 0 { format!("DDR{ddr_gen}") } else { "RAM".into() };
    let found = format!("{total_gb} GB {gen_txt}, działa na {configured} MT/s, liczba modułów: {}", modules.len());

    let (status, recommendation) = if configured == 0 {
        (Status::Unknown, String::new())
    } else if is_jedec_default(configured, ddr_gen) {
        (
            Status::Warn,
            "Pamięć prawdopodobnie działa na domyślnym taktowaniu. Sprawdź, czy w BIOS/UEFI jest włączony profil XMP (Intel) albo EXPO (AMD). Numer modelu modułu powie Ci, jaka jest jego prawdziwa prędkość.".into(),
        )
    } else {
        (Status::Ok, "Pamięć działa powyżej domyślnej prędkości, więc profil XMP/EXPO jest najpewniej włączony.".into())
    };

    let mut items: Vec<String> = items;
    if modules.len() == 1 {
        items.push("Tylko jeden moduł: pamięć działa w trybie jednokanałowym, co w grach potrafi wyraźnie obniżyć wydajność.".into());
    }

    CheckResult {
        id: ID,
        title: TITLE.into(),
        category: CAT,
        status,
        found,
        recommendation,
        details: "Nowa pamięć RAM domyślnie startuje wolniej, niż pozwala jej specyfikacja. Szybszy profil włącza się w BIOS, a RigCheck nigdy nie zmienia BIOS-u sam.".into(),
        items,
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    let _ = is_jedec_default(0, 0);
    CheckResult::unknown(ID, TITLE, CAT, "Ta funkcja działa tylko w Windows.")
}

#[cfg(test)]
mod tests {
    use super::is_jedec_default;

    #[test]
    fn detects_jedec_defaults() {
        assert!(is_jedec_default(2133, 4));
        assert!(!is_jedec_default(3600, 4));
        assert!(is_jedec_default(4800, 5));
        assert!(!is_jedec_default(6000, 5));
    }
}
