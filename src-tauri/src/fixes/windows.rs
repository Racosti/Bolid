//! The Windows side of fixes. Every function reads the current value first and
//! returns the `Undo` steps that put it back.

use super::{RegVal, Undo};
use crate::checks::game_priority::{priority, running_game};
use crate::checks::{display, power_plan, t, windowed_games};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const GAME_BAR: &str = r"Software\Microsoft\GameBar";
const GAME_DVR: &str = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
const DIRECTX: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const HAGS: (&str, &str) = (r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode");
const DIRECTX_VALUE: &str = "DirectXUserGlobalSettings";

pub fn apply(check_id: &str) -> Result<Vec<Undo>, String> {
    match check_id {
        "game_mode" => set_dword(GAME_BAR, "AutoGameModeEnabled", 1),
        "game_dvr" => set_dword(GAME_DVR, "HistoricalCaptureEnabled", 0),
        "windowed_games" => {
            let current = read(DIRECTX, DIRECTX_VALUE);
            let text = match &current {
                Some(RegVal::String(s)) => s.clone(),
                _ => String::new(),
            };
            let new = windowed_games::set_flag(&text, "SwapEffectUpgradeEnable", true);
            write(DIRECTX, DIRECTX_VALUE, &RegVal::String(new))?;
            Ok(vec![Undo::RegValue {
                path: DIRECTX.into(),
                name: DIRECTX_VALUE.into(),
                previous: current,
            }])
        }
        "mouse_acceleration" => {
            let previous = get_mouse()?;
            set_mouse([0, 0, 0])?;
            Ok(vec![Undo::Mouse { values: previous }])
        }
        "power_plan" => {
            let previous = power_plan::active_guid()?;
            power_plan::powercfg(&["/setactive", power_plan::HIGH])?;
            Ok(vec![Undo::PowerPlan { guid: previous }])
        }
        "game_priority" => {
            let (pid, exe, _) = running_game()
                .ok_or_else(|| t("Gra nie jest uruchomiona.", "The game is not running."))?;
            let previous = priority::get(pid).unwrap_or(priority::NORMAL);
            if !priority::set(pid, priority::HIGH) {
                return Err(t(
                    "Windows nie pozwolił zmienić priorytetu (gra może być chroniona przez anti-cheat).",
                    "Windows did not allow changing the priority (the game may be protected by anti-cheat).",
                ));
            }
            Ok(vec![Undo::Priority { pid, exe, previous }])
        }
        "gpu_scheduling" => {
            let previous = hklm_dword(HAGS.0, HAGS.1);
            set_hklm_dword(HAGS.0, HAGS.1, Some(2), true)?;
            Ok(vec![Undo::HklmDword {
                path: HAGS.0.into(),
                name: HAGS.1.into(),
                previous,
            }])
        }
        "display" => {
            let plans = display::plans();
            if plans.is_empty() {
                return Err(t("Nie ma czego zmienić.", "Nothing to change."));
            }
            let mut undo = vec![];
            for p in plans {
                if let Err(e) = display::set_refresh(&p.device, p.width, p.height, p.best) {
                    // Put back the monitors that already changed, then report.
                    let _ = revert(&undo);
                    return Err(e);
                }
                undo.push(Undo::Refresh {
                    device: p.device,
                    width: p.width,
                    height: p.height,
                    hz: p.current,
                });
            }
            Ok(undo)
        }
        "background_apps" | "ram_usage" => close_for_fix(&crate::fixes::boost::closable_without_browsers()),
        "network" => close_for_fix(&crate::checks::network::bandwidth_apps_running()),
        "startup_apps" => {
            let entries = crate::autostart::optional_enabled();
            if entries.is_empty() {
                return Err(t("Nie ma czego wyłączyć.", "Nothing to switch off."));
            }
            let flag = crate::autostart::off_flag();
            let mut undo = vec![];
            for (_, _, key, name) in entries {
                match set_value(&key, &name, RegVal::Binary(flag.clone())) {
                    Ok(u) => undo.push(u),
                    Err(e) => {
                        // Put back what was already switched off, then report.
                        let _ = revert(&undo);
                        return Err(e);
                    }
                }
            }
            Ok(undo)
        }
        "cpu_scheduling" => {
            let mut undo = vec![];
            if power_plan::active_guid().ok().is_some_and(|g| g != power_plan::BALANCED) {
                let previous = power_plan::active_guid()?;
                power_plan::powercfg(&["/setactive", power_plan::BALANCED])?;
                undo.push(Undo::PowerPlan { guid: previous });
            }
            if crate::checks::cpu_scheduling::game_bar_user_off() {
                match set_dword(r"System\GameConfigStore", "GameDVR_Enabled", 1) {
                    Ok(u) => undo.extend(u),
                    Err(e) => {
                        let _ = revert(&undo);
                        return Err(e);
                    }
                }
            }
            if undo.is_empty() {
                return Err(t("Nie ma czego zmienić.", "Nothing to change."));
            }
            Ok(undo)
        }
        _ => Err(t(
            "Bolid nie umie tego naprawić.",
            "Bolid can't fix this.",
        )),
    }
}

pub fn revert(undo: &[Undo]) -> Result<(), String> {
    for u in undo.iter().rev() {
        match u {
            Undo::RegValue {
                path,
                name,
                previous: Some(v),
            } => write(path, name, v)?,
            Undo::RegValue {
                path,
                name,
                previous: None,
            } => {
                // The value did not exist before: remove it again.
                if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER)
                    .open_subkey_with_flags(path, winreg::enums::KEY_SET_VALUE)
                {
                    match k.delete_value(name) {
                        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
                        _ => {}
                    }
                }
            }
            Undo::PowerPlan { guid } => {
                power_plan::powercfg(&["/setactive", guid])?;
            }
            Undo::Mouse { values } => set_mouse(*values)?,
            Undo::Priority { pid, exe, previous } => {
                // Only if the same game is still running; a closed game needs nothing.
                if is_running(*pid, exe) && !priority::set(*pid, *previous) && is_running(*pid, exe) {
                    return Err(t(
                        "Windows nie pozwolił przywrócić priorytetu gry. Wróci sam po jej zamknięciu.",
                        "Windows did not allow putting the game's priority back. It goes back when the game closes.",
                    ));
                }
            }
            Undo::RegImport { file } => reg_import(file)?,
            // changes.json can be edited by any program of this user, so only the
            // value Bolid itself changes may reach the elevated command.
            Undo::HklmDword { path, name, .. } if (path.as_str(), name.as_str()) != HAGS => {
                return Err(t("Nieznany wpis w historii zmian.", "Unknown entry in the change history."));
            }
            Undo::HklmDword { path, name, previous } => set_hklm_dword(path, name, *previous, false)?,
            Undo::Refresh { device, width, height, hz } => display::set_refresh(device, *width, *height, *hz)?,
            Undo::Relaunch { exe, args } => {
                let name = std::path::Path::new(exe)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if !running_names().contains(&name) {
                    // Apps that updated meanwhile (Teams, Spotify, Discord keep
                    // the version in the folder name) or Store apps may not start
                    // from the saved path. That must not block the rest of the
                    // undo forever: log it and go on; the user starts it from Start.
                    if let Err(e) = std::process::Command::new(exe).args(args).spawn() {
                        crate::fixes::log(&format!("RELAUNCH skipped, could not start {exe}: {e}"));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Read back every step of an undo that has been carried out.
pub fn outcomes(undo: &[Undo]) -> Vec<super::Outcome> {
    use super::Outcome::{Back, Closed, Ended, Left, Unsure};
    let same = |ok: bool| if ok { Back } else { Unsure };
    let running = undo.iter().any(|u| matches!(u, Undo::Relaunch { .. })).then(running_names).unwrap_or_default();
    undo.iter()
        .map(|u| match u {
            Undo::RegValue { path, name, previous } => same(read(path, name) == *previous),
            // The plan is only skipped when the user picked another one.
            Undo::PowerPlan { guid } => match power_plan::active_guid() {
                Ok(g) if g.eq_ignore_ascii_case(guid) => Back,
                Ok(g) if g != power_plan::HIGH => Left,
                _ => Unsure,
            },
            Undo::Mouse { values } => same(get_mouse().is_ok_and(|v| v == *values)),
            Undo::Priority { pid, exe, previous } => {
                if is_running(*pid, exe) {
                    same(priority::get(*pid) == Some(*previous))
                } else {
                    Ended
                }
            }
            Undo::Relaunch { exe, .. } => {
                let name = std::path::Path::new(exe).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                if running.contains(&name) {
                    Back
                } else {
                    Closed
                }
            }
            Undo::HklmDword { path, name, previous } => same(hklm_dword(path, name) == *previous),
            // Not used by game optimization and not comparable here.
            Undo::RegImport { .. } | Undo::Refresh { .. } => Unsure,
        })
        .collect()
}

/// Close apps for a one-click fix. Undo starts the closed ones again.
fn close_for_fix(apps: &[String]) -> Result<Vec<Undo>, String> {
    if apps.is_empty() {
        return Err(t("Nie ma czego zamknąć.", "Nothing to close."));
    }
    let (undo, closed, still) = close_apps(apps);
    if closed.is_empty() {
        let names = still.join(", ");
        return Err(t(
            format!("{names} nadal działa. Program może czekać na Twoją odpowiedź albo nie przyjmuje prośby o zamknięcie; zamknij go sam z ikony przy zegarze."),
            format!("{names} is still running. It may be waiting for your answer or ignore close requests; quit it yourself from its icon by the clock."),
        ));
    }
    Ok(undo)
}

fn hklm_dword(path: &str, name: &str) -> Option<u32> {
    RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(path)
        .and_then(|k| k.get_value::<u32, _>(name))
        .ok()
}

/// Write (or with `None` remove) a DWORD under HKEY_LOCAL_MACHINE. Windows
/// shows its admin prompt; with `restore_point` a system restore point is made
/// first (best effort: it is skipped when System Protection is off or a point
/// was made in the last 24 hours). The result is checked by reading the value back.
pub fn set_hklm_dword(path: &str, name: &str, value: Option<u32>, restore_point: bool) -> Result<(), String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    // Only fixed paths and names from Bolid's own code reach this command.
    // It is passed straight to cmd.exe, never written to a file first: a
    // script in the user's Temp folder could be swapped by another program
    // between writing it and the admin prompt.
    let key = format!(r"HKLM\{path}");
    let reg = match value {
        Some(v) => format!(r#"reg add "{key}" /v "{name}" /t REG_DWORD /d {v} /f"#),
        None => format!(r#"reg delete "{key}" /v "{name}" /f"#),
    };
    let mut cmd = String::from("/c ");
    if restore_point {
        cmd += "powershell -NoProfile -ExecutionPolicy Bypass -Command \"Checkpoint-Computer -Description 'Bolid' -RestorePointType MODIFY_SETTINGS\" >nul 2>&1 & ";
    }
    cmd += &reg;
    let handle = crate::shell::run_elevated("cmd.exe", &cmd);
    let Some(h) = handle else {
        return Err(t(
            "Bez zgody administratora nie mogę tego zmienić. Nic nie zostało zmienione.",
            "Without administrator permission I can't change this. Nothing was changed.",
        ));
    };
    // SAFETY: valid process handle, closed right after.
    unsafe {
        // A restore point can take several minutes.
        WaitForSingleObject(h, 600_000);
        CloseHandle(h);
    }
    if hklm_dword(path, name) == value {
        crate::fixes::log(&format!("ADMIN {key}\\{name} = {value:?} (restore point: {restore_point})"));
        Ok(())
    } else {
        Err(t(
            "Windows nie zapisał zmiany. Nic nie zostało zmienione.",
            "Windows did not save the change. Nothing was changed.",
        ))
    }
}

fn set_dword(path: &str, name: &str, value: u32) -> Result<Vec<Undo>, String> {
    let previous = read(path, name);
    write(path, name, &RegVal::Dword(value))?;
    Ok(vec![Undo::RegValue {
        path: path.into(),
        name: name.into(),
        previous,
    }])
}

fn read(path: &str, name: &str) -> Option<RegVal> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(path).ok()?;
    if let Ok(v) = key.get_value::<u32, _>(name) {
        return Some(RegVal::Dword(v));
    }
    if let Ok(v) = key.get_value::<String, _>(name) {
        return Some(RegVal::String(v));
    }
    match key.get_raw_value(name) {
        Ok(v) if v.vtype == winreg::enums::RegType::REG_BINARY => Some(RegVal::Binary(v.bytes.to_vec())),
        _ => None,
    }
}

/// Write a value and return the step that puts the previous one back.
pub fn set_value(path: &str, name: &str, value: RegVal) -> Result<Undo, String> {
    let previous = read(path, name);
    write(path, name, &value)?;
    Ok(Undo::RegValue {
        path: path.into(),
        name: name.into(),
        previous,
    })
}

fn write(path: &str, name: &str, value: &RegVal) -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(path)
        .map_err(|e| e.to_string())?;
    match value {
        RegVal::Dword(v) => key.set_value(name, v),
        RegVal::String(s) => key.set_value(name, s),
        RegVal::Binary(b) => key.set_raw_value(
            name,
            &winreg::RegValue {
                bytes: std::borrow::Cow::Borrowed(b),
                vtype: winreg::enums::RegType::REG_BINARY,
            },
        ),
    }
    .map_err(|e| e.to_string())
}

fn get_mouse() -> Result<[i32; 3], String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETMOUSE};
    let mut v = [0i32; 3];
    // SAFETY: SPI_GETMOUSE writes exactly three i32 values into the buffer.
    let ok = unsafe { SystemParametersInfoW(SPI_GETMOUSE, 0, v.as_mut_ptr().cast(), 0) };
    if ok == 0 {
        return Err(t(
            "Nie udało się odczytać ustawień myszy.",
            "Could not read mouse settings.",
        ));
    }
    Ok(v)
}

fn set_mouse(mut v: [i32; 3]) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETMOUSE,
    };
    // SAFETY: SPI_SETMOUSE reads exactly three i32 values from the buffer.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_SETMOUSE,
            0,
            v.as_mut_ptr().cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if ok == 0 {
        return Err(t(
            "Nie udało się zmienić ustawień myszy.",
            "Could not change mouse settings.",
        ));
    }
    Ok(())
}

/// Is the process with this id still the same program?
pub fn is_running(pid: u32, exe: &str) -> bool {
    process_name(pid).is_some_and(|n| n.eq_ignore_ascii_case(exe))
}

fn process_name(pid: u32) -> Option<String> {
    use sysinfo::{Pid, ProcessesToUpdate, System};
    let mut sys = System::new().ok()?;
    let pid = Pid::from_u32(pid);
    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    sys.process(pid).map(|p| p.name().to_string_lossy().to_string())
}

fn running_names() -> Vec<String> {
    use sysinfo::{ProcessesToUpdate, System};
    let Ok(mut sys) = System::new() else {
        return vec![];
    };
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect()
}

/// The program's own "quit cleanly" switch, for tray apps that have no window
/// to receive a close request. OneDrive finishes the current sync step first.
pub(crate) fn graceful_exit_arg(name: &str) -> Option<&'static str> {
    match name {
        "onedrive.exe" => Some("/shutdown"),
        _ => None,
    }
}

/// Ask programs to close, like clicking X (no force), so they can save or ask
/// about unsaved work. Returns undo steps (start again) for the ones that closed,
/// plus the names that closed and the names still running.
pub fn close_apps(names: &[String]) -> (Vec<Undo>, Vec<String>, Vec<String>) {
    use std::os::windows::process::CommandExt;
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let Ok(mut sys) = System::new() else {
        return (vec![], vec![], names.to_vec());
    };
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet),
    );
    // The main process of a program is the one whose parent is not the same
    // program (browsers and Electron apps run many helper copies of themselves).
    // Its exe and arguments are kept so it can be started the same way again.
    let launch_of = |name: &str| {
        let same = |p: &sysinfo::Process| p.name().to_string_lossy().eq_ignore_ascii_case(name);
        let procs: Vec<&sysinfo::Process> = sys.processes().values().filter(|p| same(p)).collect();
        let main = procs
            .iter()
            .find(|p| p.parent().and_then(|pp| sys.process(pp)).is_none_or(|pp| !same(pp)))
            .or_else(|| procs.first())?;
        let exe = main.exe()?.to_string_lossy().to_string();
        let args = main
            .cmd()
            .iter()
            .skip(1)
            .map(|a| a.to_string_lossy().to_string())
            .collect::<Vec<_>>();
        Some((exe, args))
    };
    let exes: Vec<_> = names.iter().map(|n| (n.clone(), launch_of(n))).collect();

    for (name, launch) in &exes {
        // Tray apps without a window ignore a close request; the ones that
        // offer their own clean exit switch get that instead.
        let own_exit = graceful_exit_arg(name).zip(launch.as_ref());
        if let Some((arg, (exe, _))) = own_exit {
            let _ = std::process::Command::new(exe)
                .arg(arg)
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        } else {
            let _ = std::process::Command::new("taskkill")
                .args(["/IM", name])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
    }
    // Give them up to ~8 s; most are gone within one or two.
    let mut running = vec![];
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        running = running_names();
        if !names.iter().any(|n| running.contains(n)) {
            break;
        }
    }
    let mut undo = vec![];
    let mut closed = vec![];
    let mut still = vec![];
    for (name, exe) in exes {
        if running.contains(&name) {
            still.push(name);
        } else {
            if let Some((exe, args)) = exe {
                undo.push(Undo::Relaunch { exe, args });
            }
            closed.push(name);
        }
    }
    (undo, closed, still)
}

/// Bring back registry keys from a `.reg` backup.
pub fn reg_import(file: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("reg")
        .args(["import", file])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(t(
            format!("Nie udało się przywrócić kopii rejestru {file}."),
            format!("Could not restore the registry backup {file}."),
        ))
    }
}
