//! Does the laptop's charger keep up? A charger that is too weak lets the
//! battery drain under load although it is plugged in, and the laptop then
//! cuts CPU and GPU power. Only samples taken under load say anything, so they
//! come from the game measurement and the cooling test.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub on_ac: bool,
    pub discharging: bool,
}

/// None = no battery or too few samples to say. Some(true) = plugged in the
/// whole time, yet the battery drained most of the time.
pub fn weak_charger(samples: &[Reading]) -> Option<bool> {
    if samples.len() < 10 || !samples.iter().all(|s| s.on_ac) {
        return None;
    }
    let draining = samples.iter().filter(|s| s.discharging).count();
    Some(draining * 10 >= samples.len() * 6)
}

#[cfg(windows)]
pub fn read() -> Option<Reading> {
    use windows_sys::Win32::System::Power::{CallNtPowerInformation, SystemBatteryState, SYSTEM_BATTERY_STATE};
    // SAFETY: the struct is plain data; Windows fills at most the size we pass.
    let s = unsafe {
        let mut s: SYSTEM_BATTERY_STATE = std::mem::zeroed();
        let size = std::mem::size_of::<SYSTEM_BATTERY_STATE>() as u32;
        if CallNtPowerInformation(SystemBatteryState, std::ptr::null(), 0, (&mut s as *mut SYSTEM_BATTERY_STATE).cast(), size) != 0 {
            return None;
        }
        s
    };
    (s.BatteryPresent != 0).then_some(Reading { on_ac: s.AcOnLine != 0, discharging: s.Discharging != 0 })
}

#[cfg(not(windows))]
pub fn read() -> Option<Reading> {
    None
}

/// Is the PC running from its battery right now?
pub fn on_battery() -> bool {
    read().is_some_and(|r| !r.on_ac)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_only_when_plugged_in_and_draining() {
        let r = |on_ac, discharging| Reading { on_ac, discharging };
        assert_eq!(weak_charger(&[]), None);
        assert_eq!(weak_charger(&[r(true, true); 9]), None);
        assert_eq!(weak_charger(&[r(true, true); 30]), Some(true));
        assert_eq!(weak_charger(&[r(true, false); 30]), Some(false));
        assert_eq!(weak_charger(&[r(false, true); 30]), None, "on battery says nothing about the charger");
        let mut unplugged = vec![r(true, true); 30];
        unplugged[5] = r(false, true);
        assert_eq!(weak_charger(&unplugged), None);
    }
}
