//! Xbox Game Bar background recording ("Record what happened").

use super::{t, Category, CheckResult, Status};

const ID: &str = "game_dvr";
const CAT: Category = Category::Windows;

fn title() -> String {
    t(
        "Nagrywanie w tle (Xbox Game Bar)",
        "Background recording (Xbox Game Bar)",
    )
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::enums::HKEY_CURRENT_USER;
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
    let background =
        super::reg_dword(HKEY_CURRENT_USER, KEY, "HistoricalCaptureEnabled").unwrap_or(0) != 0;
    let capture = super::reg_dword(HKEY_CURRENT_USER, KEY, "AppCaptureEnabled").unwrap_or(1) != 0;
    // Dual-CCD Ryzen X3D: Windows finds games through Game Bar to park the
    // cores without 3D V-Cache, so RigCheck leaves capture settings alone.
    if crate::cpuinfo::dual_ccd_x3d(&crate::cpuinfo::get().name) {
        return CheckResult {
            id: ID,
            title: title(),
            category: CAT,
            fixable: false,
            fix: None,
            status: Status::Info,
            found: if background {
                t("Nagrywanie w tle jest włączone", "Background recording is on")
            } else {
                t("Nagrywanie w tle wyłączone", "Background recording off")
            },
            recommendation: t(
                "Na Twoim procesorze (Ryzen X3D z dwoma CCD) zostaw Xbox Game Bar włączony: Windows dzięki niemu rozpoznaje gry i przenosi je na rdzenie z 3D V-Cache. Samo „Nagraj to, co się stało” możesz wyłączyć ręcznie w Ustawienia → Granie → Przechwytywanie.",
                "On your processor (dual-CCD Ryzen X3D) keep Xbox Game Bar on: Windows uses it to recognise games and move them to the 3D V-Cache cores. You can turn off just \"Record what happened\" yourself in Settings → Gaming → Captures.",
            ),
            details: t(
                "Wcześniejsze wersje RigCheck wyłączały tu nagrywanie w tle. Jeśli to zrobiły, możesz to cofnąć w Historii zmian.",
                "Earlier RigCheck versions turned background recording off here. If they did, you can undo it in Change history.",
            ),
            items: vec![],
        };
    }
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: background,
        fix: None,
        status: if background { Status::Warn } else { Status::Ok },
        found: match (background, capture) {
            (true, _) => t("Nagrywanie w tle jest włączone", "Background recording is on"),
            (false, true) => t("Nagrywanie w tle wyłączone, ręczne nagrywanie dostępne", "Background recording off, manual capture available"),
            (false, false) => t("Nagrywanie wyłączone", "Capture is off"),
        },
        recommendation: if background {
            t(
                "Jeśli nie używasz funkcji „Nagraj to, co się stało”, wyłącz ją w Ustawienia → Granie → Przechwytywanie.",
                "If you don't use \"Record what happened\", turn it off in Settings → Gaming → Captures.",
            )
        } else {
            super::nothing_to_change()
        },
        details: t(
            "Nagrywanie w tle ciągle zapisuje ostatnie minuty gry. Kosztuje trochę mocy karty i dysku. Jeśli nagrywasz przez NVIDIA/AMD/OBS, ta funkcja jest zbędna.",
            "Background recording keeps saving the last minutes of gameplay. It costs some GPU and disk work. If you record with NVIDIA/AMD/OBS, you don't need it.",
        ),
        items: vec![],
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}
