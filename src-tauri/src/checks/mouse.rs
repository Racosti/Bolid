//! "Enhance pointer precision" (mouse acceleration).

use super::{t, Category, CheckResult, Status};

const ID: &str = "mouse_acceleration";
const CAT: Category = Category::Windows;

fn title() -> String {
    t("Przyspieszenie myszy", "Mouse acceleration")
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::enums::HKEY_CURRENT_USER;
    let on = super::reg_string(HKEY_CURRENT_USER, r"Control Panel\Mouse", "MouseSpeed")
        .map(|v| v.trim() != "0")
        .unwrap_or(true);
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: on,
        fix: None,
        status: Status::Info,
        found: if on {
            t("„Zwiększ precyzję wskaźnika” jest włączone", "\"Enhance pointer precision\" is on")
        } else {
            t("„Zwiększ precyzję wskaźnika” jest wyłączone", "\"Enhance pointer precision\" is off")
        },
        recommendation: if on {
            t(
                "W strzelankach wielu graczy wyłącza tę opcję (Ustawienia → Bluetooth i urządzenia → Mysz → Dodatkowe ustawienia myszy → Opcje wskaźnika).",
                "In shooters many players turn this off (Settings → Bluetooth & devices → Mouse → Additional mouse settings → Pointer Options).",
            )
        } else {
            super::nothing_to_change()
        },
        details: t(
            "Przy włączonej opcji ten sam ruch ręką daje różny ruch kursora zależnie od prędkości. To nie zmienia FPS, ale utrudnia celowanie. Wiele gier i tak używa surowego wejścia myszy.",
            "With it on, the same hand movement moves the cursor differently depending on speed. It doesn't change FPS but makes aiming less consistent. Many games use raw input anyway.",
        ),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}
