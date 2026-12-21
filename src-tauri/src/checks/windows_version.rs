//! Which Windows this is and whether it still gets updates and new graphics
//! drivers. The dates come from Microsoft's lifecycle page and NVIDIA's
//! Windows 10 announcement; refresh them with releases.

use super::{t, Category, CheckResult, Status};

const ID: &str = "windows_version";
const CAT: Category = Category::Windows;

fn title() -> String {
    t("Wersja Windows", "Windows version")
}

/// Last day of security updates for Windows 11 Home and Pro, as YYYYMMDD.
const WIN11_END: &[(&str, u32)] = &[
    ("21H2", 20231010),
    ("22H2", 20241008),
    ("23H2", 20251111),
    ("24H2", 20261013),
    ("25H2", 20271012),
    ("26H1", 20290313),
    ("26H2", 20281010),
];
/// Paid/enrolled updates for Windows 10 at home (consumer ESU) end here.
const WIN10_ESU_END: u32 = 20271012;

/// Unix time to YYYYMMDD (UTC).
pub fn ymd(secs: u64) -> u32 {
    // Days to civil date, Howard Hinnant's algorithm.
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y * 10_000 + m * 100 + d) as u32
}

fn date(ymd: u32) -> String {
    let (y, m, d) = (ymd / 10_000, ymd / 100 % 100, ymd % 100);
    t(format!("{d:02}.{m:02}.{y}"), format!("{y}-{m:02}-{d:02}"))
}

pub struct Facts<'a> {
    pub build: u32,
    /// "24H2" etc.
    pub release: &'a str,
    /// "Professional", "Core" (Home), "Enterprise"...
    pub edition: &'a str,
    pub nvidia: bool,
    /// Windows 11 needs both. None = could not read.
    pub tpm2: Option<bool>,
    pub uefi: Option<bool>,
    pub today: u32,
}

pub fn build(f: &Facts) -> CheckResult {
    let mut items = vec![];
    let (status, found, recommendation, details);
    if f.build < 22_000 {
        status = Status::Warn;
        found = t("Windows 10", "Windows 10");
        if f.nvidia {
            items.push(t(
                "NVIDIA zapowiedziała, że od listopada 2026 nowe sterowniki Game Ready wymagają Windows 11. Dla Windows 10 zostają poprawki bezpieczeństwa (do października 2029).",
                "NVIDIA announced that from November 2026 new Game Ready drivers need Windows 11. Windows 10 keeps getting security fixes (until October 2029).",
            ));
        }
        items.push(if f.today <= WIN10_ESU_END {
            t(
                format!("Poprawki bezpieczeństwa Windows 10: do {}, ale tylko po zapisaniu się (Windows Update → „Zarejestruj się”).", date(WIN10_ESU_END)),
                format!("Windows 10 security updates: until {}, but only after enrolling (Windows Update → \"Enroll now\").", date(WIN10_ESU_END)),
            )
        } else {
            t("Windows 10 nie dostaje już poprawek bezpieczeństwa.", "Windows 10 no longer gets security updates.")
        });
        items.push(match (f.tpm2, f.uefi) {
            (Some(true), Some(true)) => t(
                "TPM 2.0 i UEFI są, czyli dwa najczęstsze wymagania Windows 11 spełnione. Procesor sprawdzi Windows Update.",
                "TPM 2.0 and UEFI are present, so the two most common Windows 11 requirements are met. Windows Update checks the processor.",
            ),
            (Some(false), _) | (_, Some(false)) => t(
                "Do Windows 11 brakuje TPM 2.0 albo trybu UEFI. Często wystarczy włączyć je w BIOS (karta „Gotowość pod anti-cheat”).",
                "Windows 11 needs TPM 2.0 and UEFI mode, and one is missing. Often it only has to be turned on in the BIOS (\"Anti-cheat readiness\" card).",
            ),
            _ => t("Nie udało się sprawdzić wymagań Windows 11.", "Could not check the Windows 11 requirements."),
        });
        recommendation = t(
            "Otwórz Windows Update: zapisz się na poprawki bezpieczeństwa albo sprawdź darmową aktualizację do Windows 11. Najpierw zrób kopię ważnych plików.",
            "Open Windows Update: enroll for security updates, or check for the free upgrade to Windows 11. Back up important files first.",
        );
        details = t(
            "Gry nadal działają na Windows 10, ale nowe sterowniki i wymagania anti-cheatów coraz częściej zakładają Windows 11. Decyzja należy do Ciebie, Bolid niczego tu nie zmienia.",
            "Games still run on Windows 10, but new drivers and anti-cheat requirements increasingly expect Windows 11. The decision is yours; Bolid changes nothing here.",
        );
    } else {
        // Enterprise and Education get updates for longer; no date is claimed for them.
        let home_or_pro = f.edition.starts_with("Core") || f.edition.starts_with("Professional");
        let end = WIN11_END.iter().find(|(r, _)| *r == f.release).map(|x| x.1).filter(|_| home_or_pro);
        let ended = end.is_some_and(|e| f.today > e);
        status = if ended { Status::Warn } else { Status::Ok };
        found = match end {
            Some(e) if ended => t(
                format!("Windows 11 {}: poprawki skończyły się {}", f.release, date(e)),
                format!("Windows 11 {}: updates ended on {}", f.release, date(e)),
            ),
            Some(e) => t(
                format!("Windows 11 {}, poprawki do {}", f.release, date(e)),
                format!("Windows 11 {}, updates until {}", f.release, date(e)),
            ),
            None => format!("Windows 11 {}", f.release).trim().to_string(),
        };
        recommendation = if ended {
            t(
                "Otwórz Windows Update i zainstaluj nowszą wersję Windows 11. Jest darmowa.",
                "Open Windows Update and install a newer version of Windows 11. It is free.",
            )
        } else {
            super::nothing_to_change()
        };
        details = t(
            "Każda wersja Windows 11 Home i Pro dostaje poprawki przez około dwa lata. Potem trzeba przejść na nowszą.",
            "Each version of Windows 11 Home and Pro gets updates for about two years. After that you need to move to a newer one.",
        );
    }
    CheckResult { id: ID, title: title(), category: CAT, fixable: false, fix: None, status, found, recommendation, details, items }
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build_no = crate::cpuinfo::get().os_build;
    if build_no == 0 {
        return CheckResult::unknown(ID, title(), CAT, t("Nie udało się odczytać wersji Windows.", "Could not read the Windows version."));
    }
    let s = super::anticheat::read();
    let release = super::reg_string(HKEY_LOCAL_MACHINE, KEY, "DisplayVersion").unwrap_or_default();
    let edition = super::reg_string(HKEY_LOCAL_MACHINE, KEY, "EditionID").unwrap_or_default();
    build(&Facts {
        build: build_no,
        release: &release,
        edition: &edition,
        nvidia: crate::gameperf::gpu_now().is_some_and(|g| crate::gameperf::vendor_of(&g.0) == "nvidia"),
        tpm2: s.tpm.map(|v| v == 2),
        uefi: s.uefi,
        today: ymd(crate::fixes::now()),
    })
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts<'a>(build: u32, release: &'a str, edition: &'a str) -> Facts<'a> {
        Facts { build, release, edition, nvidia: true, tpm2: Some(true), uefi: Some(true), today: 20261221 }
    }

    #[test]
    fn dates() {
        assert_eq!(ymd(0), 19700101);
        assert_eq!(ymd(1_709_164_800), 20240229);
        assert_eq!(ymd(1_798_675_199), 20261230);
        assert_eq!(ymd(1_798_675_200), 20261231);
    }

    #[test]
    fn windows_10_and_old_windows_11_need_attention() {
        crate::i18n::set_language("en");
        let w10 = build(&facts(19045, "22H2", "Core"));
        assert_eq!(w10.status, Status::Warn);
        assert_eq!(w10.items.len(), 3);
        assert!(w10.items[1].contains("2027-10-12"));
        let amd = build(&Facts { nvidia: false, tpm2: Some(false), ..facts(19045, "22H2", "Core") });
        assert_eq!(amd.items.len(), 2);
        assert!(amd.items[1].contains("missing"));
        assert_eq!(build(&facts(26100, "24H2", "Professional")).status, Status::Warn);
        assert_eq!(build(&Facts { today: 20261013, ..facts(26100, "24H2", "Core") }).status, Status::Ok, "the last day still counts");
        assert_eq!(build(&facts(26100, "24H2", "Enterprise")).status, Status::Ok);
        assert_eq!(build(&facts(26200, "25H2", "Core")).status, Status::Ok);
        assert_eq!(build(&facts(30000, "28H2", "Core")).status, Status::Ok, "unknown newer versions are not called old");
    }
}
