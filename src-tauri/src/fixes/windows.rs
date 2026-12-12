//! The Windows side of fixes. Every function reads the current value first and
//! returns the `Undo` steps that put it back.

use super::{RegVal, Undo};
use crate::checks::{power_plan, t, windowed_games};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const GAME_BAR: &str = r"Software\Microsoft\GameBar";
const GAME_DVR: &str = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
const DIRECTX: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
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
        _ => Err(t(
            "RigCheck nie umie tego naprawić.",
            "RigCheck can't fix this.",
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
                    let _ = k.delete_value(name);
                }
            }
            Undo::PowerPlan { guid } => {
                power_plan::powercfg(&["/setactive", guid])?;
            }
            Undo::Mouse { values } => set_mouse(*values)?,
        }
    }
    Ok(())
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
    key.get_value::<String, _>(name).ok().map(RegVal::String)
}

fn write(path: &str, name: &str, value: &RegVal) -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(path)
        .map_err(|e| e.to_string())?;
    match value {
        RegVal::Dword(v) => key.set_value(name, v),
        RegVal::String(s) => key.set_value(name, s),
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
