//! Windows Game Mode.

use super::{t, Category, CheckResult, Status};

const ID: &str = "game_mode";
const CAT: Category = Category::Windows;

fn title() -> String {
    t("Tryb gry (Game Mode)", "Game Mode")
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::enums::HKEY_CURRENT_USER;
    // Missing value means Windows' default, which is "on".
    let enabled = super::reg_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\GameBar",
        "AutoGameModeEnabled",
    )
    .map(|v| v != 0)
    .unwrap_or(true);
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: !enabled,
        fix: None,
        status: if enabled { Status::Ok } else { Status::Warn },
        found: if enabled { t("Włączony", "On") } else { t("Wyłączony", "Off") },
        recommendation: if enabled {
            super::nothing_to_change()
        } else {
            t("Włącz w Ustawienia → Granie → Tryb gry.", "Turn it on in Settings → Gaming → Game Mode.")
        },
        details: t(
            "Tryb gry każe Windowsowi wstrzymywać aktualizacje i dawać grze pierwszeństwo do procesora. Zwykle poprawia płynność, rzadko szkodzi.",
            "Game Mode tells Windows to hold back updates and give the game priority on the CPU. It usually helps smoothness and rarely hurts.",
        ),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}
