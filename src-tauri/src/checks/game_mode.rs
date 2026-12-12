//! Windows Game Mode.

use super::{CheckResult, Status};

const ID: &str = "game_mode";
const TITLE: &str = "Tryb gry (Game Mode)";
const CAT: &str = "Windows";

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    // Missing value means Windows' default, which is "on".
    let enabled = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\GameBar")
        .and_then(|k| k.get_value::<u32, _>("AutoGameModeEnabled"))
        .map(|v| v != 0)
        .unwrap_or(true);
    CheckResult {
        id: ID,
        title: TITLE.into(),
        category: CAT,
        status: if enabled { Status::Ok } else { Status::Warn },
        found: if enabled { "Włączony" } else { "Wyłączony" }.into(),
        recommendation: if enabled {
            "Nic do zmiany.".into()
        } else {
            "Włącz w Ustawienia → Granie → Tryb gry.".into()
        },
        details: "Tryb gry każe Windowsowi wstrzymywać aktualizacje i dawać grze pierwszeństwo do procesora. Zwykle poprawia płynność, rzadko szkodzi.".into(),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::unknown(ID, TITLE, CAT, "Ta funkcja działa tylko w Windows.")
}
