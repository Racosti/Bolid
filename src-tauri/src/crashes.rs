//! "Why did my game crash?" Reads Windows' own logs (System and Application)
//! for the last 30 days and explains crashes, blue screens, sudden restarts,
//! graphics driver resets and hardware errors in plain words. Read-only.

use crate::i18n::t;
use serde::{Deserialize, Serialize};

pub const DAYS: u32 = 30;

/// One event as read from the log (PowerShell → JSON).
#[derive(Debug, Clone, Deserialize)]
pub struct RawEvent {
    /// Unix time.
    pub t: i64,
    pub id: u32,
    pub src: String,
    /// Event data fields, as text.
    #[serde(default)]
    pub p: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A game closed with an error or stopped responding.
    GameCrash,
    /// Blue screen.
    Bluescreen,
    /// The PC turned off or restarted without shutting down.
    PowerLoss,
    /// The graphics driver stopped responding and was restarted.
    GpuReset,
    /// The processor, memory or PCIe reported a hardware error.
    Hardware,
}

#[derive(Debug, Clone, Serialize)]
pub struct Crash {
    pub time: i64,
    pub kind: Kind,
    pub title: String,
    pub detail: String,
    /// The game's exe in lower case; empty when the whole PC was affected.
    #[serde(skip)]
    pub exe: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub days: u32,
    pub events: Vec<Crash>,
    /// Plain-language conclusions, most important first.
    pub hints: Vec<String>,
}

/// Name of a blue screen stop code, with what it usually means.
pub fn bugcheck_hint(code: u32) -> (String, String) {
    let (name, pl, en) = match code {
        0x116 | 0x117 | 0x119 => ("VIDEO_TDR", "karta graficzna lub jej sterownik przestały odpowiadać", "the graphics card or its driver stopped responding"),
        0x124 => ("WHEA_UNCORRECTABLE_ERROR", "błąd sprzętu: najczęściej niestabilne podkręcanie, XMP/EXPO, przegrzanie lub zasilacz", "hardware error: most often unstable overclocking, XMP/EXPO, overheating or the power supply"),
        0x1A => ("MEMORY_MANAGEMENT", "często pamięć RAM (lub zbyt agresywne XMP/EXPO)", "often the RAM (or too aggressive XMP/EXPO)"),
        0x50 => ("PAGE_FAULT_IN_NONPAGED_AREA", "sterownik albo pamięć RAM", "a driver or the RAM"),
        0x3B => ("SYSTEM_SERVICE_EXCEPTION", "zwykle sterownik (często karty graficznej) lub anti-cheat", "usually a driver (often graphics) or anti-cheat"),
        0x0A => ("IRQL_NOT_LESS_OR_EQUAL", "sterownik albo pamięć RAM", "a driver or the RAM"),
        0xD1 => ("DRIVER_IRQL_NOT_LESS_OR_EQUAL", "sterownik (często sieciowy lub graficzny)", "a driver (often network or graphics)"),
        0x133 => ("DPC_WATCHDOG_VIOLATION", "sterownik lub oprogramowanie dysku SSD", "a driver or SSD firmware"),
        0x9F => ("DRIVER_POWER_STATE_FAILURE", "sterownik przy usypianiu lub budzeniu", "a driver during sleep or wake"),
        0xEF => ("CRITICAL_PROCESS_DIED", "uszkodzone pliki systemu albo dysk", "damaged system files or a failing drive"),
        0x139 => ("KERNEL_SECURITY_CHECK_FAILURE", "sterownik albo pamięć RAM", "a driver or the RAM"),
        0x7E | 0x1E | 0x7F => ("SYSTEM_THREAD_EXCEPTION", "sterownik albo niestabilny sprzęt", "a driver or unstable hardware"),
        _ => ("", "przyczyna nieoczywista: zapisz kod i sprawdź go na forum", "no obvious cause: note the code and look it up"),
    };
    let label = if name.is_empty() { format!("0x{code:X}") } else { format!("{name} (0x{code:X})") };
    (label, t(pl, en))
}

/// "0x00000116 (0x..., ...)" or "278" -> 0x116
pub fn parse_code(s: &str) -> Option<u32> {
    let first = s.split([' ', '(']).next()?.trim();
    match first.strip_prefix("0x").or_else(|| first.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => first.parse::<u64>().ok().map(|v| v as u32),
    }
}

fn file_name(p: &str) -> String {
    p.rsplit(['\\', '/']).next().unwrap_or(p).to_string()
}

/// Turn one log event into something to show, or None if it is not interesting.
pub fn classify(e: &RawEvent) -> Option<Crash> {
    let src = e.src.to_lowercase();
    let p = |i: usize| e.p.get(i).map(String::as_str).unwrap_or("");
    let mut crashed = String::new();
    let (kind, title, detail) = match (src.as_str(), e.id) {
        ("application error", 1000) | ("application hang", 1002) => {
            // Field 10 (newer Windows) is the full path; field 0 is the exe name.
            let path = e.p.iter().find(|v| v.to_lowercase().ends_with(".exe") && v.contains('\\')).cloned().unwrap_or_default();
            if !crate::checks::game_priority::is_game_path(&path) {
                return None;
            }
            let exe = if p(0).is_empty() { file_name(&path) } else { p(0).to_string() };
            crashed = exe.to_lowercase();
            if e.id == 1002 {
                (Kind::GameCrash, t(format!("Gra przestała odpowiadać: {exe}"), format!("Game stopped responding: {exe}")), path)
            } else {
                let module = p(3);
                let code = p(6);
                (
                    Kind::GameCrash,
                    t(format!("Gra się wysypała: {exe}"), format!("Game crashed: {exe}")),
                    t(format!("Moduł: {module}, kod: {code}"), format!("Module: {module}, code: {code}")),
                )
            }
        }
        ("microsoft-windows-wer-systemerrorreporting", 1001) => {
            let code = parse_code(p(0)).unwrap_or(0);
            let (label, hint) = bugcheck_hint(code);
            (Kind::Bluescreen, t(format!("Niebieski ekran: {label}"), format!("Blue screen: {label}")), hint)
        }
        ("microsoft-windows-kernel-power", 41) => {
            // Field 0 is the bug check code; 0 means the power simply went away.
            if parse_code(p(0)).unwrap_or(0) != 0 {
                return None; // the blue screen itself is reported by event 1001
            }
            (
                Kind::PowerLoss,
                t("Komputer nagle się wyłączył lub zrestartował", "The PC suddenly turned off or restarted"),
                t(
                    "Bez niebieskiego ekranu. W grach to najczęściej zasilacz, przegrzanie albo niestabilne podkręcanie (lub ktoś wcisnął przycisk).",
                    "Without a blue screen. During games this is most often the power supply, overheating or unstable overclocking (or the power button).",
                ),
            )
        }
        ("display", 4101) | ("nvlddmkm", 13) | ("nvlddmkm", 153) | ("amdkmdag", 4101) => (
            Kind::GpuReset,
            t("Sterownik karty graficznej przestał odpowiadać i został zrestartowany", "The graphics driver stopped responding and was restarted"),
            t(
                "Gra zwykle wtedy zamarza lub się wyłącza. Najczęściej: sterownik (zrób czystą instalację), podkręcona karta, przegrzanie albo zasilacz.",
                "The game usually freezes or closes. Most often: the driver (do a clean install), an overclocked card, overheating or the power supply.",
            ),
        ),
        ("microsoft-windows-whea-logger", id) if [1, 17, 18, 19, 46, 47].contains(&id) => {
            let fatal = id == 18 || id == 1 || id == 46;
            (
                Kind::Hardware,
                if fatal {
                    t("Krytyczny błąd sprzętu (WHEA)", "Fatal hardware error (WHEA)")
                } else {
                    t("Skorygowany błąd sprzętu (WHEA)", "Corrected hardware error (WHEA)")
                },
                t(
                    "Procesor, pamięć lub złącze PCIe zgłosiły błąd. Typowe przyczyny: podkręcanie, XMP/EXPO, undervolting, przegrzanie.",
                    "The processor, memory or PCIe link reported an error. Typical causes: overclocking, XMP/EXPO, undervolting, overheating.",
                ),
            )
        }
        _ => return None,
    };
    Some(Crash { time: e.t, kind, title, detail, exe: crashed })
}

/// Conclusions across all events.
pub fn hints(events: &[Crash]) -> Vec<String> {
    let n = |k: Kind| events.iter().filter(|e| e.kind == k).count();
    let mut out = vec![];
    if events.is_empty() {
        out.push(t(
            format!("W ciągu {DAYS} dni Windows nie zapisał żadnej awarii gier, niebieskiego ekranu ani nagłego wyłączenia."),
            format!("In the last {DAYS} days Windows logged no game crashes, blue screens or sudden shutdowns."),
        ));
        return out;
    }
    let hw = n(Kind::Hardware);
    let bsod = n(Kind::Bluescreen);
    let gpu = n(Kind::GpuReset);
    let power = n(Kind::PowerLoss);
    let games = n(Kind::GameCrash);
    if hw > 0 {
        out.push(t(
            format!("Błędy sprzętu (WHEA): {hw}. Jeśli masz włączone XMP/EXPO lub podkręcanie, spróbuj na chwilę je wyłączyć albo obniżyć – jeśli awarie znikną, to była przyczyna. Sprawdź też temperatury."),
            format!("Hardware errors (WHEA): {hw}. If XMP/EXPO or overclocking is on, try turning it off or lower for a while – if crashes stop, that was the cause. Also check temperatures."),
        ));
    }
    if gpu > 0 {
        out.push(t(
            format!("Reset sterownika karty: {gpu}. Zainstaluj sterownik od nowa (najlepiej „czysta instalacja”), cofnij podkręcanie karty i sprawdź jej temperaturę."),
            format!("Graphics driver resets: {gpu}. Reinstall the driver (ideally a \"clean install\"), undo any GPU overclock and check its temperature."),
        ));
    }
    if power > 0 {
        out.push(t(
            format!("Nagłe wyłączenia bez niebieskiego ekranu: {power}. Pod obciążeniem w grze to najczęściej zasilacz albo przegrzanie."),
            format!("Sudden shutdowns without a blue screen: {power}. Under game load this is most often the power supply or overheating."),
        ));
    }
    if bsod > 0 {
        out.push(t(
            format!("Niebieskie ekrany: {bsod}. Przy każdym jest kod i jego najczęstsza przyczyna."),
            format!("Blue screens: {bsod}. Each one lists its code and the most common cause."),
        ));
    }
    if games > 0 && hw + gpu + power + bsod == 0 {
        out.push(t(
            format!("Awarie samych gier: {games}, bez problemów sprzętu. Zwykle pomaga sprawdzenie plików gry w launcherze (Steam: Właściwości → Zainstalowane pliki → Sprawdź spójność) i aktualny sterownik karty."),
            format!("Crashes of games only: {games}, with no hardware problems. Usually it helps to verify the game files in the launcher (Steam: Properties → Installed Files → Verify integrity) and update the graphics driver."),
        ));
    }
    out.push(t(
        "To możliwe przyczyny, nie pewniki: Bolid czyta tylko to, co zapisał Windows.",
        "These are likely causes, not certainties: Bolid only reads what Windows logged.",
    ));
    out
}

pub fn build(raw: &[RawEvent]) -> Report {
    let mut events: Vec<Crash> = raw.iter().filter_map(classify).collect();
    events.sort_by_key(|e| std::cmp::Reverse(e.time));
    let hints = hints(&events);
    Report { days: DAYS, events, hints }
}

pub fn scan() -> Result<Report, String> {
    crate::checks::game_priority::refresh_known(false);
    read_log(crate::fixes::now().saturating_sub(DAYS as u64 * 86_400)).map(|raw| build(&raw))
}

/// What went wrong while a game was running: its own crash, or trouble with the
/// driver or the whole PC. Corrected hardware errors don't stop a game, so they
/// stay on the PC health page.
pub fn during(events: &[RawEvent], exe: &str, from: u64, to: u64) -> Option<Crash> {
    let inside = |c: &Crash| c.time >= from as i64 && c.time <= to as i64;
    let mine = |c: &Crash| match c.kind {
        Kind::GameCrash => c.exe == exe,
        Kind::Hardware => false,
        _ => true,
    };
    // The game's own crash says more about it than the rest; then whatever came first.
    let mut found: Vec<Crash> = events.iter().filter_map(classify).filter(|c| inside(c) && mine(c)).collect();
    found.sort_by_key(|c| (c.kind != Kind::GameCrash, c.time));
    found.into_iter().next()
}

/// Events since a moment (Unix time).
#[cfg(windows)]
pub fn read_log(since: u64) -> Result<Vec<RawEvent>, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Get-WinEvent with fixed filters; event data is turned into plain strings.
    let script = format!(
        r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8
$since=[DateTimeOffset]::FromUnixTimeSeconds({since}).LocalDateTime
$e=@()
foreach($q in @(@('System','Microsoft-Windows-Kernel-Power',@(41)),@('System','Microsoft-Windows-WER-SystemErrorReporting',@(1001)),@('System','Display',@(4101)),@('System','nvlddmkm',@(13,153)),@('System','amdkmdag',@(4101)),@('System','Microsoft-Windows-WHEA-Logger',@(1,17,18,19,46,47)),@('Application','Application Error',@(1000)),@('Application','Application Hang',@(1002)))){{
$e+=Get-WinEvent -FilterHashtable @{{LogName=$q[0];ProviderName=$q[1];Id=$q[2];StartTime=$since}} -MaxEvents 200 -ErrorAction SilentlyContinue
}}
$o=@($e | Where-Object {{$_}} | ForEach-Object {{ [pscustomobject]@{{t=[int64]([DateTimeOffset]$_.TimeCreated).ToUnixTimeSeconds();id=$_.Id;src=[string]$_.ProviderName;p=@($_.Properties | ForEach-Object {{ [string]$_.Value }})}} }})
ConvertTo-Json -InputObject $o -Compress -Depth 3"#
    );
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| t(format!("Nie udało się odczytać dziennika: {e}"), format!("Could not read the event log: {e}")))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let text = text.trim().trim_start_matches('\u{feff}');
    // No events is "[]". Nothing at all means PowerShell was blocked or failed,
    // which must not look like "no crashes".
    if text.is_empty() || !out.status.success() {
        return Err(t("Windows nie pozwolił odczytać dziennika zdarzeń.", "Windows did not allow reading the event log."));
    }
    serde_json::from_str(text).map_err(|e| t(format!("Nieczytelny dziennik: {e}"), format!("Unreadable event log: {e}")))
}

#[cfg(not(windows))]
pub fn read_log(_: u64) -> Result<Vec<RawEvent>, String> {
    Err(t("To działa tylko w Windows.", "This only works on Windows."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: u32, src: &str, p: &[&str]) -> RawEvent {
        RawEvent { t: 1, id, src: src.into(), p: p.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn parses_codes() {
        assert_eq!(parse_code("0x00000116 (0xffff, 0x1)"), Some(0x116));
        assert_eq!(parse_code("278"), Some(278));
        assert_eq!(parse_code("0"), Some(0));
        assert_eq!(parse_code(""), None);
    }

    #[test]
    fn classifies_events() {
        crate::i18n::set_language("en");
        let game = ev(1000, "Application Error", &["eldenring.exe", "1.0", "", "ntdll.dll", "", "", "c0000005", "", "", "", r"D:\SteamLibrary\steamapps\common\ELDEN RING\Game\eldenring.exe"]);
        assert_eq!(classify(&game).unwrap().kind, Kind::GameCrash);
        let not_game = ev(1000, "Application Error", &["notepad.exe", "", "", "", "", "", "", "", "", "", r"C:\Windows\notepad.exe"]);
        assert!(classify(&not_game).is_none());
        let bsod = classify(&ev(1001, "Microsoft-Windows-WER-SystemErrorReporting", &["0x00000124 (0x0, 0x1)"])).unwrap();
        assert_eq!(bsod.kind, Kind::Bluescreen);
        assert!(bsod.title.contains("WHEA_UNCORRECTABLE_ERROR"));
        assert_eq!(classify(&ev(41, "Microsoft-Windows-Kernel-Power", &["0", "0"])).unwrap().kind, Kind::PowerLoss);
        assert!(classify(&ev(41, "Microsoft-Windows-Kernel-Power", &["278"])).is_none());
        assert_eq!(classify(&ev(4101, "Display", &[])).unwrap().kind, Kind::GpuReset);
        assert_eq!(classify(&ev(19, "Microsoft-Windows-WHEA-Logger", &[])).unwrap().kind, Kind::Hardware);
        // Same id from another source is ignored.
        assert!(classify(&ev(1, "Microsoft-Windows-Kernel-General", &[])).is_none());
    }

    #[test]
    fn crash_during_a_game_is_about_that_game() {
        crate::i18n::set_language("en");
        let at = |t: i64, mut e: RawEvent| {
            e.t = t;
            e
        };
        let crash = |exe: &str| ev(1002, "Application Hang", &[exe, &format!(r"D:\steamapps\common\X\{exe}")]);
        let log = [at(50, crash("a.exe")), at(150, crash("b.exe")), at(160, ev(19, "Microsoft-Windows-WHEA-Logger", &[]))];
        assert!(during(&log, "a.exe", 100, 200).is_none(), "too early, another game, a corrected error");
        assert_eq!(during(&log, "b.exe", 100, 200).unwrap().kind, Kind::GameCrash);
        let log = [at(150, crash("a.exe")), at(170, ev(4101, "Display", &[]))];
        assert_eq!(during(&log, "a.exe", 100, 200).unwrap().kind, Kind::GameCrash);
        assert_eq!(during(&log, "c.exe", 100, 200).unwrap().kind, Kind::GpuReset);
    }

    #[test]
    fn hints_point_at_hardware_first() {
        crate::i18n::set_language("en");
        let r = build(&[ev(19, "Microsoft-Windows-WHEA-Logger", &[]), ev(4101, "Display", &[])]);
        assert_eq!(r.events.len(), 2);
        assert!(r.hints[0].contains("WHEA"));
        assert!(build(&[]).hints[0].contains("no game crashes"));
    }

    #[test]
    fn reads_powershell_json() {
        let raw: Vec<RawEvent> = serde_json::from_str(r#"[{"t":1700000000,"id":4101,"src":"Display","p":["nvlddmkm",""]}]"#).unwrap();
        assert_eq!(build(&raw).events.len(), 1);
    }
}
