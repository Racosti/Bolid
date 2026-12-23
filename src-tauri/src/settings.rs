//! Bolid's own settings: %APPDATA%\Bolid\settings.json. Everything here is off
//! until the user switches it on.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// A program the user told Bolid to treat as a game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnGame {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Automatic mode: game optimization goes on and off with the game.
    pub auto_on: bool,
    /// Steps the user approved for automatic mode (ids from `boost::catalog`).
    pub auto_steps: Vec<String>,
    /// Ask GitHub about a new version when Bolid starts.
    pub check_updates: bool,
    /// Games added by hand.
    pub games: Vec<OwnGame>,
}

static CURRENT: Mutex<Option<Settings>> = Mutex::new(None);

fn file() -> std::path::PathBuf {
    crate::fixes::data_dir().join("settings.json")
}

/// A missing or damaged file means defaults: everything off.
fn parse(text: &str) -> Settings {
    serde_json::from_str(text).unwrap_or_default()
}

fn load() -> Settings {
    std::fs::read_to_string(file()).map(|s| parse(&s)).unwrap_or_default()
}

pub fn get() -> Settings {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(load).clone()
}

/// Change the settings and save them. Nothing changes if saving fails.
pub fn update(f: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    let mut cur = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    let mut new = cur.get_or_insert_with(load).clone();
    f(&mut new);
    let path = file();
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(&new).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    *cur = Some(new.clone());
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_off_by_default() {
        assert_eq!(parse("not json"), Settings::default());
        let s = parse(r#"{"auto_on":true,"future_field":1}"#);
        assert!(s.auto_on && s.auto_steps.is_empty() && !s.check_updates);
    }
}
