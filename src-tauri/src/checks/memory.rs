//! RAM: amount, dual channel, and is it running at the speed it was sold for (XMP / EXPO)?

use super::{t, Category, CheckResult, Status};

const ID: &str = "memory_speed";
const CAT: Category = Category::Hardware;

fn title() -> String {
    t("Pamięć RAM", "Memory (RAM)")
}

/// LPDDR (SMBIOS types 27-30 and 35-36) is soldered to the board and runs at
/// its designed speed: there is no XMP/EXPO and no slot to fill.
pub(crate) fn is_soldered_lpddr(smbios_type: u32) -> bool {
    matches!(smbios_type, 27..=30 | 35 | 36)
}

/// Default (JEDEC) speeds that boards use when XMP/EXPO is off.
pub(crate) fn is_jedec_default(mts: u32, ddr_gen: u32) -> bool {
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
    let mem_type = modules[0].smbios_memory_type.unwrap_or(0);
    let lpddr = is_soldered_lpddr(mem_type);
    let ddr_gen = match mem_type {
        26 => 4,
        34 => 5,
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

    let gen_txt = match mem_type {
        _ if ddr_gen > 0 => format!("DDR{ddr_gen}"),
        29 => "LPDDR3".into(),
        30 => "LPDDR4".into(),
        35 | 36 => "LPDDR5".into(),
        _ if lpddr => "LPDDR".into(),
        _ => "RAM".into(),
    };
    let n = modules.len();
    // Soldered memory is reported as many small chips, not modules the user
    // can add or swap, so a count would only confuse.
    let found = if lpddr {
        t(
            format!("{total_gb} GB {gen_txt}, działa na {configured} MT/s, przylutowana do płyty"),
            format!("{total_gb} GB {gen_txt}, running at {configured} MT/s, soldered to the board"),
        )
    } else {
        t(
            format!("{total_gb} GB {gen_txt}, działa na {configured} MT/s, liczba modułów: {n}"),
            format!("{total_gb} GB {gen_txt}, running at {configured} MT/s, modules: {n}"),
        )
    };

    let mut status = Status::Ok;
    let mut rec: Vec<String> = vec![];
    if !lpddr && configured > 0 && is_jedec_default(configured, ddr_gen) {
        status = Status::Warn;
        rec.push(t(
            "Pamięć prawdopodobnie działa na domyślnym taktowaniu. Sprawdź, czy w BIOS/UEFI jest włączony profil XMP (Intel) albo EXPO (AMD). Numer modelu modułu powie Ci, jaka jest jego prawdziwa prędkość.",
            "Memory is probably running at default speed. Check that the XMP (Intel) or EXPO (AMD) profile is enabled in BIOS/UEFI. The module's part number tells you its real rated speed.",
        ));
    }
    if n == 1 && !lpddr {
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
    if rec.is_empty() && lpddr {
        rec.push(t(
            "Pamięć jest przylutowana i działa z prędkością ustaloną przez producenta. Nie ma tu profilu XMP/EXPO ani wolnych gniazd, więc nie ma czego zmieniać.",
            "Memory is soldered and runs at the speed its maker set. There is no XMP/EXPO profile and no free slot, so there is nothing to change.",
        ));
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
            "Nowa pamięć RAM domyślnie startuje wolniej, niż pozwala jej specyfikacja. Szybszy profil włącza się w BIOS, a Bolid nigdy nie zmienia BIOS-u sam.",
            "New RAM starts slower than its rated speed by default. The faster profile is enabled in BIOS, and Bolid never changes BIOS settings itself.",
        ),
        items,
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    let _ = (is_jedec_default(0, 0), is_soldered_lpddr(0));
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    use super::{is_jedec_default, is_soldered_lpddr};

    #[test]
    fn detects_soldered_lpddr() {
        assert!(is_soldered_lpddr(30)); // LPDDR4, e.g. thin laptops at 4267 MT/s
        assert!(is_soldered_lpddr(35));
        assert!(!is_soldered_lpddr(26)); // DDR4
        assert!(!is_soldered_lpddr(34)); // DDR5
        assert!(!is_soldered_lpddr(0));
    }

    #[test]
    fn detects_jedec_defaults() {
        assert!(is_jedec_default(2133, 4));
        assert!(!is_jedec_default(3600, 4));
        assert!(is_jedec_default(4800, 5));
        assert!(!is_jedec_default(6000, 5));
    }
}
