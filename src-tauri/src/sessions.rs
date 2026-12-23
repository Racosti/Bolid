//! After-game reports: how long the game ran, how hot and how full the graphics
//! card got, whether Windows logged a crash, and what automatic mode changed
//! and really put back. Only reads, only while automatic mode is on, and only
//! on this PC: %APPDATA%\Bolid\sessions.json (the last 60 games).
//!
//! No FPS here: Windows gives frame data only to administrators, and a prompt
//! over every game would be worse than no number.
//!
//! The game being played is kept in play.json, so a crash of the PC or of
//! Bolid still leaves a report.

use crate::crashes;
use crate::fixes::{self, Change, Outcome};
use crate::hw::HwStats;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// Reports kept.
const KEEP: usize = 60;
/// Seconds between hardware readings. NVIDIA's temperature needs a small
/// program started each time, so not too often during a game.
const SAMPLE: u64 = 30;
/// The longest gap that still counts as playing. A longer one means the PC slept.
const GAP: u64 = 60;
/// Games shorter than this are not worth a report (a crash still is).
const SHORT: u64 = 60;

/// Highest readings during the game. None = could not be read.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Peaks {
    pub gpu_temp: Option<f32>,
    pub vram_gb: Option<f32>,
    pub vram_total_gb: Option<f32>,
    /// Seconds with the card's memory at least 95% full.
    pub vram_full_secs: u64,
    pub ram_pct: Option<f32>,
}

impl Peaks {
    fn add(&mut self, s: &HwStats, secs: u64) {
        let max = |a: &mut Option<f32>, b: Option<f32>| {
            if let Some(b) = b.filter(|b| b.is_finite() && *b > 0.0) {
                *a = Some(a.map_or(b, |a| a.max(b)));
            }
        };
        max(&mut self.gpu_temp, s.gpu_temp);
        max(&mut self.ram_pct, Some(s.ram_pct));
        // Only the card's own memory can run out in this sense.
        if let (Some(used), Some(total)) = (s.vram_used_gb, s.vram_total_gb) {
            max(&mut self.vram_gb, Some(used));
            self.vram_total_gb = Some(total);
            if used >= total * 0.95 {
                self.vram_full_secs += secs;
            }
        }
    }
}

/// One thing automatic mode did for the game.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Step {
    pub change: Change,
    /// None while the game runs.
    pub outcome: Option<Outcome>,
    /// Apps that did not start again.
    #[serde(default)]
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Crash {
    pub time: i64,
    pub kind: crashes::Kind,
    pub title: String,
    pub detail: String,
}

/// How the report ended.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// The game closed.
    Closed,
    /// Bolid was closed or automatic mode switched off during the game.
    Quit,
    /// The PC or Bolid went down during the game.
    Lost,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Report {
    /// Name for people.
    pub name: String,
    /// Exe in lower case, to match crashes.
    pub exe: String,
    pub start: u64,
    /// Last time the game was seen running.
    pub last_seen: u64,
    /// Seconds played, without the time the PC slept.
    pub played: u64,
    pub end: End,
    #[serde(default)]
    pub peaks: Peaks,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub crash: Option<Crash>,
    /// Was the Windows log read? Without it "no crash" would be a guess.
    #[serde(default)]
    pub log_read: bool,
    /// Too short to show. Kept only until the Windows log says whether the game
    /// crashed.
    #[serde(default)]
    pub pending: bool,
}

impl Report {
    fn new(name: &str, exe: &str, now: u64) -> Self {
        Report {
            name: name.into(),
            exe: exe.into(),
            start: now,
            last_seen: now,
            played: 0,
            end: End::Lost,
            peaks: Peaks::default(),
            steps: vec![],
            crash: None,
            log_read: false,
            pending: false,
        }
    }

    fn seen(&mut self, now: u64) {
        self.played += now.saturating_sub(self.last_seen).min(GAP);
        self.last_seen = now;
    }

    /// Changes made for the game. A step taken again (the launcher handed over
    /// to the game) replaces the earlier one.
    fn note(&mut self, changes: Vec<Change>) {
        for change in changes {
            let step = Step { change, outcome: None, apps: vec![] };
            match self.steps.iter_mut().find(|s| s.change.check_id == step.change.check_id) {
                Some(s) if s.change != step.change => *s = step,
                Some(_) => {}
                None => self.steps.push(step),
            }
        }
    }

    fn by_hand(&mut self, id: Option<&str>) {
        for s in self.steps.iter_mut().filter(|s| s.outcome.is_none() && id.is_none_or(|i| i == s.change.check_id)) {
            s.outcome = Some(Outcome::ByHand);
        }
    }

    fn settle(&mut self, outcome: impl Fn(&Change) -> Outcome) {
        for s in self.steps.iter_mut().filter(|s| matches!(s.outcome, None | Some(Outcome::Failed))) {
            s.outcome = Some(outcome(&s.change));
            s.apps = if s.outcome == Some(Outcome::Closed) { fixes::not_restarted(&s.change) } else { vec![] };
        }
    }

    fn failed(&self) -> bool {
        self.steps.iter().any(|s| s.outcome == Some(Outcome::Failed))
    }

    fn worth_keeping(&self) -> bool {
        self.played >= SHORT || self.crash.is_some() || self.failed()
    }
}

/// The game being played.
static PLAY: Mutex<Option<Report>> = Mutex::new(None);
/// Guards sessions.json.
static FILE: Mutex<()> = Mutex::new(());

fn play_file() -> std::path::PathBuf {
    fixes::data_dir().join("play.json")
}

fn list_file() -> std::path::PathBuf {
    fixes::data_dir().join("sessions.json")
}

fn write<T: Serialize>(path: &std::path::Path, v: &T) -> Result<(), String> {
    std::fs::create_dir_all(fixes::data_dir()).map_err(|e| e.to_string())?;
    fixes::write_file(path, &serde_json::to_string_pretty(v).map_err(|e| e.to_string())?)
}

/// Do something with the current game and save it. Nothing without one.
fn with_play(f: impl FnOnce(&mut Report)) {
    let mut play = PLAY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = play.as_mut() {
        f(p);
        let _ = write(&play_file(), p);
    }
}

pub fn begin(name: &str, exe: &str) {
    *PLAY.lock().unwrap_or_else(|e| e.into_inner()) = Some(Report::new(name, exe, fixes::now()));
    with_play(|_| {});
}

/// The launcher handed over to the game: same report, the game's name.
pub fn switched(name: &str, exe: &str) {
    with_play(|p| {
        p.name = name.into();
        p.exe = exe.into();
        // That was the launcher's priority; the game's own is noted if it is set.
        p.steps.retain(|s| s.change.check_id != "game_priority");
    });
}

/// The game is still running. Reads the hardware every `SAMPLE` seconds.
pub fn tick(running: bool, last_sample: &mut Option<std::time::Instant>) {
    if !running {
        return;
    }
    let mut playing = false;
    if let Some(p) = PLAY.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        p.seen(fixes::now());
        playing = true;
    }
    let Some(since) = last_sample.map(|t| t.elapsed().as_secs()).filter(|_| playing) else {
        *last_sample = Some(std::time::Instant::now());
        return;
    };
    if since < SAMPLE {
        return;
    }
    *last_sample = Some(std::time::Instant::now());
    let stats = crate::hw::stats_within(std::time::Duration::from_secs(3));
    with_play(|p| {
        if let Some(s) = &stats {
            p.peaks.add(s, since.min(GAP));
        }
    });
}

/// Automatic mode changed something for the current game.
pub fn note_changes() {
    let changes = fixes::boost_changes();
    with_play(|p| p.note(changes));
}

/// The user undid one step (or all of them) during the game.
pub fn undone_by_hand(id: Option<&str>) {
    with_play(|p| p.by_hand(id));
}

/// Read back every step after optimization was switched off.
pub fn settle() {
    with_play(|p| p.settle(fixes::outcome));
}

/// Is a game being watched right now?
pub fn playing() -> bool {
    PLAY.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// The game is over (or Bolid stops watching it): save the report.
pub fn finish(end: End) {
    let mut play = PLAY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut p) = play.take() {
        p.end = end;
        p.settle(fixes::outcome);
        save(p);
    }
    let _ = std::fs::remove_file(play_file());
}

fn save(mut p: Report) {
    p.pending = !p.worth_keeping();
    let saved = update(|all| {
        all.retain(|r| !r.pending);
        all.push(p);
    });
    if let Err(e) = saved {
        fixes::log(&format!("SESSION not saved: {e}"));
    }
}

/// The report of a game that was running when Bolid or the PC went down.
/// `resume`: the same game still runs, so the report goes on.
pub fn recover(resume: bool) {
    let Some(p) = std::fs::read_to_string(play_file()).ok().and_then(|s| serde_json::from_str::<Report>(&s).ok()) else {
        let _ = std::fs::remove_file(play_file());
        return;
    };
    *PLAY.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
    if !resume {
        finish(End::Lost);
    }
}

/// An error means the file can't be opened right now, so it must not be replaced.
fn load() -> Result<Vec<Report>, String> {
    match std::fs::read(list_file()) {
        Ok(b) => match serde_json::from_slice(&b) {
            Ok(all) => Ok(all),
            Err(_) => fixes::set_aside(&fixes::data_dir(), "sessions.json").map(|_| vec![]),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}

fn update(f: impl FnOnce(&mut Vec<Report>)) -> Result<(), String> {
    let _guard = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = load()?;
    f(&mut all);
    let skip = all.len().saturating_sub(KEEP);
    all.drain(..skip);
    write(&list_file(), &all)
}

/// Saved reports, newest first.
pub fn list() -> Vec<Report> {
    let _guard = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = load().unwrap_or_default();
    all.retain(|r| !r.pending);
    all.reverse();
    all
}

pub fn clear() -> Result<(), String> {
    update(Vec::clear)
}

/// Look in the Windows log for a crash during the last game. It takes a few
/// seconds, so it runs on its own thread after the report is already on the
/// screen, and calls `changed` when it is done.
pub fn check_crash(changed: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        find_crash();
        changed();
    });
}

fn find_crash() {
    let last = {
        let _guard = FILE.lock().unwrap_or_else(|e| e.into_inner());
        load().ok().and_then(|mut all| all.pop())
    };
    let Some(r) = last.filter(|r| !r.log_read) else {
        return;
    };
    // After a sudden restart Windows logs the crash when it starts again. More
    // than a day later it is about something else.
    let to = r.last_seen + if r.end == End::Lost { 86_400 } else { 60 };
    let Ok(events) = crashes::read_log(r.start) else {
        return;
    };
    let found = crashes::during(&events, &r.exe, r.start, to);
    let _ = update(|all| {
        if let Some(x) = all.iter_mut().find(|x| x.start == r.start) {
            x.log_read = true;
            x.crash = found.map(|c| Crash { time: c.time, kind: c.kind, title: c.title, detail: c.detail });
            x.pending = !x.worth_keeping();
        }
        all.retain(|x| !(x.pending && x.log_read));
    });
}

/// After another undo: update every report that still says something failed.
pub fn recheck() {
    if !list().iter().any(Report::failed) {
        return;
    }
    let _ = update(|all| {
        for r in all.iter_mut().filter(|r| r.failed()) {
            r.settle(fixes::outcome);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixes::Undo;

    fn change(id: &str, before: &str) -> Change {
        Change {
            check_id: id.into(),
            title: id.into(),
            before: before.into(),
            after: String::new(),
            applied_at: 1,
            boost: true,
            undo: vec![Undo::PowerPlan { guid: "abc".into() }],
        }
    }

    #[test]
    fn time_asleep_is_not_playing() {
        let mut r = Report::new("Gra", "gra.exe", 1000);
        for t in (1005..=1300).step_by(5) {
            r.seen(t);
        }
        assert_eq!(r.played, 300);
        r.seen(1300 + 8 * 3600);
        assert_eq!(r.played, 300 + GAP);
        assert!(r.worth_keeping());
        assert!(!Report::new("Gra", "gra.exe", 0).worth_keeping());
    }

    #[test]
    fn peaks_ignore_missing_readings() {
        let mut p = Peaks::default();
        p.add(&HwStats { vram_used_gb: Some(6.0), ..Default::default() }, 30);
        assert_eq!(p, Peaks::default(), "integrated graphics and missing sensors stay empty");
        let s = |temp, used| HwStats { gpu_temp: Some(temp), vram_used_gb: Some(used), vram_total_gb: Some(8.0), ram_pct: 50.0, ..Default::default() };
        p.add(&s(70.0, 6.0), 30);
        p.add(&s(83.0, 7.7), 30);
        p.add(&s(65.0, 7.9), 30);
        assert_eq!((p.gpu_temp, p.vram_gb, p.vram_full_secs), (Some(83.0), Some(7.9), 60));
    }

    #[test]
    fn steps_follow_what_really_happened() {
        let mut r = Report::new("Gra", "gra.exe", 0);
        r.note(vec![change("power_plan", "a"), change("game_priority", "launcher"), change("game_mode", "off")]);
        r.note(vec![change("power_plan", "a"), change("game_priority", "game")]);
        assert_eq!(r.steps.len(), 3);
        assert_eq!(r.steps[1].change.before, "game");
        r.by_hand(Some("game_mode"));
        r.settle(|c| if c.check_id == "power_plan" { Outcome::Failed } else { Outcome::Ended });
        let got = |r: &Report| r.steps.iter().map(|s| s.outcome.unwrap()).collect::<Vec<_>>();
        assert_eq!(got(&r), [Outcome::Failed, Outcome::Ended, Outcome::ByHand]);
        assert!(r.worth_keeping(), "a failed undo is always shown");
        // "Try again" only touches what failed.
        r.settle(|_| Outcome::Back);
        assert_eq!(got(&r), [Outcome::Back, Outcome::Ended, Outcome::ByHand]);
    }

    #[test]
    fn report_survives_a_round_trip() {
        let mut r = Report::new("Gra", "gra.exe", 5);
        r.note(vec![change("power_plan", "a")]);
        r.crash = Some(Crash { time: 1, kind: crashes::Kind::GpuReset, title: "t".into(), detail: "d".into() });
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Report>(&json).unwrap(), r);
        let short = r#"{"name":"a","exe":"a.exe","start":1,"last_seen":2,"played":1,"end":"closed"}"#;
        assert!(serde_json::from_str::<Report>(short).unwrap().steps.is_empty());
    }
}
