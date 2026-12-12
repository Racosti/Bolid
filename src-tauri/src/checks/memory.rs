//! RAM: amount, dual channel, and is it running at the speed it was sold for (XMP / EXPO)?

use super::{t, Category, CheckResult, Status};

const ID: &str = "memory_speed";
const CAT: Category = Category::Hardware;

fn title() -> String {
    t("Pamięć RAM", "Memory (RAM)")
}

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
        Err(e) => return CheckResult::unknown(ID, title(), CAT, e),
    };
    let modules: Vec<Module> = match con.raw_query(
        "SELECT Speed, ConfiguredClockSpeed, Capacity, PartNumber, Manufacturer, SMBIOSMemoryType FROM Win32_PhysicalMemory",
    ) {
        Ok(m) => m,
        Err(e) => return CheckResult::unknown(ID, title(), CAT, t(format!("Błąd odczytu: {e}"), format!("Read error: {e}"))),
    };
    if modules.is_empty() {
        return CheckResult::unknown(
            ID,
            title(),
            CAT,
            t(
                "Windows nie zwrócił informacji o modułach RAM.",
                "Windows returned no memory module info.",
            ),
        );
    }

    const GB: u64 = 1024 * 1024 * 1024;
    let ddr_gen = match modules[0].smbios_memory_type {
        Some(26) => 4,
        Some(34) => 5,
        _ => 0,
    };
    let configured = modules
        .iter()
        .filter_map(|m| m.configured_clock_speed)
        .min()
        .unwrap_or(0);
    let total_gb: u64 = modules.iter().filter_map(|m| m.capacity).sum::<u64>() / GB;

    let mut items: Vec<String> = modules
        .iter()
        .map(|m| {
            let name = format!(
                "{} {}",
                m.manufacturer.as_deref().unwrap_or("?").trim(),
                m.part_number.as_deref().unwrap_or("?").trim()
            );
            let gb = m.capacity.unwrap_or(0) / GB;
            let cur = m.configured_clock_speed.unwrap_or(0);
            let rated = m.speed.unwrap_or(0);
            t(
                format!("{name} – {gb} GB, teraz {cur} MT/s (Windows podaje {rated} MT/s jako znamionowe)"),
                format!("{name} – {gb} GB, now {cur} MT/s (Windows reports {rated} MT/s as rated)"),
            )
        })
        .collect();

    let gen_txt = if ddr_gen > 0 {
        format!("DDR{ddr_gen}")
    } else {
        "RAM".into()
    };
    let n = modules.len();
    let found = t(
        format!("{total_gb} GB {gen_txt}, działa na {configured} MT/s, liczba modułów: {n}"),
        format!("{total_gb} GB {gen_txt}, running at {configured} MT/s, modules: {n}"),
    );

    let mut status = Status::Ok;
    let mut rec: Vec<String> = vec![];
    if configured > 0 && is_jedec_default(configured, ddr_gen) {
        status = Status::Warn;
        rec.push(t(
            "Pamięć prawdopodobnie działa na domyślnym taktowaniu. Sprawdź, czy w BIOS/UEFI jest włączony profil XMP (Intel) albo EXPO (AMD). Numer modelu modułu powie Ci, jaka jest jego prawdziwa prędkość.",
            "Memory is probably running at default speed. Check that the XMP (Intel) or EXPO (AMD) profile is enabled in BIOS/UEFI. The module's part number tells you its real rated speed.",
        ));
    }
    if n == 1 {
        status = Status::Warn;
        rec.push(t(
            "Tylko jeden moduł: pamięć działa w trybie jednokanałowym. Drugi taki sam moduł potrafi wyraźnie podnieść wydajność, zwłaszcza na zintegrowanej grafice.",
            "Only one module: memory runs in single channel. Adding a matching second module can noticeably raise performance, especially with integrated graphics.",
        ));
    }
    if total_gb < 16 {
        if status == Status::Ok {
            status = Status::Info;
        }
        rec.push(t(
            "Mniej niż 16 GB RAM: wiele nowych gier zaleca 16 GB. Zamykaj programy w tle przed grą.",
            "Less than 16 GB of RAM: many new games recommend 16 GB. Close background apps before playing.",
        ));
    }
    if configured == 0 {
        status = Status::Unknown;
    }
    if rec.is_empty() {
        rec.push(t(
            "Pamięć działa powyżej domyślnej prędkości, więc profil XMP/EXPO jest najpewniej włączony.",
            "Memory runs above default speed, so XMP/EXPO is most likely enabled.",
        ));
    }
    items.dedup();

    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status,
        found,
        recommendation: rec.join(" "),
        details: t(
            "Nowa pamięć RAM domyślnie startuje wolniej, niż pozwala jej specyfikacja. Szybszy profil włącza się w BIOS, a RigCheck nigdy nie zmienia BIOS-u sam.",
            "New RAM starts slower than its rated speed by default. The faster profile is enabled in BIOS, and RigCheck never changes BIOS settings itself.",
        ),
        items,
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    let _ = is_jedec_default(0, 0);
    CheckResult::windows_only(ID, title(), CAT)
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
