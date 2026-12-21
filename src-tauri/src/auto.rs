//! Automatic mode: game optimization goes on when a game starts and off when it
//! closes. Off until the user approves a list of steps; only those steps run,
//! none of them needs the admin prompt, and each is recorded like any other
//! change (`fixes/boost.rs`), so it can be undone by hand as well.
//!
//! While a session is active, %APPDATA%\\Bolid\\auto.json says so. If Bolid or
//! the PC goes down mid-game, the next start of Bolid finds it and puts the
//! settings back.

use crate::fixes::{self, boost};
use crate::i18n::t;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

const POLL: std::time::Duration = std::time::Duration::from_secs(5);
/// Polls in a row a game must be in the foreground before it counts. Skips
/// launchers and first-run installers that only flash by.
const SEEN: u32 = 2;
/// Polls without the game before it counts as closed (games restart themselves).
const GONE: u32 = 3;

/* ---------- Which game is being played (pure, tested) ---------- */

#[derive(Debug, PartialEq)]
pub enum Event {
    None,
    Started(String),
    Stopped,
}

#[derive(Debug, Default)]
pub struct Tracker {
    active: Option<String>,
    candidate: Option<String>,
    count: u32,
}

impl Tracker {
    /// `games`: running game processes; `foreground`: process of the window in front.
    /// Only the foreground starts a session, so tools that merely sit in a
    /// Steam folder in the background don't.
    pub fn step(&mut self, games: &[(u32, String)], foreground: Option<u32>) -> Event {
        let front = foreground.and_then(|pid| games.iter().find(|g| g.0 == pid)).map(|g| g.1.clone());
        if let Some(active) = &self.active {
            if games.iter().any(|g| g.1 == *active) {
                self.count = 0;
                return Event::None;
            }
            // A launcher stub handed over to the real game: same session goes on.
            if let Some(next) = front {
                self.active = Some(next.clone());
                self.count = 0;
                return Event::Started(next);
            }
            self.count += 1;
            if self.count >= GONE {
                *self = Tracker::default();
                return Event::Stopped;
            }
            return Event::None;
        }
        if front.is_none() || front != self.candidate {
            self.count = 0;
        }
        self.candidate = front;
        if let Some(game) = &self.candidate {
            self.count += 1;
            if self.count >= SEEN {
                let game = game.clone();
                *self = Tracker { active: Some(game.clone()), ..Default::default() };
                return Event::Started(game);
            }
        }
        Event::None
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    fn resume(&mut self, game: String) {
        *self = Tracker { active: Some(game), ..Default::default() };
    }
}

/* ---------- Session ---------- */

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Session {
    pub game: String,
    pub since: u64,
}

/// Held while optimization is switched on or off, by hand or automatically,
/// so the two never run at the same time.
static SWITCH: Mutex<()> = Mutex::new(());

/// What went wrong in the last session, shown on the Settings page.
static LAST_ERRORS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn file() -> std::path::PathBuf {
    fixes::data_dir().join("auto.json")
}

pub fn session() -> Option<Session> {
    serde_json::from_str(&std::fs::read_to_string(file()).ok()?).ok()
}

fn mark(s: &Session) -> Result<(), String> {
    std::fs::create_dir_all(fixes::data_dir()).map_err(|e| e.to_string())?;
    let text = serde_json::to_string(s).map_err(|e| e.to_string())?;
    std::fs::write(file(), text).map_err(|e| e.to_string())
}

fn set_errors(e: Vec<String>) {
    for line in &e {
        fixes::log(&format!("AUTO problem: {line}"));
    }
    *LAST_ERRORS.lock().unwrap_or_else(|p| p.into_inner()) = e;
}

fn boost_active() -> bool {
    fixes::list().is_ok_and(|c| c.iter().any(|c| c.boost))
}

fn start(game: &str) {
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    // Read under the lock: the user may have switched automatic mode off
    // while this waited.
    let settings = crate::settings::get();
    if !settings.auto_on {
        return;
    }
    // Switched on by hand: the user also switches it off.
    if session().is_none() && boost_active() {
        return;
    }
    // Written first, so a crash half-way still gets cleaned up.
    let s = session().unwrap_or(Session { game: game.to_string(), since: fixes::now() });
    if let Err(e) = mark(&Session { game: game.to_string(), ..s }) {
        return set_errors(vec![e]);
    }
    fixes::log(&format!("AUTO on: {game}"));
    set_errors(boost::on_auto(&settings.auto_steps));
}

/// End the session: undo what it changed. Does nothing without one.
fn stop(relaunch: bool) {
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    if session().is_none() {
        return;
    }
    match boost::off_with(relaunch) {
        Ok(()) => {
            let _ = std::fs::remove_file(file());
            fixes::log("AUTO off: everything put back");
        }
        // The marker stays, so the next start of Bolid tries again.
        Err(e) => set_errors(vec![e]),
    }
}

/// Bolid is closing: don't leave the game settings behind.
pub fn finish() {
    stop(true);
}

/// The switch on the main page.
pub fn manual_on(ids: &[String]) -> Result<(), String> {
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    boost::on(ids)
}

pub fn manual_off() -> Result<(), String> {
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    boost::off()?;
    let _ = std::fs::remove_file(file());
    Ok(())
}

/// Save the user's choice. Switching off also ends a running session.
pub fn configure(on: bool, steps: Vec<String>) -> Result<(), String> {
    let known = boost::catalog();
    let steps: Vec<String> = known.iter().filter(|k| steps.iter().any(|s| s == k.id)).map(|k| k.id.to_string()).collect();
    if on && steps.is_empty() {
        return Err(t("Zaznacz przynajmniej jeden krok.", "Tick at least one step."));
    }
    crate::settings::update(|s| {
        s.auto_on = on;
        s.auto_steps = steps;
    })?;
    if !on {
        stop(true);
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct Step {
    #[serde(flatten)]
    pub step: boost::AutoStep,
    pub picked: bool,
}

#[derive(Debug, Serialize)]
pub struct State {
    pub on: bool,
    pub steps: Vec<Step>,
    pub game: Option<String>,
    pub errors: Vec<String>,
}

pub fn state() -> State {
    let s = crate::settings::get();
    State {
        on: s.auto_on,
        steps: boost::catalog()
            .into_iter()
            .map(|step| Step {
                // Never configured: suggest the usual choice.
                picked: if s.auto_steps.is_empty() { step.default_on } else { s.auto_steps.iter().any(|x| x == step.id) },
                step,
            })
            .collect(),
        game: session().map(|s| s.game),
        errors: LAST_ERRORS.lock().unwrap_or_else(|p| p.into_inner()).clone(),
    }
}

/* ---------- Watcher ---------- */

/// Watch for games until Bolid closes. `changed` runs after every switch.
pub fn watch(changed: impl Fn()) {
    use crate::checks::game_priority::running_games;
    let Ok(mut sys) = sysinfo::System::new() else {
        return;
    };
    let mut tracker = Tracker::default();
    if let Some(s) = session() {
        // Left over from last time (crash, power cut, restart).
        let games = running_games(&mut sys);
        if games.iter().any(|g| g.1 == s.game) {
            tracker.resume(s.game);
        } else {
            stop(s.since > signed_in_at());
            changed();
        }
    }
    loop {
        std::thread::sleep(POLL);
        if !crate::settings::get().auto_on {
            if tracker.is_active() {
                tracker = Tracker::default();
            }
            continue;
        }
        match tracker.step(&running_games(&mut sys), foreground_pid()) {
            Event::Started(game) => start(&game),
            Event::Stopped => stop(true),
            Event::None => continue,
        }
        changed();
    }
}

/// When the user last signed in, judged by the oldest Explorer process. Boot
/// time won't do: with Fast Startup it survives a shutdown.
fn signed_in_at() -> u64 {
    use sysinfo::{ProcessesToUpdate, System};
    let Ok(mut sys) = System::new() else {
        return u64::MAX;
    };
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .filter(|p| p.name().eq_ignore_ascii_case("explorer.exe"))
        .map(|p| p.start_time())
        .min()
        .unwrap_or(u64::MAX)
}

#[cfg(windows)]
fn foreground_pid() -> Option<u32> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0;
    // SAFETY: plain queries; a null window gives pid 0.
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    }
    (pid != 0).then_some(pid)
}

#[cfg(not(windows))]
fn foreground_pid() -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(list: &[(u32, &str)]) -> Vec<(u32, String)> {
        list.iter().map(|(p, n)| (*p, n.to_string())).collect()
    }

    #[test]
    fn starts_after_two_polls_in_front_and_stops_after_three_without() {
        let mut t = Tracker::default();
        let cs = g(&[(7, "cs2.exe")]);
        assert_eq!(t.step(&cs, Some(1)), Event::None, "running in the background is not playing");
        assert_eq!(t.step(&cs, Some(7)), Event::None);
        assert_eq!(t.step(&cs, Some(7)), Event::Started("cs2.exe".into()));
        // Alt-tab keeps the session.
        for _ in 0..10 {
            assert_eq!(t.step(&cs, Some(1)), Event::None);
        }
        assert_eq!(t.step(&[], None), Event::None);
        assert_eq!(t.step(&[], None), Event::None);
        assert_eq!(t.step(&cs, Some(7)), Event::None, "a quick restart is the same session");
        assert_eq!(t.step(&[], None), Event::None);
        assert_eq!(t.step(&[], None), Event::None);
        assert_eq!(t.step(&[], None), Event::Stopped);
        assert_eq!(t.step(&[], None), Event::None, "stops only once");
    }

    #[test]
    fn polls_must_be_in_a_row() {
        let mut t = Tracker::default();
        let cs = g(&[(7, "cs2.exe")]);
        for _ in 0..5 {
            assert_eq!(t.step(&cs, Some(7)), Event::None);
            assert_eq!(t.step(&cs, Some(1)), Event::None);
        }
    }

    #[test]
    fn stub_hands_over_to_the_real_game() {
        let mut t = Tracker::default();
        let stub = g(&[(1, "start.exe")]);
        t.step(&stub, Some(1));
        assert_eq!(t.step(&stub, Some(1)), Event::Started("start.exe".into()));
        assert_eq!(t.step(&g(&[(2, "game.exe")]), Some(2)), Event::Started("game.exe".into()));
        assert_eq!(t.step(&g(&[(2, "game.exe")]), Some(9)), Event::None);
    }
}
