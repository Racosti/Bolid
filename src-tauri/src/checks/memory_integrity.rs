//! Core isolation / Memory Integrity (HVCI). Security vs. a few % of FPS.

use super::{t, Category, CheckResult, Status};

const ID: &str = "memory_integrity";
const CAT: Category = Category::Security;

fn title() -> String {
    t(
        "Integralność pamięci (izolacja rdzenia)",
        "Memory integrity (core isolation)",
    )
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let enabled = super::reg_dword(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity",
        "Enabled",
    )
    .map(|v| v != 0)
    .unwrap_or(false);
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        // Deliberately "info": RigCheck never pushes people to lower security.
        status: Status::Info,
        found: if enabled { t("Włączona", "On") } else { t("Wyłączona", "Off") },
        recommendation: t(
            "RigCheck nie zaleca wyłączania. To Twoja decyzja: bezpieczeństwo kontra kilka procent wydajności.",
            "RigCheck does not recommend turning it off. It is your call: security versus a few percent of performance.",
        ),
        details: t(
            "Ta funkcja chroni Windows przed złośliwymi sterownikami. W niektórych grach kosztuje kilka procent FPS. Niektóre gry z anti-cheatem wymagają, by była włączona.",
            "This feature protects Windows from malicious drivers. In some games it costs a few percent of FPS. Some anti-cheat systems require it to be on.",
        ),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}
