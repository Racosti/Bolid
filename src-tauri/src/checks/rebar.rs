//! Resizable BAR: lets the processor reach all of the graphics card's memory
//! at once. It is switched on in the BIOS, so Bolid only reads it. On NVIDIA
//! the driver's own tool (`nvidia-smi`) says how big the window is: 256 MiB
//! means off. AMD and Intel have no such tool without extra software.

use super::{t, Category, CheckResult, Status};

const ID: &str = "resizable_bar";
const CAT: Category = Category::Graphics;

fn title() -> String {
    t("Resizable BAR", "Resizable BAR")
}

/// Total BAR1 size in MiB of the first card in `nvidia-smi -q -d MEMORY`.
pub fn parse_bar1(out: &str) -> Option<u64> {
    let mut in_bar1 = false;
    for line in out.lines() {
        let Some((key, value)) = line.split_once(':') else {
            in_bar1 = line.trim().starts_with("BAR1 Memory Usage");
            continue;
        };
        if in_bar1 && key.trim() == "Total" {
            return value.trim().strip_suffix("MiB")?.trim().parse().ok();
        }
    }
    None
}

/// GeForce RTX 30 series and newer support it.
pub fn nvidia_supports(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    n.split_once("GEFORCE RTX ").is_some_and(|(_, rest)| {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.len() == 4 && digits.parse::<u32>().is_ok_and(|m| m >= 3000)
    })
}

pub fn build(gpu: Option<&str>, bar1: Option<u64>) -> CheckResult {
    let discrete = gpu.filter(|g| super::monitor_gpu::is_discrete_gpu(g));
    let (status, found, rec) = match discrete {
        None => (
            Status::Ok,
            t("Nie dotyczy (brak osobnej karty graficznej)", "Does not apply (no separate graphics card)"),
            super::nothing_to_change(),
        ),
        Some(g) if crate::gameperf::vendor_of(g) != "nvidia" => (
            Status::Info,
            t(format!("{g}: Windows nie podaje stanu dla tej karty"), format!("{g}: Windows doesn't report the state for this card")),
            t(
                "Sprawdź w programie karty: AMD Software → Wydajność → Dostrajanie → Smart Access Memory albo Intel Graphics Software (Resizable BAR).",
                "Check in the card's app: AMD Software → Performance → Tuning → Smart Access Memory, or Intel Graphics Software (Resizable BAR).",
            ),
        ),
        Some(g) if !nvidia_supports(g) => (
            Status::Ok,
            t(format!("{g} nie obsługuje tej funkcji"), format!("{g} doesn't support this feature")),
            super::nothing_to_change(),
        ),
        Some(_) => match bar1 {
            None => return CheckResult::unknown(ID, title(), CAT, t("Nie udało się odczytać stanu z nvidia-smi.", "Could not read the state from nvidia-smi.")),
            Some(m) if m > 256 => (Status::Ok, t("Włączony", "On"), super::nothing_to_change()),
            Some(_) => (
                Status::Info,
                t("Wyłączony", "Off"),
                t(
                    "Możesz go włączyć w BIOS: wyłącz CSM, włącz „Above 4G Decoding” i „Resizable BAR”. Windows musi działać w trybie UEFI. Bolid nie zmienia BIOS-u. Zmierz grę przed i po (Gry → Pomiar), bo nie każda zyskuje.",
                    "You can turn it on in the BIOS: disable CSM, enable \"Above 4G Decoding\" and \"Resizable BAR\". Windows must run in UEFI mode. Bolid does not change the BIOS. Measure a game before and after (Games → Measure), because not every game gains.",
                ),
            ),
        },
    };
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status,
        found,
        recommendation: rec,
        details: t(
            "Procesor widzi wtedy całą pamięć karty naraz, a nie po 256 MB. W testach Wccftech (RTX, 2025) średni FPS rósł o 4–9%, ale w części gier najwolniejsze klatki były gorsze.",
            "The processor then sees all of the card's memory at once instead of 256 MB at a time. In Wccftech's tests (RTX, 2025) average FPS went up 4–9%, but in some games the slowest frames got worse.",
        ),
        items: vec![],
    }
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let gpu = crate::gameperf::gpu_now().map(|g| g.0);
    let bar1 = gpu.as_deref().filter(|g| nvidia_supports(g)).and_then(|_| {
        let o = std::process::Command::new("nvidia-smi")
            .args(["-q", "-d", "MEMORY"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        parse_bar1(&String::from_utf8_lossy(&o.stdout))
    });
    build(gpu.as_deref(), bar1)
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMI: &str = "GPU 00000000:01:00.0\n    FB Memory Usage\n        Total                             : 8192 MiB\n        Reserved                          : 200 MiB\n    BAR1 Memory Usage\n        Total                             : 256 MiB\n        Used                              : 5 MiB\n    Conf Compute Protected Memory Usage\n        Total                             : 0 MiB\n";

    #[test]
    fn reads_bar1_not_card_memory() {
        assert_eq!(parse_bar1(SMI), Some(256));
        assert_eq!(parse_bar1(&SMI.replace("256 MiB", "8192 MiB")), Some(8192));
        assert_eq!(parse_bar1(&SMI.replace("256 MiB", "N/A")), None);
        assert_eq!(parse_bar1(""), None);
    }

    #[test]
    fn judges_by_card() {
        assert!(nvidia_supports("NVIDIA GeForce RTX 3060 Laptop GPU"));
        assert!(nvidia_supports("NVIDIA GeForce RTX 5070"));
        assert!(!nvidia_supports("NVIDIA GeForce RTX 2070 SUPER"));
        assert!(!nvidia_supports("NVIDIA GeForce GTX 1660"));
        assert!(!nvidia_supports("Quadro RTX 5000"));
        let s = |g: Option<&str>, b| build(g, b).status;
        assert_eq!(s(Some("NVIDIA GeForce RTX 4070"), Some(256)), Status::Info);
        assert_eq!(s(Some("NVIDIA GeForce RTX 4070"), Some(16384)), Status::Ok);
        assert_eq!(s(Some("NVIDIA GeForce RTX 4070"), None), Status::Unknown);
        assert_eq!(s(Some("NVIDIA GeForce RTX 2070"), None), Status::Ok);
        assert_eq!(s(Some("AMD Radeon RX 7800 XT"), None), Status::Info);
        assert_eq!(s(Some("Intel(R) Iris(R) Xe Graphics"), None), Status::Ok);
        assert_eq!(s(None, None), Status::Ok);
    }
}
