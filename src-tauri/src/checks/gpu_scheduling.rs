//! Hardware-accelerated GPU scheduling (HAGS).

use super::{CheckResult, Status};

const ID: &str = "gpu_scheduling";
const TITLE: &str = "Sprzętowe planowanie GPU (HAGS)";
const CAT: &str = "Karta graficzna";

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let value = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers")
        .and_then(|k| k.get_value::<u32, _>("HwSchMode"));
    let (status, found) = match value {
        Ok(2) => (Status::Ok, "Włączone"),
        Ok(1) => (Status::Warn, "Wyłączone"),
        _ => (Status::Info, "Brak ustawienia (karta lub sterownik może go nie obsługiwać)"),
    };
    CheckResult {
        id: ID,
        title: TITLE.into(),
        category: CAT,
        status,
        found: found.into(),
        recommendation: match status {
            Status::Warn => "Włącz w Ustawienia → System → Ekran → Grafika → Zmień domyślne ustawienia grafiki, potem uruchom ponownie komputer. Wymagane do generowania klatek (DLSS Frame Generation).".into(),
            Status::Ok => "Nic do zmiany.".into(),
            _ => "Zaktualizuj sterownik karty graficznej i sprawdź ponownie.".into(),
        },
        details: "HAGS pozwala karcie graficznej samej zarządzać kolejką zadań. Na nowych kartach zmniejsza opóźnienia i jest potrzebne do generowania klatek. Na bardzo starych kartach bywa bez efektu.".into(),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::unknown(ID, TITLE, CAT, "Ta funkcja działa tylko w Windows.")
}
