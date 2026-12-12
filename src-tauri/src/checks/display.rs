//! Graphics card, driver and monitor refresh rate.

use super::{t, Category, CheckResult, Status};

const ID: &str = "display";
const CAT: Category = Category::Graphics;

fn title() -> String {
    t(
        "Karta graficzna i odświeżanie ekranu",
        "Graphics card and refresh rate",
    )
}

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
        Err(e) => return CheckResult::unknown(ID, title(), CAT, e),
    };
    let gpus: Vec<Gpu> = match con.raw_query(
        "SELECT Name, DriverVersion, CurrentRefreshRate, MaxRefreshRate FROM Win32_VideoController",
    ) {
        Ok(g) => g,
        Err(e) => {
            return CheckResult::unknown(
                ID,
                title(),
                CAT,
                t(format!("Błąd odczytu: {e}"), format!("Read error: {e}")),
            )
        }
    };

    let mut status = Status::Info;
    let mut recommendation = t(
        "Sprawdzaj co jakiś czas, czy jest nowy sterownik karty.",
        "Check for a new graphics driver from time to time.",
    );
    let items: Vec<String> = gpus
        .iter()
        .map(|g| {
            let cur = g.current_refresh_rate.unwrap_or(0);
            let max = g.max_refresh_rate.unwrap_or(0);
            // Many 120/144 Hz monitors are left at 60 Hz after install.
            if cur > 0 && cur <= 60 && max > 60 {
                status = Status::Warn;
                recommendation = t(
                    format!("Ekran działa na {cur} Hz, a sterownik zgłasza do {max} Hz. Zmień w Ustawienia → System → Ekran → Zaawansowane ustawienia wyświetlania."),
                    format!("The display runs at {cur} Hz, but the driver reports up to {max} Hz. Change it in Settings → System → Display → Advanced display."),
                );
            }
            let name = g.name.as_deref().unwrap_or("?");
            let drv = g.driver_version.as_deref().unwrap_or("?");
            t(
                format!("{name} – sterownik {drv}, odświeżanie {cur} Hz (maks. zgłaszane {max} Hz)"),
                format!("{name} – driver {drv}, refresh {cur} Hz (max reported {max} Hz)"),
            )
        })
        .collect();

    let n = gpus.len();
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status,
        found: t(format!("Wykryte karty: {n}"), format!("Graphics adapters found: {n}")),
        recommendation,
        details: t(
            "Monitor 144 Hz ustawiony na 60 Hz to jeden z najczęstszych problemów. Uwaga: Windows nie zawsze podaje maksymalne odświeżanie dokładnie.",
            "A 144 Hz monitor left at 60 Hz is one of the most common problems. Note: Windows does not always report the maximum refresh rate accurately.",
        ),
        items,
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}
