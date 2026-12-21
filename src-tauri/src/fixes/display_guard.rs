//! A new refresh rate must be confirmed. Windows only tests the mode with the
//! graphics driver, not with the monitor or cable, so the screen can go dark.
//! After the change the UI asks "Keep it?"; without an answer within
//! `SECONDS` the previous refresh rate comes back on its own, like in
//! Windows' own display settings.

use std::sync::Mutex;
use std::time::Duration;

pub const SECONDS: u64 = 15;

/// The change waiting for an answer (a number unique to it), if any.
static PENDING: Mutex<Option<u64>> = Mutex::new(None);

fn take(token: Option<u64>) -> bool {
    let mut p = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    match (*p, token) {
        (Some(cur), Some(t)) if cur != t => false,
        (Some(_), _) => {
            *p = None;
            true
        }
        (None, _) => false,
    }
}

/// Start waiting for the user's answer.
pub(crate) fn start() {
    let token = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(token);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(SECONDS));
        if take(Some(token)) {
            go_back("no answer in time");
        }
    });
}

fn go_back(why: &str) {
    let r = super::revert("display");
    super::log(&format!("DISPLAY refresh rate put back ({why}): {r:?}"));
}

/// Is a new refresh rate waiting for the user's answer?
pub fn pending() -> bool {
    PENDING.lock().map(|p| p.is_some()).unwrap_or(false)
}

/// The user's answer. Without "keep" the previous refresh rate comes back.
/// Does nothing if the time already ran out (it was put back then).
pub fn answer(keep: bool) {
    if take(None) && !keep {
        go_back("the user asked");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_side_acts() {
        *PENDING.lock().unwrap() = Some(7);
        assert!(!take(Some(8)), "an older timer must not act on a newer change");
        assert!(take(Some(7)));
        assert!(!take(None), "the answer after the timeout does nothing");
    }
}
