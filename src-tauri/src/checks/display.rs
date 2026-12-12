//! Graphics card, driver and monitor refresh rate.

use super::{CheckResult, Status};

const ID: &str = "display";
const TITLE: &str = "Karta graficzna i odświeżanie ekranu";
const CAT: &str = "Karta graficzna";

#[cfg(windows)]
pub fn check() -> CheckResult {
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Gpu {
        name: Option<String>,
        driver_version: Option<String>,
        current_refresh_rate: Option<u32>,
        max_refresh_rate: Option<u32>,
    }

    let con = match super::wmi() {
        Ok(c) => c,
        Err(e) => return CheckResult::unknown(ID, TITLE, CAT, e),
    };
    let gpus: Vec<Gpu> = match con.raw_query(
        "SELECT Name, DriverVersion, CurrentRefreshRate, MaxRefreshRate FROM Win32_VideoController",
    ) {
        Ok(g) => g,
        Err(e) => return CheckResult::unknown(ID, TITLE, CAT, format!("Błąd odczytu: {e}")),
    };

    let mut status = Status::Info;
    let mut recommendation = "Sprawdzaj co jakiś czas, czy jest nowy sterownik karty.".to_string();
    let items: Vec<String> = gpus
        .iter()
        .map(|g| {
            let cur = g.current_refresh_rate.unwrap_or(0);
            let max = g.max_refresh_rate.unwrap_or(0);
            // Many 120/144 Hz monitors are left at 60 Hz after install.
            if cur > 0 && cur <= 60 && max > 60 {
                status = Status::Warn;
                recommendation = format!(
                    "Ekran działa na {cur} Hz, a sterownik zgłasza do {max} Hz. Zmień w Ustawienia → System → Ekran → Zaawansowane ustawienia wyświetlania."
                );
            }
            format!(
                "{} – sterownik {}, odświeżanie {} Hz (maks. zgłaszane {} Hz)",
                g.name.as_deref().unwrap_or("?"),
                g.driver_version.as_deref().unwrap_or("?"),
                cur,
                max
            )
        })
        .collect();

    CheckResult {
        id: ID,
        title: TITLE.into(),
        category: CAT,
        status,
        found: format!("Wykryte karty: {}", gpus.len()),
        recommendation,
        details: "Monitor 144 Hz ustawiony na 60 Hz to jeden z najczęstszych problemów. Uwaga: Windows nie zawsze podaje maksymalne odświeżanie dokładnie.".into(),
        items,
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::unknown(ID, TITLE, CAT, "Ta funkcja działa tylko w Windows.")
}
