//! Anti-cheat readiness: Secure Boot, TPM 2.0, UEFI and VBS, which newer
//! anti-cheats require (Battlefield 6, Call of Duty, Valorant, FACEIT).
//! Read-only. Bolid never touches the BIOS; it only says where to look.

use super::{t, Category, CheckResult, Status};

const ID: &str = "anticheat";
const CAT: Category = Category::Security;

fn title() -> String {
    t("Gotowość pod anti-cheat (Secure Boot, TPM)", "Anti-cheat readiness (Secure Boot, TPM)")
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct State {
    pub uefi: Option<bool>,
    pub secure_boot: Option<bool>,
    /// Some(2) = TPM 2.0, Some(1) = only TPM 1.2, Some(0) = none found.
    pub tpm: Option<u8>,
    pub vbs: Option<bool>,
    /// Secure Boot certificates from 2023 (the ones from 2011 expired in 2026).
    pub certs: Certs,
}

/// Windows' own progress of the certificate change
/// (`SecureBoot\Servicing\UEFICA2023Status`, documented in KB5068202).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Certs {
    #[default]
    Unknown,
    Old,
    InProgress,
    /// Windows tried and recorded an error; usually the BIOS needs an update.
    Failed,
    Updated,
}

pub fn certs(status: Option<&str>, error: Option<u32>) -> Certs {
    match status {
        Some(s) if s.eq_ignore_ascii_case("Updated") => Certs::Updated,
        Some(_) if error.is_some_and(|e| e != 0) => Certs::Failed,
        Some(s) if s.eq_ignore_ascii_case("InProgress") => Certs::InProgress,
        Some(s) if s.eq_ignore_ascii_case("NotStarted") => Certs::Old,
        _ => Certs::Unknown,
    }
}

/// What to do about old certificates; None = nothing. Without Secure Boot
/// they play no role yet.
fn certs_advice(s: &State) -> Option<String> {
    if s.secure_boot != Some(true) {
        return None;
    }
    match s.certs {
        Certs::Old | Certs::InProgress => Some(t(
            "Certyfikaty Secure Boot z 2011 roku wygasły w 2026, a nowe nie są jeszcze w pełni wgrane. Zainstaluj wszystkie aktualizacje Windows i uruchom komputer ponownie: Windows wymienia je sam.",
            "The Secure Boot certificates from 2011 expired in 2026 and the new ones are not fully in place yet. Install all Windows updates and restart the PC: Windows replaces them on its own.",
        )),
        Certs::Failed => Some(t(
            "Windows próbował wymienić certyfikaty Secure Boot z 2011 roku (wygasły w 2026), ale zapisał błąd. Zwykle pomaga aktualizacja BIOS ze strony producenta płyty lub laptopa. Bolid nie zmienia BIOS-u.",
            "Windows tried to replace the Secure Boot certificates from 2011 (they expired in 2026) but recorded an error. A BIOS update from the board or laptop maker usually helps. Bolid does not change the BIOS.",
        )),
        Certs::Unknown | Certs::Updated => None,
    }
}

/// Games with these requirements. (name fragment to find it installed, label, needs secure boot, needs tpm).
pub const GAMES: &[(&str, &str, bool, bool)] = &[
    ("battlefield 6", "Battlefield 6", true, true),
    ("call of duty", "Call of Duty (Black Ops 7, Warzone)", true, true),
    ("valorant", "Valorant (Windows 11)", true, true),
    ("counter-strike", "FACEIT (CS2)", true, true),
];

/// Which requirements are missing, in plain words.
pub fn missing(s: &State) -> Vec<String> {
    let mut out = vec![];
    if s.uefi == Some(false) {
        out.push(t(
            "Windows uruchamia się w starym trybie BIOS (Legacy/CSM). Secure Boot wymaga trybu UEFI i dysku GPT.",
            "Windows boots in old BIOS mode (Legacy/CSM). Secure Boot needs UEFI mode and a GPT disk.",
        ));
    }
    if s.secure_boot == Some(false) {
        out.push(t("Secure Boot jest wyłączony.", "Secure Boot is off."));
    }
    match s.tpm {
        Some(0) => out.push(t(
            "Nie widzę modułu TPM. Zwykle jest w procesorze, tylko wyłączony w BIOS (AMD: fTPM, Intel: PTT).",
            "No TPM found. It is usually built into the CPU but switched off in the BIOS (AMD: fTPM, Intel: PTT).",
        )),
        Some(1) => out.push(t("Jest tylko TPM 1.2, a gry wymagają TPM 2.0.", "Only TPM 1.2 is present; games need TPM 2.0.")),
        _ => {}
    }
    out
}

/// Status: warn only when something is missing and a game that needs it is installed.
pub fn status(s: &State, affected_installed: bool) -> Status {
    let unknown = s.secure_boot.is_none() && s.tpm.is_none();
    if unknown {
        Status::Unknown
    } else if missing(s).is_empty() {
        // The PC and games still start, so this is information, not an alarm.
        if certs_advice(s).is_some() { Status::Info } else { Status::Ok }
    } else if affected_installed {
        Status::Warn
    } else {
        Status::Info
    }
}

fn steps(board: &str) -> String {
    let key = {
        let b = board.to_ascii_uppercase();
        if b.contains("ASUS") || b.contains("MSI") || b.contains("MICRO-STAR") || b.contains("GIGABYTE") {
            "Del"
        } else if b.contains("ASROCK") {
            "F2 / Del"
        } else {
            "Del / F2 / F10"
        }
    };
    t(
        format!("Jak włączyć: Ustawienia → System → Odzyskiwanie → Uruchamianie zaawansowane → Rozwiązywanie problemów → Ustawienia oprogramowania układowego UEFI (albo klawisz {key} przy starcie). W BIOS: włącz fTPM/PTT (Security), wyłącz CSM i włącz Secure Boot (Boot). Jeśli dysk jest MBR, najpierw trzeba go przekonwertować (narzędzie Microsoft MBR2GPT, zrób kopię danych). Bolid nie zmienia BIOS-u."),
        format!("How to turn it on: Settings → System → Recovery → Advanced startup → Troubleshoot → UEFI Firmware Settings (or press {key} at boot). In the BIOS: enable fTPM/PTT (Security), disable CSM and enable Secure Boot (Boot). If the disk is MBR it must be converted first (Microsoft's MBR2GPT tool; back up your data). Bolid does not change the BIOS."),
    )
}

pub fn build(s: State, installed: &[String], board: &str) -> CheckResult {
    let affected: Vec<&str> = GAMES
        .iter()
        // CS2 itself runs without them; only FACEIT needs them, so it never counts as "won't start".
        .filter(|g| g.0 != "counter-strike" && installed.iter().any(|n| n.to_lowercase().contains(g.0)))
        .map(|g| g.1)
        .collect();
    let miss = missing(&s);
    let status = status(&s, !affected.is_empty());
    let yes_no = |v: Option<bool>| match v {
        Some(true) => t("tak", "yes"),
        Some(false) => t("nie", "no"),
        None => "?".into(),
    };
    let tpm = match s.tpm {
        Some(2) => "2.0".to_string(),
        Some(1) => "1.2".to_string(),
        Some(_) => t("brak", "none"),
        None => "?".into(),
    };
    let mut items = vec![
        format!("UEFI: {}", yes_no(s.uefi)),
        format!("Secure Boot: {}", yes_no(s.secure_boot)),
        format!("TPM: {tpm}"),
        format!("VBS: {}", yes_no(s.vbs)),
    ];
    if s.secure_boot == Some(true) {
        items.push(match s.certs {
            Certs::Updated => t("Certyfikaty Secure Boot: nowe (2023)", "Secure Boot certificates: new (2023)"),
            Certs::Old => t("Certyfikaty Secure Boot: stare (2011)", "Secure Boot certificates: old (2011)"),
            Certs::InProgress => t("Certyfikaty Secure Boot: Windows je wymienia", "Secure Boot certificates: Windows is replacing them"),
            Certs::Failed => t("Certyfikaty Secure Boot: wymiana się nie udała", "Secure Boot certificates: replacing them failed"),
            Certs::Unknown => t("Certyfikaty Secure Boot: ?", "Secure Boot certificates: ?"),
        });
    }
    items.extend(miss.iter().cloned());
    let games: Vec<&str> = GAMES.iter().map(|g| g.1).collect();
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status,
        found: match status {
            Status::Ok => t("Gotowe: Secure Boot i TPM 2.0 włączone", "Ready: Secure Boot and TPM 2.0 are on"),
            Status::Unknown => t("Nie udało się odczytać", "Could not read"),
            _ if miss.is_empty() => t(
                "Secure Boot i TPM 2.0 włączone, ale certyfikaty Secure Boot są do odświeżenia",
                "Secure Boot and TPM 2.0 are on, but the Secure Boot certificates need refreshing",
            ),
            _ if affected.is_empty() => t("Brakuje Secure Boot lub TPM 2.0", "Secure Boot or TPM 2.0 is missing"),
            _ => t(
                format!("Nie uruchomisz: {}", affected.join(", ")),
                format!("Won't start: {}", affected.join(", ")),
            ),
        },
        recommendation: if miss.is_empty() {
            certs_advice(&s).unwrap_or_else(super::nothing_to_change)
        } else {
            steps(board)
        },
        details: t(
            format!("Nowe systemy anti-cheat sprawdzają, czy komputer uruchomił się bezpiecznie. Wymagają tego m.in.: {}. Włączenie Secure Boot i TPM podnosi bezpieczeństwo i nie zmniejsza FPS. FACEIT stopniowo wymaga też VBS/IOMMU (VT-d / AMD-Vi), więc nie wyłączaj „Integralności pamięci”, jeśli grasz na FACEIT.", games.join(", ")),
            format!("New anti-cheat systems check that the PC booted securely. Among those that require it: {}. Turning on Secure Boot and TPM raises security and does not lower FPS. FACEIT is also rolling out VBS/IOMMU (VT-d / AMD-Vi) requirements, so don't turn off Memory integrity if you play on FACEIT.", games.join(", ")),
        ),
        items,
    }
}

/// TPM version from the IDs of each TPM device (upper case): 2 if any lists MSFT0101, 0 if there is none.
pub fn tpm_version(devices: &[Vec<String>]) -> u8 {
    if devices.iter().flatten().any(|id| id.contains("MSFT0101")) {
        2
    } else if devices.is_empty() {
        0
    } else {
        1
    }
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    let installed: Vec<String> = crate::games::list_basic().into_iter().map(|g| g.name).collect();
    build(read(), &installed, &crate::cpuinfo::get().board_maker)
}

#[cfg(windows)]
pub fn read() -> State {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use windows_sys::Win32::System::SystemInformation::{GetFirmwareType, FirmwareTypeUefi, FIRMWARE_TYPE};
    let mut s = State::default();
    let mut ft: FIRMWARE_TYPE = 0;
    // SAFETY: plain query with a valid out-pointer.
    if unsafe { GetFirmwareType(&mut ft) } != 0 {
        s.uefi = Some(ft == FirmwareTypeUefi);
    }
    s.secure_boot = super::reg_dword(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\SecureBoot\State",
        "UEFISecureBootEnabled",
    )
    .map(|v| v != 0)
    .or(if s.uefi == Some(false) { Some(false) } else { None });
    const SERVICING: &str = r"SYSTEM\CurrentControlSet\Control\SecureBoot\Servicing";
    s.certs = certs(
        super::reg_string(HKEY_LOCAL_MACHINE, SERVICING, "UEFICA2023Status").as_deref(),
        super::reg_dword(HKEY_LOCAL_MACHINE, SERVICING, "UEFICA2023Error"),
    );

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Dev {
        #[serde(rename = "PNPDeviceID")]
        pnp_device_id: Option<String>,
        #[serde(rename = "HardwareID")]
        hardware_id: Option<Vec<String>>,
        #[serde(rename = "CompatibleID")]
        compatible_id: Option<Vec<String>>,
    }
    if let Ok(con) = super::wmi() {
        // The TPM device. Readable without admin. A TPM 2.0 lists MSFT0101 among its IDs, but a
        // discrete chip has its vendor's own ID first (e.g. ACPI\STM0125) and MSFT0101 only as a
        // compatible ID, so look at all of them. PNP0C31 is TPM 1.2.
        if let Ok(devs) =
            con.raw_query::<Dev>("SELECT PNPDeviceID, HardwareID, CompatibleID FROM Win32_PnPEntity WHERE Service = 'TPM'")
        {
            let ids: Vec<Vec<String>> = devs
                .into_iter()
                .map(|d| {
                    d.pnp_device_id
                        .into_iter()
                        .chain(d.hardware_id.unwrap_or_default())
                        .chain(d.compatible_id.unwrap_or_default())
                        .map(|x| x.to_uppercase())
                        .collect()
                })
                .collect();
            s.tpm = Some(tpm_version(&ids));
        }
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Guard {
        virtualization_based_security_status: Option<u32>,
    }
    if let Ok(con) = wmi::WMIConnection::with_namespace_path("root\\Microsoft\\Windows\\DeviceGuard") {
        if let Ok(v) = con.raw_query::<Guard>("SELECT VirtualizationBasedSecurityStatus FROM Win32_DeviceGuard") {
            s.vbs = v.first().and_then(|g| g.virtualization_based_security_status).map(|x| x == 2);
        }
    }
    s
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    let _ = build;
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readiness() {
        crate::i18n::set_language("en");
        let good = State { uefi: Some(true), secure_boot: Some(true), tpm: Some(2), vbs: Some(false), certs: Certs::Updated };
        assert_eq!(status(&good, true), Status::Ok);
        let bad = State { uefi: Some(true), secure_boot: Some(false), tpm: Some(0), vbs: None, certs: Certs::Unknown };
        assert_eq!(missing(&bad).len(), 2);
        assert_eq!(status(&bad, false), Status::Info);
        let r = build(bad, &["Battlefield™ 6".into(), "Battlefield 6".into()], "ASUSTeK");
        assert_eq!(r.status, Status::Warn);
        assert!(r.found.contains("Battlefield 6"));
        assert!(r.recommendation.contains("Del"));
        assert_eq!(build(bad, &["Counter-Strike 2".into()], "").status, Status::Info);
        assert_eq!(status(&State::default(), true), Status::Unknown);
    }

    #[test]
    fn secure_boot_certificates() {
        crate::i18n::set_language("en");
        assert_eq!(certs(Some("Updated"), Some(0)), Certs::Updated);
        assert_eq!(certs(Some("NotStarted"), None), Certs::Old);
        assert_eq!(certs(Some("InProgress"), Some(0)), Certs::InProgress);
        assert_eq!(certs(Some("InProgress"), Some(5)), Certs::Failed);
        assert_eq!(certs(None, None), Certs::Unknown);
        let base = State { uefi: Some(true), secure_boot: Some(true), tpm: Some(2), ..Default::default() };
        let old = build(State { certs: Certs::Old, ..base }, &["Battlefield 6".into()], "");
        assert_eq!(old.status, Status::Info, "games still start, so never a warning");
        assert!(old.found.contains("certificates") && old.recommendation.contains("Windows updates"));
        assert_eq!(build(base, &[], "").status, Status::Ok, "unknown is not a problem");
        let off = State { secure_boot: Some(false), certs: Certs::Old, ..base };
        assert!(!build(off, &[], "").recommendation.contains("2011"));
    }

    #[test]
    fn tpm_ids() {
        let v = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // A discrete STMicro TPM 2.0: vendor ID first, MSFT0101 only as a compatible ID.
        assert_eq!(tpm_version(&[v(&["ACPI\\STM0125\\2&DABA3FF&0", "ACPI\\VEN_STM&DEV_0125", "ACPI\\MSFT0101", "MSFT0101"])]), 2);
        assert_eq!(tpm_version(&[v(&["ACPI\\MSFT0101\\1"])]), 2);
        assert_eq!(tpm_version(&[v(&["ACPI\\PNP0C31\\1", "*PNP0C31"])]), 1);
        assert_eq!(tpm_version(&[]), 0);
    }
}
