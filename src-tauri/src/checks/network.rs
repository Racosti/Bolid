//! Network connection: cable or Wi-Fi, link speed, and programs that may be
//! using the connection in the background (torrents, cloud sync).

use super::{t, Category, CheckResult, Status};

const ID: &str = "network";
const CAT: Category = Category::Network;

fn title() -> String {
    t("Połączenie sieciowe", "Network connection")
}

/// Programs that often upload or download a lot in the background. Lower-case exe names.
pub const BANDWIDTH_APPS: &[&str] = &[
    "qbittorrent.exe",
    "utorrent.exe",
    "bittorrent.exe",
    "transmission-qt.exe",
    "deluge.exe",
    "onedrive.exe",
    "dropbox.exe",
    "googledrivefs.exe",
    "megasync.exe",
    "icloudservices.exe",
];

fn details() -> String {
    t(
        "W grach online liczy się nie prędkość łącza, tylko ping i jego stabilność. Kabel daje stabilniejszy ping niż Wi-Fi, a programy wysyłające pliki w tle potrafią wywołać skoki pingu. Dokładny pomiar zrobisz przyciskiem „Test połączenia”.",
        "In online games what matters is not bandwidth but ping and how stable it is. A cable gives steadier ping than Wi-Fi, and programs uploading files in the background can cause ping spikes. Use \"Connection test\" for an exact measurement.",
    )
}

/// Running programs from `BANDWIDTH_APPS`.
pub(crate) fn bandwidth_apps_running() -> Vec<String> {
    use sysinfo::{ProcessesToUpdate, System};
    let Ok(mut sys) = System::new() else {
        return vec![];
    };
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let mut names: Vec<String> = sys
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .filter(|n| BANDWIDTH_APPS.contains(&n.as_str()))
        .collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Adapter {
        name: Option<String>,
        interface_description: Option<String>,
        ndis_physical_medium: Option<u32>,
        receive_link_speed: Option<u64>,
    }

    let con = match wmi::WMIConnection::with_namespace_path(r"ROOT\StandardCimv2") {
        Ok(c) => c,
        Err(e) => return CheckResult::unknown(ID, title(), CAT, e.to_string()),
    };
    let adapters: Vec<Adapter> = match con.raw_query(
        "SELECT Name, InterfaceDescription, NdisPhysicalMedium, ReceiveLinkSpeed FROM MSFT_NetAdapter WHERE MediaConnectState = 1 AND HardwareInterface = TRUE",
    ) {
        Ok(a) => a,
        Err(e) => {
            return CheckResult::unknown(
                ID,
                title(),
                CAT,
                t(format!("Błąd odczytu: {e}"), format!("Read error: {e}")),
            )
        }
    };
    let hogs = bandwidth_apps_running();
    if adapters.is_empty() {
        return CheckResult::unknown(
            ID,
            title(),
            CAT,
            t(
                "Nie znaleziono podłączonej karty sieciowej.",
                "No connected network adapter found.",
            ),
        );
    }
    // NdisPhysicalMedium: 9 = Wi-Fi (native 802.11), 14 = Ethernet (802.3).
    let wired = adapters.iter().any(|a| a.ndis_physical_medium == Some(14));
    let wifi = !wired && adapters.iter().any(|a| a.ndis_physical_medium == Some(9));

    let mut items: Vec<String> = adapters
        .iter()
        .map(|a| {
            let kind = match a.ndis_physical_medium {
                Some(14) => t("kabel", "cable"),
                Some(9) => "Wi-Fi".to_string(),
                _ => t("inne", "other"),
            };
            let mbps = a.receive_link_speed.unwrap_or(0) / 1_000_000;
            format!(
                "{} ({}) – {kind}, {mbps} Mb/s",
                a.name.as_deref().unwrap_or("?"),
                a.interface_description.as_deref().unwrap_or("?")
            )
        })
        .collect();
    for h in &hogs {
        items.push(t(format!("W tle: {h}"), format!("In background: {h}")));
    }

    let status = if wifi || !hogs.is_empty() {
        Status::Warn
    } else {
        Status::Ok
    };
    let mut rec = vec![];
    if wifi {
        rec.push(t(
            "Grasz przez Wi-Fi. Jeśli możesz, podłącz kabel; jeśli nie, używaj pasma 5 GHz i bądź blisko routera.",
            "You're on Wi-Fi. Use a cable if you can; if not, use 5 GHz and stay close to the router.",
        ));
    }
    if !hogs.is_empty() {
        rec.push(t(
            "Programy do synchronizacji lub torrentów mogą zajmować łącze. „Napraw” zamknie je na czas gry, a cofnięcie uruchomi je z powrotem.",
            "Sync or torrent apps may be using your connection. \"Fix\" closes them while you play; undo starts them again.",
        ));
    }
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: !hogs.is_empty(),
        fix: None,
        status,
        found: if wired {
            t("Połączenie kablowe", "Wired connection")
        } else if wifi {
            t("Połączenie przez Wi-Fi", "Wi-Fi connection")
        } else {
            t("Inny rodzaj połączenia", "Other connection type")
        },
        recommendation: if rec.is_empty() {
            super::nothing_to_change()
        } else {
            rec.join(" ")
        },
        details: details(),
        items,
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    let _ = (details, bandwidth_apps_running);
    CheckResult::windows_only(ID, title(), CAT)
}
