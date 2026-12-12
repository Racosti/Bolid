//! Core isolation / Memory Integrity (HVCI). Security vs. a few % of FPS.

use super::{CheckResult, Status};

const ID: &str = "memory_integrity";
const TITLE: &str = "Integralność pamięci (izolacja rdzenia)";
const CAT: &str = "Bezpieczeństwo";

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let enabled = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity")
        .and_then(|k| k.get_value::<u32, _>("Enabled"))
        .map(|v| v != 0)
        .unwrap_or(false);
    CheckResult {
        id: ID,
        title: TITLE.into(),
        category: CAT,
        // Deliberately "info": RigCheck never pushes people to lower security.
        status: Status::Info,
        found: if enabled { "Włączona" } else { "Wyłączona" }.into(),
        recommendation: "RigCheck nie zaleca wyłączania. To Twoja decyzja: bezpieczeństwo kontra kilka procent wydajności.".into(),
        details: "Ta funkcja chroni Windows przed złośliwymi sterownikami. W niektórych grach kosztuje kilka procent FPS. Niektóre gry z anti-cheatem wymagają, by była włączona.".into(),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::unknown(ID, TITLE, CAT, "Ta funkcja działa tylko w Windows.")
}
