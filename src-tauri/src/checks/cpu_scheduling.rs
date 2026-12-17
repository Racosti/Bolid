//! Does Windows put games on the right cores?
//! - Ryzen X3D with two CCDs: only one CCD has the 3D V-Cache. Windows parks
//!   the other one while a game runs, but only with the AMD chipset driver
//!   ("3D V-Cache Performance Optimizer"), the "Balanced" power plan and Xbox
//!   Game Bar recognising the game.
//! - Intel with P- and E-cores: Windows 10 does not use Thread Director, so
//!   games can land on the slow E-cores.

use super::{t, Category, CheckResult, Status};
use crate::cpuinfo;

const ID: &str = "cpu_scheduling";
const CAT: Category = Category::Hardware;

fn title() -> String {
    t("Rdzenie dla gier (X3D / P- i E-rdzenie)", "Cores for games (X3D / P- and E-cores)")
}

#[derive(Debug, Clone, Copy, Default)]
pub struct X3dState {
    pub driver: bool,
    pub balanced: Option<bool>,
    pub game_bar_off: bool,
}

pub fn x3d_problems(s: &X3dState) -> Vec<String> {
    let mut out = vec![];
    if !s.driver {
        out.push(t(
            "Brak sterownika AMD „3D V-Cache Performance Optimizer”. Zainstaluj najnowszy sterownik chipsetu AMD ze strony amd.com.",
            "The AMD \"3D V-Cache Performance Optimizer\" driver is missing. Install the latest AMD chipset driver from amd.com.",
        ));
    }
    if s.balanced == Some(false) {
        out.push(t(
            "Plan zasilania nie jest „Zrównoważony”. AMD wymaga go, żeby parkować rdzenie bez 3D V-Cache podczas gry.",
            "The power plan is not \"Balanced\". AMD needs it to park the cores without 3D V-Cache while gaming.",
        ));
    }
    if s.game_bar_off {
        out.push(t(
            "Xbox Game Bar / nagrywanie gier jest wyłączone w rejestrze. Windows rozpoznaje gry właśnie przez Game Bar, więc gra może trafić na złe rdzenie.",
            "Xbox Game Bar / game capture is turned off in the registry. Windows recognises games through Game Bar, so a game may land on the wrong cores.",
        ));
    }
    out
}

pub fn build_x3d(cpu: &str, s: &X3dState) -> CheckResult {
    let problems = x3d_problems(s);
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status: if problems.is_empty() { Status::Ok } else { Status::Warn },
        found: if problems.is_empty() {
            t(format!("{cpu}: wszystko gotowe do parkowania rdzeni"), format!("{cpu}: ready for core parking"))
        } else {
            t(format!("{cpu}: gry mogą trafiać na rdzenie bez 3D V-Cache"), format!("{cpu}: games may land on cores without 3D V-Cache"))
        },
        recommendation: if problems.is_empty() {
            t(
                "Gdy gra nadal działa wolniej niż powinna, otwórz Game Bar (Win+G) → Ustawienia → zaznacz „Zapamiętaj, że to gra”. Pomiar płynności pokaże, na których rdzeniach naprawdę działała gra.",
                "If a game is still slower than it should be, open Game Bar (Win+G) → Settings → tick \"Remember this is a game\". The smoothness test shows which cores the game really ran on.",
            )
        } else {
            problems.join(" ")
        },
        details: t(
            "W tym procesorze tylko połowa rdzeni ma dodatkową pamięć 3D V-Cache, która daje wyższe FPS. Gdy gra trafi na drugą połowę, FPS potrafi spaść o kilkanaście procent. RigCheck nie wyłącza nagrywania w tle ani nie zmienia planu zasilania na tym procesorze, bo to psuje parkowanie.",
            "On this processor only half of the cores have the extra 3D V-Cache that gives higher FPS. When a game lands on the other half, FPS can drop by 10-20%. RigCheck does not turn off background recording or change the power plan on this CPU, because that breaks core parking.",
        ),
        items: problems,
    }
}

pub fn build_hybrid(cpu: &str, os_build: u32) -> CheckResult {
    let win10 = os_build > 0 && os_build < 22000;
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status: if win10 { Status::Warn } else { Status::Ok },
        found: if win10 {
            t(format!("{cpu} na Windows 10"), format!("{cpu} on Windows 10"))
        } else {
            t(format!("{cpu}: Windows 11 rozdziela P- i E-rdzenie"), format!("{cpu}: Windows 11 handles P- and E-cores"))
        },
        recommendation: if win10 {
            t(
                "Windows 10 nie korzysta z Intel Thread Director, więc gry czasem trafiają na wolne E-rdzenie. Windows 11 robi to lepiej. Uaktualnienie to Twoja decyzja.",
                "Windows 10 does not use Intel Thread Director, so games sometimes land on slow E-cores. Windows 11 handles this better. Upgrading is your call.",
            )
        } else {
            super::nothing_to_change()
        },
        details: t(
            "Procesory Intel od 12. generacji mają szybkie P-rdzenie i oszczędne E-rdzenie. O tym, gdzie trafi gra, decyduje Windows razem z Thread Directorem w procesorze.",
            "Intel CPUs from 12th gen on have fast P-cores and efficient E-cores. Windows decides where a game runs, together with the CPU's Thread Director.",
        ),
        items: vec![],
    }
}

/// Game capture switched off in the user's own settings (not by a policy).
#[cfg(windows)]
pub fn game_bar_user_off() -> bool {
    super::reg_dword(winreg::enums::HKEY_CURRENT_USER, r"System\GameConfigStore", "GameDVR_Enabled") == Some(0)
}

#[cfg(windows)]
pub fn x3d_state() -> X3dState {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let store = std::path::Path::new(&windir).join(r"System32\DriverStore\FileRepository");
    let in_store = std::fs::read_dir(store)
        .map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with("amd3dvcache")))
        .unwrap_or(false);
    let service = ["amd3dvcache", "amd3dvcacheSvc"].iter().any(|s| {
        winreg::RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(format!(r"SYSTEM\CurrentControlSet\Services\{s}"))
            .is_ok()
    });
    let game_bar_off = super::reg_dword(HKEY_CURRENT_USER, r"System\GameConfigStore", "GameDVR_Enabled") == Some(0)
        || super::reg_dword(HKEY_LOCAL_MACHINE, r"SOFTWARE\Policies\Microsoft\Windows\GameDVR", "AllowGameDVR") == Some(0);
    X3dState {
        driver: in_store || service,
        balanced: super::power_plan::active_guid().ok().map(|g| g == super::power_plan::BALANCED),
        game_bar_off,
    }
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    let c = cpuinfo::get();
    if cpuinfo::dual_ccd_x3d(&c.name) {
        let s = x3d_state();
        let mut r = build_x3d(&c.name, &s);
        // The power plan and the user's own Game Bar switch can be put right in
        // one click; a missing chipset driver or a policy stay manual.
        r.fixable = s.balanced == Some(false) || game_bar_user_off();
        r
    } else if cpuinfo::intel_hybrid(&c.name) {
        build_hybrid(&c.name, c.os_build)
    } else {
        CheckResult {
            id: ID,
            title: title(),
            category: CAT,
            fixable: false,
            fix: None,
            status: Status::Ok,
            found: t("Wszystkie rdzenie są takie same", "All cores are the same kind"),
            recommendation: super::nothing_to_change(),
            details: t(
                "Ta karta ma znaczenie dla procesorów Ryzen X3D z dwoma CCD (7900X3D, 7950X3D, 9900X3D, 9950X3D) i Intel z P- i E-rdzeniami. Twój procesor do nich nie należy.",
                "This matters for dual-CCD Ryzen X3D (7900X3D, 7950X3D, 9900X3D, 9950X3D) and Intel CPUs with P- and E-cores. Yours is neither.",
            ),
            items: vec![c.name.clone()],
        }
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    let _ = (build_x3d, build_hybrid, cpuinfo::get);
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x3d_and_hybrid() {
        crate::i18n::set_language("en");
        let ok = X3dState { driver: true, balanced: Some(true), game_bar_off: false };
        assert_eq!(build_x3d("7950X3D", &ok).status, Status::Ok);
        let bad = X3dState { driver: false, balanced: Some(false), game_bar_off: true };
        assert_eq!(x3d_problems(&bad).len(), 3);
        assert_eq!(build_x3d("7950X3D", &bad).status, Status::Warn);
        assert_eq!(build_hybrid("i7-12700K", 19045).status, Status::Warn);
        assert_eq!(build_hybrid("i7-12700K", 26100).status, Status::Ok);
    }
}
