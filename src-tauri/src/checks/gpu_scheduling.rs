//! Hardware-accelerated GPU scheduling (HAGS).

use super::{t, Category, CheckResult, Status};

const ID: &str = "gpu_scheduling";
const CAT: Category = Category::Graphics;

fn title() -> String {
    t(
        "Sprzętowe planowanie GPU (HAGS)",
        "Hardware-accelerated GPU scheduling (HAGS)",
    )
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let value = super::reg_dword(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
        "HwSchMode",
    );
    let (status, found) = match value {
        Some(2) => (Status::Ok, t("Włączone", "On")),
        Some(1) => (Status::Warn, t("Wyłączone", "Off")),
        _ => (
            Status::Info,
            t(
                "Brak ustawienia (karta lub sterownik może go nie obsługiwać)",
                "Not set (the GPU or driver may not support it)",
            ),
        ),
    };
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        // Needs admin: RigCheck asks Windows for permission and makes a restore point first.
        fixable: status == Status::Warn,
        fix: None,
        status,
        found,
        recommendation: match status {
            Status::Warn => t(
                "Włącz (przycisk „Napraw” zrobi to za Ciebie), potem uruchom ponownie komputer. Wymagane do generowania klatek (DLSS Frame Generation).",
                "Turn it on (the \"Fix\" button does it for you), then restart the PC. Required for frame generation (DLSS Frame Generation).",
            ),
            Status::Ok => super::nothing_to_change(),
            _ => t("Zaktualizuj sterownik karty graficznej i sprawdź ponownie.", "Update your graphics driver and check again."),
        },
        details: t(
            "HAGS pozwala karcie graficznej samej zarządzać kolejką zadań. Na nowych kartach zmniejsza opóźnienia i jest potrzebne do generowania klatek. Na bardzo starych kartach bywa bez efektu.",
            "HAGS lets the graphics card manage its own work queue. On modern cards it lowers latency and is needed for frame generation. On very old cards it may do nothing.",
        ),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}
