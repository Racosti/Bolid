//! Active Windows power plan.

use super::{t, Category, CheckResult, Status};

const ID: &str = "power_plan";
const CAT: Category = Category::Windows;

pub const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const HIGH: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
const ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

fn title() -> String {
    t("Plan zasilania", "Power plan")
}

/// Pulls the GUID out of `powercfg /getactivescheme` output (works in every language).
pub fn parse_guid(output: &str) -> Option<String> {
    output
        .split_whitespace()
        .find(|w| w.len() == 36 && w.matches('-').count() == 4)
        .map(|w| w.to_lowercase())
}

/// Runs `powercfg` without flashing a console window and returns its output.
#[cfg(windows)]
pub fn powercfg(args: &[&str]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let o = std::process::Command::new("powercfg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stdout).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&o.stdout).to_string())
}

#[cfg(windows)]
pub fn active_guid() -> Result<String, String> {
    powercfg(&["/getactivescheme"]).and_then(|out| {
        parse_guid(&out).ok_or_else(|| {
            t(
                "Nie udało się odczytać aktywnego planu.",
                "Could not read the active plan.",
            )
        })
    })
}

/// Is the "High performance" plan available? Many laptops (Modern Standby) hide it.
#[cfg(windows)]
pub fn high_performance_available() -> bool {
    powercfg(&["/list"])
        .map(|l| l.to_lowercase().contains(HIGH))
        .unwrap_or(false)
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    let guid = match active_guid() {
        Ok(g) => g,
        Err(e) => {
            return CheckResult::unknown(
                ID,
                title(),
                CAT,
                t(
                    format!("Błąd powercfg: {e}"),
                    format!("powercfg error: {e}"),
                ),
            )
        }
    };
    if crate::cpuinfo::dual_ccd_x3d(&crate::cpuinfo::get().name) {
        let balanced = guid == BALANCED;
        return CheckResult {
            id: ID,
            title: title(),
            category: CAT,
            fixable: false,
            fix: None,
            status: if balanced { Status::Ok } else { Status::Warn },
            found: if balanced { t("Zrównoważony", "Balanced") } else { t("Inny niż „Zrównoważony”", "Not \"Balanced\"") },
            recommendation: if balanced {
                super::nothing_to_change()
            } else {
                t(
                    "Na Ryzenie X3D z dwoma CCD przełącz na „Zrównoważony” (Panel sterowania → Opcje zasilania). AMD wymaga go do parkowania rdzeni bez 3D V-Cache.",
                    "On a dual-CCD Ryzen X3D switch to \"Balanced\" (Control Panel → Power Options). AMD needs it to park the cores without 3D V-Cache.",
                )
            },
            details: t(
                "Plan „Wysoka wydajność” wyłącza parkowanie rdzeni, przez co gry mogą trafiać na rdzenie bez dodatkowej pamięci podręcznej i działać wolniej.",
                "\"High performance\" disables core parking, so games can land on the cores without the extra cache and run slower.",
            ),
            items: vec![],
        };
    }
    let (status, found) = match guid.as_str() {
        HIGH => (Status::Ok, t("Wysoka wydajność", "High performance")),
        ULTIMATE => (Status::Ok, t("Najwyższa wydajność", "Ultimate performance")),
        BALANCED => (Status::Info, t("Zrównoważony", "Balanced")),
        POWER_SAVER => (Status::Warn, t("Oszczędzanie energii", "Power saver")),
        _ => (
            Status::Info,
            t(
                "Plan niestandardowy (np. od producenta)",
                "Custom plan (e.g. from the manufacturer)",
            ),
        ),
    };
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: matches!(guid.as_str(), BALANCED | POWER_SAVER) && high_performance_available(),
        fix: None,
        status,
        found,
        recommendation: match status {
            Status::Warn => t(
                "Na czas grania przełącz na „Wysoka wydajność”. Na laptopie podłącz zasilacz.",
                "Switch to \"High performance\" while gaming. On a laptop, plug in the charger.",
            ),
            Status::Info => t(
                "Plan „Zrównoważony” jest w porządku na większości nowych komputerów. „Wysoka wydajność” może pomóc na starszych procesorach, kosztem prądu.",
                "\"Balanced\" is fine on most modern PCs. \"High performance\" can help on older CPUs, at the cost of power use.",
            ),
            _ => super::nothing_to_change(),
        },
        details: t(
            "Plan zasilania decyduje, jak szybko procesor przyspiesza i czy może zasypiać. Różnica w FPS jest zwykle mała, ale oszczędzanie energii potrafi ją wyraźnie obniżyć.",
            "The power plan decides how fast the CPU ramps up and whether it may sleep. The FPS difference is usually small, but Power saver can cut it noticeably.",
        ),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    let _ = (BALANCED, HIGH, POWER_SAVER, ULTIMATE);
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_polish_and_english_output() {
        let en = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)";
        let pl = "Identyfikator GUID schematu zasilania: 8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C  (Wysoka wydajność)";
        assert_eq!(super::parse_guid(en).unwrap(), super::BALANCED);
        assert_eq!(super::parse_guid(pl).unwrap(), super::HIGH);
    }
}
