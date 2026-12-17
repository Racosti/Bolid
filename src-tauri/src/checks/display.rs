//! Graphics card, driver and monitor refresh rate.

use super::{t, Category, CheckResult, Status};

const ID: &str = "display";
const CAT: Category = Category::Graphics;

fn title() -> String {
    t(
        "Karta graficzna i odświeżanie ekranu",
        "Graphics card and refresh rate",
    )
}

/// One display that runs slower than it can at its current resolution.
#[derive(Debug, Clone, PartialEq)]
pub struct RefreshPlan {
    /// Windows device name, e.g. `\\.\DISPLAY1`.
    pub device: String,
    pub width: u32,
    pub height: u32,
    pub current: u32,
    pub best: u32,
}

/// Highest refresh rate offered for the same resolution and colour depth, if
/// the display runs at 60 Hz or less and a faster mode exists.
/// A mode is (width, height, bits per pixel, Hz).
pub fn best_refresh(current: (u32, u32, u32, u32), modes: &[(u32, u32, u32, u32)]) -> Option<u32> {
    let (w, h, bpp, hz) = current;
    if hz == 0 || hz > 60 {
        return None;
    }
    modes
        .iter()
        .filter(|m| m.0 == w && m.1 == h && m.2 == bpp)
        .map(|m| m.3)
        .max()
        .filter(|&best| best > 60 && best > hz)
}

/// Text for the fix preview: "DISPLAY1: 60 Hz → 144 Hz".
pub fn plan_text(plans: &[RefreshPlan]) -> String {
    plans
        .iter()
        .map(|p| format!("{}: {} Hz → {} Hz", p.device.trim_start_matches(r"\\.\"), p.current, p.best))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(windows)]
mod modes {
    use super::RefreshPlan;
    use windows_sys::Win32::Graphics::Gdi::{
        ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsW, CDS_TEST, CDS_UPDATEREGISTRY,
        DEVMODEW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY,
        DM_PELSHEIGHT, DM_PELSWIDTH, ENUM_CURRENT_SETTINGS,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn devmode() -> DEVMODEW {
        // SAFETY: DEVMODEW is plain data; all-zero is a valid starting value.
        let mut m: DEVMODEW = unsafe { std::mem::zeroed() };
        m.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        m
    }

    fn mode(device: &[u16], n: u32) -> Option<DEVMODEW> {
        let mut m = devmode();
        // SAFETY: device is NUL-terminated, m is a sized DEVMODEW.
        (unsafe { EnumDisplaySettingsW(device.as_ptr(), n, &mut m) } != 0).then_some(m)
    }

    /// Displays attached to the desktop.
    fn displays() -> Vec<String> {
        let mut out = vec![];
        for i in 0..16 {
            let mut d = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
            // SAFETY: d is sized; a null device name lists adapters/outputs.
            if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut d, 0) } == 0 {
                break;
            }
            if d.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0 {
                let len = d.DeviceName.iter().position(|&c| c == 0).unwrap_or(d.DeviceName.len());
                out.push(String::from_utf16_lossy(&d.DeviceName[..len]));
            }
        }
        out
    }

    pub fn plans() -> Vec<RefreshPlan> {
        let mut out = vec![];
        for name in displays() {
            let dev = wide(&name);
            let Some(cur) = mode(&dev, ENUM_CURRENT_SETTINGS) else { continue };
            let mut all = vec![];
            let mut n = 0;
            while let Some(m) = mode(&dev, n) {
                all.push((m.dmPelsWidth, m.dmPelsHeight, m.dmBitsPerPel, m.dmDisplayFrequency));
                n += 1;
                if n > 2000 {
                    break;
                }
            }
            let current = (cur.dmPelsWidth, cur.dmPelsHeight, cur.dmBitsPerPel, cur.dmDisplayFrequency);
            if let Some(best) = super::best_refresh(current, &all) {
                out.push(RefreshPlan {
                    device: name,
                    width: cur.dmPelsWidth,
                    height: cur.dmPelsHeight,
                    current: cur.dmDisplayFrequency,
                    best,
                });
            }
        }
        out
    }

    /// Switch a display to another refresh rate at the same resolution.
    /// Tested with Windows first, so an unsupported mode never reaches the screen.
    pub fn set_refresh(device: &str, width: u32, height: u32, hz: u32) -> Result<(), String> {
        let dev = wide(device);
        let mut m = devmode();
        m.dmPelsWidth = width;
        m.dmPelsHeight = height;
        m.dmDisplayFrequency = hz;
        m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
        for flags in [CDS_TEST, CDS_UPDATEREGISTRY] {
            // SAFETY: dev is NUL-terminated, m is a sized DEVMODEW.
            let r = unsafe { ChangeDisplaySettingsExW(dev.as_ptr(), &m, std::ptr::null_mut(), flags, std::ptr::null()) };
            if r != DISP_CHANGE_SUCCESSFUL {
                return Err(crate::i18n::t(
                    format!("Windows nie przyjął {hz} Hz dla {device} (kod {r})."),
                    format!("Windows did not accept {hz} Hz for {device} (code {r})."),
                ));
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
pub use modes::{plans, set_refresh};

#[cfg(not(windows))]
pub fn plans() -> Vec<RefreshPlan> {
    vec![]
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Gpu {
        name: Option<String>,
        driver_version: Option<String>,
        current_refresh_rate: Option<u32>,
        max_refresh_rate: Option<u32>,
    }

    let con = match super::wmi() {
        Ok(c) => c,
        Err(e) => return CheckResult::unknown(ID, title(), CAT, e),
    };
    let gpus: Vec<Gpu> = match con.raw_query(
        "SELECT Name, DriverVersion, CurrentRefreshRate, MaxRefreshRate FROM Win32_VideoController",
    ) {
        Ok(g) => g,
        Err(e) => {
            return CheckResult::unknown(
                ID,
                title(),
                CAT,
                t(format!("Błąd odczytu: {e}"), format!("Read error: {e}")),
            )
        }
    };

    let mut status = Status::Info;
    let mut recommendation = t(
        "Sprawdzaj co jakiś czas, czy jest nowy sterownik karty.",
        "Check for a new graphics driver from time to time.",
    );
    let items: Vec<String> = gpus
        .iter()
        .map(|g| {
            let cur = g.current_refresh_rate.unwrap_or(0);
            let max = g.max_refresh_rate.unwrap_or(0);
            // Many 120/144 Hz monitors are left at 60 Hz after install.
            if cur > 0 && cur <= 60 && max > 60 {
                status = Status::Warn;
                recommendation = t(
                    format!("Ekran działa na {cur} Hz, a sterownik zgłasza do {max} Hz. „Napraw” ustawi najwyższe odświeżanie, jakie Windows oferuje dla tej rozdzielczości (albo zmień w Ustawienia → System → Ekran → Zaawansowane ustawienia wyświetlania)."),
                    format!("The display runs at {cur} Hz, but the driver reports up to {max} Hz. \"Fix\" sets the highest rate Windows offers at this resolution (or change it in Settings → System → Display → Advanced display)."),
                );
            }
            let name = g.name.as_deref().unwrap_or("?");
            let drv = g.driver_version.as_deref().unwrap_or("?");
            t(
                format!("{name} – sterownik {drv}, odświeżanie {cur} Hz (maks. zgłaszane {max} Hz)"),
                format!("{name} – driver {drv}, refresh {cur} Hz (max reported {max} Hz)"),
            )
        })
        .collect();

    let n = gpus.len();
    // Only offer the one-click fix when Windows itself lists a faster mode.
    let fixable = status == Status::Warn && !plans().is_empty();
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable,
        fix: None,
        status,
        found: t(format!("Wykryte karty: {n}"), format!("Graphics adapters found: {n}")),
        recommendation,
        details: t(
            "Monitor 144 Hz ustawiony na 60 Hz to jeden z najczęstszych problemów. Uwaga: Windows nie zawsze podaje maksymalne odświeżanie dokładnie.",
            "A 144 Hz monitor left at 60 Hz is one of the most common problems. Note: Windows does not always report the maximum refresh rate accurately.",
        ),
        items,
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    use super::best_refresh;

    #[test]
    fn picks_fastest_mode_at_same_resolution() {
        let modes = [(1920, 1080, 32, 60), (1920, 1080, 32, 144), (1920, 1080, 32, 120), (2560, 1440, 32, 165)];
        assert_eq!(best_refresh((1920, 1080, 32, 60), &modes), Some(144));
        assert_eq!(best_refresh((1920, 1080, 32, 144), &modes), None);
        assert_eq!(best_refresh((1920, 1080, 32, 60), &[(1920, 1080, 32, 60)]), None);
        assert_eq!(best_refresh((2560, 1440, 32, 60), &[(2560, 1440, 16, 165)]), None);
    }
}
