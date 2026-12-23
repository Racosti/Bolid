//! Automatic mode: game optimization goes on when a game starts and off when it
//! closes. Off until the user approves a list of steps; only those steps run,
//! none of them needs the admin prompt, and each is recorded like any other
//! change (`fixes/boost.rs`), so it can be undone by hand as well.
//!
//! While a session is active, %APPDATA%\\Bolid\\auto.json says so. If Bolid or
//! the PC goes down mid-game, the next start of Bolid finds it and puts the
//! settings back.

use crate::checks::game_priority::{game_name, running_games, Running};
use crate::fixes::{self, boost};
use crate::i18n::t;
use crate::sessions;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// Another game took over (a launcher started the real game): same session.
    Switched(String),
    Stopped,
}

#[derive(Debug, Default)]
pub struct Tracker {
    active: Option<String>,
    candidate: Option<String>,
    count: u32,
    missing: u32,
    /// Launchers that already handed over to the game. Closing the game brings
    /// them back to the front, which is not playing.
    left_behind: Vec<String>,
}

impl Tracker {
    /// `games`: running game processes; `foreground`: process of the window in front.
    /// Only the foreground starts a session, so tools that merely sit in a
    /// Steam folder in the background don't.
    pub fn step(&mut self, games: &[Running], foreground: Option<u32>) -> Event {
        let front = foreground.and_then(|pid| games.iter().find(|g| g.pid == pid)).map(|g| g.exe.clone());
        self.left_behind.retain(|l| games.iter().any(|g| g.exe == *l));
        let front = front.filter(|f| !self.left_behind.contains(f));
        // How long the same game has been in front.
        if front.is_none() || front != self.candidate {
            self.count = 0;
        }
        self.candidate = front;
        if self.candidate.is_some() {
            self.count += 1;
        }

        let Some(active) = &self.active else {
            return match &self.candidate {
                Some(game) if self.count >= SEEN => {
                    self.active = Some(game.clone());
                    self.missing = 0;
                    Event::Started(game.clone())
                }
                _ => Event::None,
            };
        };
        let running = games.iter().any(|g| g.exe == *active);
        match &self.candidate {
            // The launcher may be gone already, or stay open behind the game.
            Some(next) if next != active && (!running || self.count >= SEEN) => {
                if running {
                    self.left_behind.push(active.clone());
                }
                self.active = Some(next.clone());
                self.missing = 0;
                Event::Switched(next.clone())
            }
            _ if running => {
                self.missing = 0;
                Event::None
            }
            _ => {
                self.missing += 1;
                if self.missing < GONE {
                    return Event::None;
                }
                *self = Tracker { left_behind: std::mem::take(&mut self.left_behind), ..Default::default() };
                Event::Stopped
            }
        }
    }

    /// Is the current game running right now?
    fn present(&self) -> bool {
        self.active.is_some() && self.missing == 0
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
    /// Steps the user undid by hand meanwhile: not taken again in this session.
    #[serde(default)]
    pub declined: Vec<String>,
}

/// Held while optimization is switched on or off, by hand or automatically,
/// so the two never run at the same time.
static SWITCH: Mutex<()> = Mutex::new(());

/// Automatic mode was switched off, so the watcher forgets the current game and
/// notices it again if the mode comes back on.
static FORGET: AtomicBool = AtomicBool::new(false);

/// What went wrong in the last session, shown on the Settings page.
static LAST_ERRORS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn file() -> std::path::PathBuf {
    fixes::data_dir().join("auto.json")
}

pub fn session() -> Option<Session> {
    let bytes = std::fs::read(file()).ok()?;
    // A damaged marker still means that a session was not cleaned up. Which game
    // it was is unknown, so it is ended, not resumed.
    Some(serde_json::from_slice(&bytes).unwrap_or(Session { game: String::new(), since: 0, declined: vec![] }))
}

fn mark(s: &Session) -> Result<(), String> {
    std::fs::create_dir_all(fixes::data_dir()).map_err(|e| e.to_string())?;
    let text = serde_json::to_string(s).map_err(|e| e.to_string())?;
    fixes::write_file(&file(), &text)
}

fn unmark() {
    let _ = std::fs::remove_file(file());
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

fn start(game: &str, switched: bool) {
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    // Read under the lock: the user may have switched automatic mode off
    // while this waited.
    let settings = crate::settings::get();
    if !settings.auto_on {
        return;
    }
    let current = session();
    match &current {
        // Switched on by hand: the user also switches it off.
        None if boost_active() => return,
        // The session was ended by hand: another process of the same game
        // is no reason to start it again.
        None if switched => return,
        _ => {}
    }
    // Written first, so a crash half-way still gets cleaned up.
    let (since, declined) = current.map_or_else(|| (fixes::now(), vec![]), |s| (s.since, s.declined));
    let steps: Vec<String> = settings.auto_steps.into_iter().filter(|s| !declined.contains(s)).collect();
    if let Err(e) = mark(&Session { game: game.to_string(), since, declined }) {
        return set_errors(vec![e]);
    }
    fixes::log(&format!("AUTO on: {game}"));
    let mut errors = vec![];
    // The launcher may have got the priority meant for the game.
    if switched && fixes::list().is_ok_and(|c| c.iter().any(|c| c.boost && c.check_id == "game_priority")) {
        errors.extend(fixes::revert("game_priority").err());
    }
    errors.extend(boost::on_auto(&steps));
    sessions::note_changes();
    set_errors(errors);
}

/// End the session: undo what it changed. Does nothing without one.
fn stop(relaunch: bool) {
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    if session().is_none() {
        return;
    }
    // Whatever was switched on by hand meanwhile goes off with the rest.
    sessions::note_changes();
    let result = boost::off_auto(relaunch);
    sessions::settle();
    sessions::recheck();
    match result {
        Ok(()) => {
            unmark();
            set_errors(vec![]);
            fixes::log("AUTO off: everything put back");
        }
        // The marker stays, so the next start of Bolid tries again.
        Err(e) => set_errors(vec![e]),
    }
}

/// Bolid is closing: don't leave the game settings behind. While Windows is
/// shutting down no program is started again.
pub fn finish() {
    stop(!shutting_down());
    sessions::finish(sessions::End::Quit);
}

/// "Try again" on a report that says something did not go back.
pub fn retry() -> Result<(), String> {
    if sessions::playing() {
        return Err(t("Teraz działa gra. Bolid spróbuje ponownie, gdy ją zamkniesz.", "A game is running now. Bolid tries again when you close it."));
    }
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    // Without a session it was already undone from the list of changes, and
    // only the report is out of date.
    let result = if session().is_some() { boost::off_auto(true) } else { Ok(()) };
    if result.is_ok() {
        unmark();
        set_errors(vec![]);
    }
    sessions::recheck();
    result
}

/// The switch on the main page.
pub fn manual_on(ids: &[String]) -> Result<(), String> {
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    // Everything the session did was undone by hand, so it is over; what is
    // switched on now is the user's own choice and stays after the game.
    if !boost_active() {
        unmark();
    }
    boost::on(ids)
}

pub fn manual_off() -> Result<(), String> {
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    boost::off()?;
    sessions::undone_by_hand(None);
    sessions::recheck();
    unmark();
    set_errors(vec![]);
    Ok(())
}

/// "Undo" on the list of changes. In a session the step is not taken again.
pub fn undo(id: &str) -> Result<(), String> {
    fixes::revert(id)?;
    sessions::undone_by_hand(Some(id));
    sessions::recheck();
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut s) = session() {
        s.declined.push(id.to_string());
        mark(&s)?;
    }
    Ok(())
}

/// "Undo all" on the list of changes also ends the session.
pub fn undo_all() -> Result<(), String> {
    fixes::revert_all()?;
    sessions::undone_by_hand(None);
    sessions::recheck();
    let _lock = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    if !boost_active() {
        unmark();
    }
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
        set_errors(vec![]);
        stop(true);
        sessions::finish(sessions::End::Quit);
        FORGET.store(true, Ordering::Relaxed);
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
        // Everything undone by hand, nothing needed, or the game is over and
        // an undo failed: not "playing".
        game: session().filter(|_| boost_active() && sessions::playing()).map(|s| s.game),
        errors: LAST_ERRORS.lock().unwrap_or_else(|p| p.into_inner()).clone(),
    }
}

/* ---------- Watcher ---------- */

/// Watch for games until Bolid closes. `changed` runs after every switch.
pub fn watch(changed: impl Fn() + Clone + Send + 'static) {
    let Ok(mut sys) = sysinfo::System::new() else {
        return;
    };
    let mut tracker = Tracker::default();
    if let Some(s) = session() {
        // Left over from last time (crash, power cut, restart). It goes on only
        // if the same game never stopped; after a new sign-in the settings go
        // back first and the game starts a fresh session.
        let same_login = s.since > signed_in_at();
        let running = running_games(&mut sys).iter().any(|g| g.exe == s.game);
        let resume = crate::settings::get().auto_on && same_login && running;
        if resume {
            sessions::recover(true);
            tracker.resume(s.game);
        } else {
            // Read before undoing, so the report gets the outcome of each step.
            sessions::recover(true);
            stop(same_login);
            sessions::finish(sessions::End::Lost);
            changed();
        }
    } else {
        sessions::recover(false);
    }
    // A sudden restart is in the Windows log only now.
    sessions::check_crash(changed.clone());
    let mut last_sample = None;
    loop {
        std::thread::sleep(POLL);
        if FORGET.swap(false, Ordering::Relaxed) {
            tracker = Tracker::default();
        }
        if !crate::settings::get().auto_on {
            continue;
        }
        let games = running_games(&mut sys);
        let name = |exe: &str| games.iter().find(|g| g.exe == exe).map_or(exe.to_string(), |g| game_name(&g.path));
        match tracker.step(&games, foreground_pid()) {
            Event::Started(game) => {
                sessions::begin(&name(&game), &game);
                last_sample = None;
                start(&game, false);
            }
            Event::Switched(game) => {
                sessions::switched(&name(&game), &game);
                start(&game, true);
            }
            Event::Stopped => {
                stop(true);
                sessions::finish(sessions::End::Closed);
                sessions::check_crash(changed.clone());
            }
            Event::None => {
                sessions::tick(tracker.present(), &mut last_sample);
                continue;
            }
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
fn shutting_down() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};
    // SAFETY: plain query.
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

#[cfg(not(windows))]
fn shutting_down() -> bool {
    false
}

#[cfg(windows)]
pub(crate) fn foreground_pid() -> Option<u32> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0;
    // SAFETY: plain queries; a null window gives pid 0.
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    }
    (pid != 0).then_some(pid)
}

#[cfg(not(windows))]
pub(crate) fn foreground_pid() -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(list: &[(u32, &str)]) -> Vec<Running> {
        list.iter().map(|(p, n)| Running { pid: *p, exe: n.to_string(), path: String::new() }).collect()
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
        assert_eq!(t.step(&g(&[(2, "game.exe")]), Some(2)), Event::Switched("game.exe".into()));
        assert_eq!(t.step(&g(&[(2, "game.exe")]), Some(9)), Event::None);
    }

    #[test]
    fn launcher_left_open_does_not_keep_the_session() {
        let mut t = Tracker::default();
        let both = g(&[(1, "lobby.exe"), (2, "game.exe")]);
        t.step(&both, Some(1));
        assert_eq!(t.step(&both, Some(1)), Event::Started("lobby.exe".into()));
        assert_eq!(t.step(&both, Some(2)), Event::None);
        assert_eq!(t.step(&both, Some(2)), Event::Switched("game.exe".into()));
        let lobby = g(&[(1, "lobby.exe")]);
        // Windows brings the launcher back to the front when the game closes.
        assert_eq!(t.step(&lobby, Some(1)), Event::None);
        assert_eq!(t.step(&lobby, Some(1)), Event::None);
        assert_eq!(t.step(&lobby, Some(1)), Event::Stopped);
        for _ in 0..5 {
            assert_eq!(t.step(&lobby, Some(1)), Event::None);
        }
        // The next match does.
        t.step(&both, Some(2));
        assert_eq!(t.step(&both, Some(2)), Event::Started("game.exe".into()));
    }
}
