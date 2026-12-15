//! Is the monitor plugged into the graphics card? A common mistake on desktops:
//! the cable goes into the motherboard's port, so games run on the weak
//! integrated graphics. On laptops the built-in screen always goes through the
//! integrated GPU, which is normal; there the per-game setting on the Games page helps.

use super::{t, Category, CheckResult, Status};

const ID: &str = "monitor_gpu";
const CAT: Category = Category::Graphics;

fn title() -> String {
    t("Monitor podłączony do karty graficznej", "Monitor plugged into the graphics card")
}

/// A separate graphics card (not graphics built into the processor), judged by its name.
pub fn is_discrete_gpu(name: &str) -> bool {
    let n = name.to_lowercase();
    if crate::games::is_virtual_gpu(&n) {
        return false;
    }
    if n.contains("nvidia") || n.contains("geforce") || n.contains("quadro") {
        return true;
    }
    if n.contains("radeon") || n.contains("amd") {
        // Integrated Radeons: "AMD Radeon(TM) Graphics", "Radeon 780M Graphics", "Radeon Vega 8".
        return n.contains(" rx ") || n.contains(")rx") || n.contains("rx ") || n.contains("radeon pro") || n.contains("firepro") || n.contains(" r9 ") || n.contains(" hd ");
    }
    if n.contains("intel") {
        // Discrete Arc cards have a model number: "Arc(TM) A770", "Arc B580".
        // "Intel(R) Arc(TM) Graphics" is the integrated one.
        if let Some(i) = n.find("arc") {
            let rest = n[i + 3..].trim_start_matches("(tm)").trim_start();
            let mut c = rest.chars();
            return matches!(c.next(), Some('a' | 'b')) && c.next().is_some_and(|d| d.is_ascii_digit());
        }
        return false;
    }
    false
}

/// What to tell the user. `all`: every adapter, `attached`: adapters that drive a screen.
pub fn judge(all: &[String], attached: &[String], laptop: bool) -> (Status, String, String) {
    let discrete: Vec<&String> = all.iter().filter(|g| is_discrete_gpu(g)).collect();
    let attached_discrete = attached.iter().any(|g| is_discrete_gpu(g));
    let screen = attached.first().cloned().unwrap_or_else(|| "?".into());
    if discrete.is_empty() {
        return (
            Status::Ok,
            t(format!("Obraz idzie z: {screen}"), format!("The screen is driven by: {screen}")),
            super::nothing_to_change(),
        );
    }
    let card = discrete[0].clone();
    if attached_discrete || attached.is_empty() {
        return (
            Status::Ok,
            t(format!("Monitor jest podłączony do karty {card}"), format!("The monitor is plugged into {card}")),
            super::nothing_to_change(),
        );
    }
    if laptop {
        return (
            Status::Info,
            t(
                format!("Ekran laptopa działa przez grafikę zintegrowaną ({screen}). To normalne."),
                format!("The laptop screen runs through the integrated graphics ({screen}). That is normal."),
            ),
            t(
                format!("Gry powinny jednak liczyć obraz na {card}. Jeśli gra ma mało FPS, w zakładce Gry ustaw jej „mocną kartę”."),
                format!("Games should still render on {card}. If a game has low FPS, set it to the \"powerful GPU\" on the Games page."),
            ),
        );
    }
    (
        Status::Warn,
        t(
            format!("Monitor jest podłączony do płyty głównej ({screen}), a nie do karty {card}"),
            format!("The monitor is plugged into the motherboard ({screen}), not into {card}"),
        ),
        t(
            "Przełóż kabel monitora do złącza na karcie graficznej: to złącza ułożone poziomo, niżej na tylnej ściance obudowy. Złącza wyżej, pionowo przy USB, należą do płyty głównej.",
            "Move the monitor cable to a port on the graphics card: those sit horizontally, lower on the back of the case. The ports higher up, next to the USB ones, belong to the motherboard.",
        ),
    )
}

#[cfg(windows)]
pub fn check() -> CheckResult {
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP};

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct G {
        name: Option<String>,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct B {
        #[allow(dead_code)]
        name: Option<String>,
    }

    let con = match super::wmi() {
        Ok(c) => c,
        Err(e) => return CheckResult::unknown(ID, title(), CAT, e),
    };
    let all: Vec<String> = con
        .raw_query::<G>("SELECT Name FROM Win32_VideoController")
        .unwrap_or_default()
        .into_iter()
        .filter_map(|g| g.name)
        .collect();
    let laptop = !con.raw_query::<B>("SELECT Name FROM Win32_Battery").unwrap_or_default().is_empty();

    let mut attached: Vec<String> = vec![];
    for i in 0..32u32 {
        // SAFETY: zeroed struct with cb set, as the API requires.
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        // SAFETY: null device name enumerates adapters; dd is valid.
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut dd, 0) } == 0 {
            break;
        }
        if dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0 {
            let end = dd.DeviceString.iter().position(|&c| c == 0).unwrap_or(dd.DeviceString.len());
            let name = String::from_utf16_lossy(&dd.DeviceString[..end]);
            if !attached.contains(&name) {
                attached.push(name);
            }
        }
    }

    let (status, found, recommendation) = judge(&all, &attached, laptop);
    CheckResult {
        id: ID,
        title: title(),
        category: CAT,
        fixable: false,
        fix: None,
        status,
        found,
        recommendation,
        details: t(
            "Na forach to jeden z najczęstszych błędów: ktoś kupuje mocną kartę, a gra miesiącami przy 20–30 FPS, bo kabel jest w płycie głównej. Komputer działa normalnie, więc trudno to zauważyć.",
            "On forums this is one of the most common mistakes: someone buys a powerful card and plays for months at 20–30 FPS because the cable is in the motherboard. Everything else works, so it is easy to miss.",
        ),
        items: attached.iter().map(|a| t(format!("Ekran podłączony do: {a}"), format!("Screen connected to: {a}"))).collect(),
    }
}

#[cfg(not(windows))]
pub fn check() -> CheckResult {
    CheckResult::windows_only(ID, title(), CAT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_discrete_from_integrated() {
        for d in ["NVIDIA GeForce RTX 4070", "AMD Radeon RX 7800 XT", "AMD Radeon(TM) RX 6600", "Intel(R) Arc(TM) A770 Graphics", "Intel(R) Arc(TM) B580 Graphics", "NVIDIA GeForce GTX 1650"] {
            assert!(is_discrete_gpu(d), "{d}");
        }
        for i in ["Intel(R) UHD Graphics 770", "Intel(R) Iris(R) Xe Graphics", "AMD Radeon(TM) Graphics", "AMD Radeon 780M Graphics", "Intel(R) Arc(TM) Graphics", "Microsoft Basic Display Adapter", "Parsec Virtual Display Adapter"] {
            assert!(!is_discrete_gpu(i), "{i}");
        }
    }

    #[test]
    fn warns_only_on_desktop_with_cable_in_motherboard() {
        crate::i18n::set_language("en");
        let all = vec!["Intel(R) UHD Graphics 770".to_string(), "NVIDIA GeForce RTX 3080 Ti".to_string()];
        let igpu = vec!["Intel(R) UHD Graphics 770".to_string()];
        let dgpu = vec!["NVIDIA GeForce RTX 3080 Ti".to_string()];
        assert_eq!(judge(&all, &igpu, false).0, Status::Warn);
        assert_eq!(judge(&all, &igpu, true).0, Status::Info);
        assert_eq!(judge(&all, &dgpu, false).0, Status::Ok);
        assert_eq!(judge(&igpu, &igpu, false).0, Status::Ok);
    }
}
