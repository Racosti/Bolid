//! Active Windows power plan.

use super::{CheckResult, Status};

const ID: &str = "power_plan";
const TITLE: &str = "Plan zasilania";
const CAT: &str = "Windows";

const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const HIGH: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
const ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

/// Pulls the GUID out of `powercfg /getactivescheme` output (works in every language).
pub fn parse_guid(output: &str) -> Option<String> {
    output
        .split_whitespace()
        .find(|w| w.len() == 36 && w.matches('-').count() == 4)
        .map(|w| w.to_lowercase())
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let out = match std::process::Command::new("powercfg")
        .arg("/getactivescheme")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(e) => return CheckResult::unknown(ID, TITLE, CAT, format!("Nie udało się uruchomić powercfg: {e}")),
    };
    let Some(guid) = parse_guid(&out) else {
        return CheckResult::unknown(ID, TITLE, CAT, "Nie udało się odczytać aktywnego planu.");
    };
    let (status, found) = match guid.as_str() {
        HIGH => (Status::Ok, "Wysoka wydajność"),
        ULTIMATE => (Status::Ok, "Najwyższa wydajność"),
        BALANCED => (Status::Info, "Zrównoważony"),
        POWER_SAVER => (Status::Warn, "Oszczędzanie energii"),
        _ => (Status::Info, "Plan niestandardowy (np. od producenta)"),
    };
    CheckResult {
        id: ID,
        title: TITLE.into(),
        category: CAT,
        status,
        found: found.into(),
        recommendation: match status {
            Status::Warn => "Na czas grania przełącz na „Wysoka wydajność”. Na laptopie podłącz zasilacz.".into(),
            Status::Info => "Plan „Zrównoważony” jest w porządku na większości nowych komputerów. „Wysoka wydajność” może pomóc na starszych procesorach, kosztem prądu.".into(),
            _ => "Nic do zmiany.".into(),
        },
        details: "Plan zasilania decyduje, jak szybko procesor przyspiesza i czy może zasypiać. Różnica w FPS jest zwykle mała, ale oszczędzanie energii potrafi ją wyraźnie obniżyć.".into(),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    let _ = (BALANCED, HIGH, POWER_SAVER, ULTIMATE);
    CheckResult::unknown(ID, TITLE, CAT, "Ta funkcja działa tylko w Windows.")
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
