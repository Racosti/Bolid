//! "Optimizations for windowed games" and variable refresh rate for windowed games.
//! Both live in one registry string: "SwapEffectUpgradeEnable=1;VRROptimizeEnable=0;".

use super::{t, Category, CheckResult, Status};

const ID: &str = "windowed_games";
const CAT: Category = Category::Graphics;

fn title() -> String {
    t(
        "Optymalizacje gier w oknie",
        "Optimizations for windowed games",
    )
}

/// Returns Some(true/false) if `key=1` / `key=0` is present, None if missing.
pub fn flag(settings: &str, key: &str) -> Option<bool> {
    settings
        .split(';')
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        .map(|(_, v)| v.trim() == "1")
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::enums::HKEY_CURRENT_USER;
    let settings = super::reg_string(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\DirectX\UserGpuPreferences",
        "DirectXUserGlobalSettings",
    )
    .unwrap_or_default();
    let swap = flag(&settings, "SwapEffectUpgradeEnable");
    let vrr = flag(&settings, "VRROptimizeEnable");

    let state = |v: Option<bool>| match v {
        Some(true) => t("włączone", "on"),
        Some(false) => t("wyłączone", "off"),
        None => t("domyślne Windows", "Windows default"),
    };
    let status = if swap == Some(false) {
        Status::Warn
    } else {
        Status::Ok
    };
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        status,
        found: t(
            format!("Optymalizacje: {}, zmienne odświeżanie (VRR): {}", state(swap), state(vrr)),
            format!("Optimizations: {}, variable refresh rate (VRR): {}", state(swap), state(vrr)),
        ),
        recommendation: if status == Status::Warn {
            t(
                "Włącz w Ustawienia → System → Ekran → Grafika → Zmień domyślne ustawienia grafiki → Optymalizacje gier w oknie.",
                "Turn it on in Settings → System → Display → Graphics → Change default graphics settings → Optimizations for windowed games.",
            )
        } else {
            super::nothing_to_change()
        },
        details: t(
            "Gry w oknie i w oknie bez ramki dostają niższe opóźnienia i obsługę Auto HDR oraz VRR. Microsoft zaleca, by było włączone.",
            "Windowed and borderless games get lower latency plus Auto HDR and VRR support. Microsoft recommends keeping it on.",
        ),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    use super::flag;

    #[test]
    fn reads_flags() {
        let s = "SwapEffectUpgradeEnable=1;VRROptimizeEnable=0;";
        assert_eq!(flag(s, "SwapEffectUpgradeEnable"), Some(true));
        assert_eq!(flag(s, "VRROptimizeEnable"), Some(false));
        assert_eq!(flag(s, "AutoHDREnable"), None);
        assert_eq!(flag("", "SwapEffectUpgradeEnable"), None);
    }
}
