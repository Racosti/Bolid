//! What processor, board and firmware this PC has, read once and kept.
//! Several checks need the same facts (known CPU problems, dual-CCD Ryzen X3D,
//! Intel hybrid cores), so they live here. Pure rules are at the top and tested.

use serde::Serialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Cpu {
    pub name: String,
    /// Microcode revision Windows loaded (Intel/AMD), e.g. 0x12B.
    pub microcode: Option<u32>,
    pub board_maker: String,
    pub board_model: String,
    pub bios_version: String,
    /// BIOS date as YYYYMMDD.
    pub bios_date: String,
    /// Windows build number, e.g. 26100.
    pub os_build: u32,
    /// Windows build with the update number, e.g. "26100.4652".
    pub os_build_full: String,
    pub logical: usize,
}

/* ---------- Pure rules (tested) ---------- */

/// "Update Revision" from the registry: 8 bytes, little-endian. Intel keeps the
/// revision in the upper half, some AMD systems in the lower half.
pub fn parse_microcode(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < 8 {
        return None;
    }
    let low = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
    let high = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
    let v = if high != 0 { high } else { low };
    (v != 0).then_some(v)
}

/// Ryzen X3D with two CCDs, where only one has the extra cache: Windows must
/// park the other one while gaming (needs the AMD chipset driver, Game Bar and
/// the "Balanced" power plan).
pub fn dual_ccd_x3d(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    ["7900X3D", "7950X3D", "9900X3D", "9950X3D"].iter().any(|m| n.contains(m))
}

/// Model number of an Intel Core i3/i5/i7/i9 name, with its suffix:
/// "Intel(R) Core(TM) i9-14900KF" -> (9, 14900, "KF").
fn intel_core_model(name: &str) -> Option<(u32, u32, String)> {
    let n = name.to_ascii_uppercase();
    let i = n.find("CORE(TM) I").map(|i| i + 10).or_else(|| n.find("CORE I").map(|i| i + 6))?;
    let rest = &n[i..];
    let tier: u32 = rest.get(0..1)?.parse().ok()?;
    let rest = rest.get(1..)?.trim_start_matches('-');
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let suffix: String = rest[digits.len()..].chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    Some((tier, digits.parse().ok()?, suffix))
}

/// Intel 13th/14th gen desktop chips hit by the Vmin shift instability
/// (65 W and up). Laptops (H/HX/U/P) and 35 W "T" parts are not.
pub fn intel_vmin_affected(name: &str) -> bool {
    let Some((tier, model, suffix)) = intel_core_model(name) else { return false };
    let gen = model / 1000;
    if !(13..=14).contains(&gen) || model < 10000 {
        return false;
    }
    if suffix.contains('H') || suffix.contains('U') || suffix.contains('P') || suffix.contains('T') {
        return false;
    }
    match tier {
        7 | 9 => true,
        // i5-13400/14400 mostly use the older Alder Lake die.
        5 => model % 1000 >= 500,
        _ => false,
    }
}

/// The microcode Intel calls the final fix for that problem.
pub const INTEL_FIXED_MICROCODE: u32 = 0x12B;

/// Intel CPUs with performance and efficiency cores (12th gen and newer, Core Ultra).
pub fn intel_hybrid(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    if n.contains("CORE(TM) ULTRA") || n.contains("CORE ULTRA") {
        return true;
    }
    match intel_core_model(name) {
        Some((tier, model, suffix)) if (12..=14).contains(&(model / 1000)) && model >= 10000 => match tier {
            7 | 9 => true,
            // 12th gen i5: only the 12600K/KF has E-cores; 13th/14th gen i5 all do.
            5 => model / 1000 > 12 || (model % 1000 >= 600 && suffix.contains('K')),
            _ => false,
        },
        _ => false,
    }
}

/// Ryzen 9000 on an ASRock board: CPUs died on older BIOS versions in 2025.
/// ASRock says to use BIOS 3.40 or newer.
pub fn asrock_ryzen9000_old_bios(cpu: &str, board_maker: &str, bios_version: &str) -> bool {
    let c = cpu.to_ascii_uppercase();
    let ryzen9000 = c.contains("RYZEN") && ["9600", "9700", "9800", "9900", "9950"].iter().any(|m| c.contains(m));
    if !ryzen9000 || !board_maker.to_ascii_uppercase().contains("ASROCK") {
        return false;
    }
    match leading_version(bios_version) {
        Some(v) => v < 3.40 - 1e-6,
        None => false,
    }
}

/// Ryzen 7000 X3D with a BIOS from before mid-2023: some burned out from SoC
/// voltage before the AGESA 1.0.0.7b fix.
pub fn ryzen7000x3d_old_bios(cpu: &str, bios_date: &str) -> bool {
    let c = cpu.to_ascii_uppercase();
    let x3d7000 = ["7800X3D", "7900X3D", "7950X3D"].iter().any(|m| c.contains(m));
    x3d7000 && bios_date.len() >= 8 && bios_date < "20230601"
}

/// "3.25.AS01" -> 3.25, "P3.40" -> 3.40.
fn leading_version(s: &str) -> Option<f64> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let rest = &s[start..];
    let mut seen_dot = false;
    let num: String = rest
        .chars()
        .take_while(|c| {
            if *c == '.' && !seen_dot {
                seen_dot = true;
                true
            } else {
                c.is_ascii_digit()
            }
        })
        .collect();
    num.trim_end_matches('.').parse().ok()
}

/// WMI dates look like "20230501000000.000000+000".
pub fn wmi_date(s: &str) -> String {
    s.chars().take(8).filter(|c| c.is_ascii_digit()).collect()
}

/* ---------- Reading ---------- */

pub fn get() -> &'static Cpu {
    static CPU: OnceLock<Cpu> = OnceLock::new();
    CPU.get_or_init(platform::read)
}

#[cfg(windows)]
mod platform {
    use super::Cpu;
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    pub fn read() -> Cpu {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let mut c = Cpu {
            logical: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
            ..Default::default()
        };
        if let Ok(k) = hklm.open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0") {
            c.name = k.get_value::<String, _>("ProcessorNameString").unwrap_or_default().trim().to_string();
            if let Ok(raw) = k.get_raw_value("Update Revision") {
                c.microcode = super::parse_microcode(&raw.bytes);
            }
        }
        if let Ok(k) = hklm.open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") {
            let build: String = k.get_value("CurrentBuildNumber").unwrap_or_default();
            let ubr: u32 = k.get_value("UBR").unwrap_or(0);
            c.os_build = build.parse().unwrap_or(0);
            c.os_build_full = if ubr > 0 { format!("{build}.{ubr}") } else { build };
        }
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Board {
            manufacturer: Option<String>,
            product: Option<String>,
        }
        #[derive(serde::Deserialize)]
        struct Bios {
            #[serde(rename = "SMBIOSBIOSVersion")]
            version: Option<String>,
            #[serde(rename = "ReleaseDate")]
            date: Option<String>,
        }
        if let Ok(con) = crate::checks::wmi() {
            if let Some(b) = con
                .raw_query::<Board>("SELECT Manufacturer, Product FROM Win32_BaseBoard")
                .ok()
                .and_then(|v| v.into_iter().next())
            {
                c.board_maker = b.manufacturer.unwrap_or_default().trim().to_string();
                c.board_model = b.product.unwrap_or_default().trim().to_string();
            }
            if let Some(b) = con
                .raw_query::<Bios>("SELECT SMBIOSBIOSVersion, ReleaseDate FROM Win32_BIOS")
                .ok()
                .and_then(|v| v.into_iter().next())
            {
                c.bios_version = b.version.unwrap_or_default().trim().to_string();
                c.bios_date = super::wmi_date(&b.date.unwrap_or_default());
            }
        }
        c
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn read() -> super::Cpu {
        super::Cpu::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microcode() {
        assert_eq!(parse_microcode(&[0, 0, 0, 0, 0x2B, 0x01, 0, 0]), Some(0x12B));
        assert_eq!(parse_microcode(&[0x08, 0x10, 0x00, 0x0A, 0, 0, 0, 0]), Some(0x0A00_1008));
        assert_eq!(parse_microcode(&[0; 8]), None);
        assert_eq!(parse_microcode(&[1, 2]), None);
    }

    #[test]
    fn cpu_rules() {
        assert!(dual_ccd_x3d("AMD Ryzen 9 7950X3D 16-Core Processor"));
        assert!(!dual_ccd_x3d("AMD Ryzen 7 9800X3D 8-Core Processor"));
        assert!(intel_vmin_affected("13th Gen Intel(R) Core(TM) i9-13900K"));
        assert!(intel_vmin_affected("Intel(R) Core(TM) i7-14700F"));
        assert!(intel_vmin_affected("Intel(R) Core(TM) i5-14600KF"));
        assert!(!intel_vmin_affected("13th Gen Intel(R) Core(TM) i5-13400F"));
        assert!(!intel_vmin_affected("13th Gen Intel(R) Core(TM) i7-13700H"));
        assert!(!intel_vmin_affected("Intel(R) Core(TM) i9-14900HX"));
        assert!(!intel_vmin_affected("Intel(R) Core(TM) i7-12700K"));
        assert!(!intel_vmin_affected("Intel(R) Core(TM) i7-14700T"));
        assert!(intel_hybrid("12th Gen Intel(R) Core(TM) i7-12700K"));
        assert!(intel_hybrid("Intel(R) Core(TM) Ultra 7 265K"));
        assert!(!intel_hybrid("Intel(R) Core(TM) i7-9700K"));
        assert!(!intel_hybrid("12th Gen Intel(R) Core(TM) i5-12400F"));
    }

    #[test]
    fn board_rules() {
        assert!(asrock_ryzen9000_old_bios("AMD Ryzen 7 9800X3D", "ASRock", "3.25.AS01"));
        assert!(!asrock_ryzen9000_old_bios("AMD Ryzen 7 9800X3D", "ASRock", "3.40"));
        assert!(!asrock_ryzen9000_old_bios("AMD Ryzen 7 9800X3D", "ASUSTeK COMPUTER INC.", "1.0"));
        assert!(!asrock_ryzen9000_old_bios("AMD Ryzen 7 7800X3D", "ASRock", "1.0"));
        assert!(ryzen7000x3d_old_bios("AMD Ryzen 7 7800X3D 8-Core Processor", "20230315"));
        assert!(!ryzen7000x3d_old_bios("AMD Ryzen 7 7800X3D 8-Core Processor", "20240101"));
        assert_eq!(wmi_date("20230501000000.000000+000"), "20230501");
    }
}
