//! Laptops: is the charger plugged in? On battery, Windows and the GPU cut power hard.

use super::{t, Category, CheckResult, Status};

const ID: &str = "power_source";
const CAT: Category = Category::Hardware;

fn title() -> String {
    t("Zasilanie laptopa", "Laptop power")
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Battery {
        battery_status: Option<u16>,
        estimated_charge_remaining: Option<u16>,
    }

    let con = match super::wmi() {
        Ok(c) => c,
        Err(e) => return CheckResult::unknown(ID, title(), CAT, e),
    };
    let batteries: Vec<Battery> = con
        .raw_query("SELECT BatteryStatus, EstimatedChargeRemaining FROM Win32_Battery")
        .unwrap_or_default();
    let Some(b) = batteries.first() else {
        return CheckResult {
            id: ID,
            title: title(),
            category: CAT,
            fixable: false,
            fix: None,
            status: Status::Ok,
            found: t(
                "Komputer stacjonarny (brak baterii)",
                "Desktop PC (no battery)",
            ),
            recommendation: super::nothing_to_change(),
            details: String::new(),
            items: vec![],
        };
    };
    // 2 = on AC power; 6–9 = charging. Anything else means running on battery.
    let on_ac = matches!(b.battery_status, Some(2) | Some(6..=9));
    let pct = b.estimated_charge_remaining.unwrap_or(0);
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status: if on_ac { Status::Ok } else { Status::Warn },
        found: if on_ac {
            t(format!("Laptop podłączony do zasilacza ({pct}%)"), format!("Laptop plugged in ({pct}%)"))
        } else {
            t(format!("Laptop pracuje na baterii ({pct}%)"), format!("Laptop running on battery ({pct}%)"))
        },
        recommendation: if on_ac {
            super::nothing_to_change()
        } else {
            t("Podłącz zasilacz przed grą.", "Plug in the charger before playing.")
        },
        details: t(
            "Na baterii laptop ogranicza moc procesora i karty graficznej, często o połowę lub więcej.",
            "On battery, laptops limit CPU and GPU power, often by half or more.",
        ),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}
