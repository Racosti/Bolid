mod checks;
mod fixes;
mod hw;
mod i18n;
mod nettest;

use checks::CheckResult;
use fixes::Change;
use tauri::Manager;

/// Language of the Windows UI: "pl" or "en".
#[tauri::command]
fn system_language() -> &'static str {
    i18n::system_language()
}

/// Runs every check. Checks only read the system.
///
/// Commands are `async` so they run off the UI thread: WMI needs its own COM
/// apartment and must not block the window.
#[tauri::command]
async fn run_checks(lang: String) -> Vec<CheckResult> {
    i18n::set_language(&lang);
    let results = checks::run_all();
    fixes::boost::remember(&results);
    results
}

/// Applies one fix after the user confirmed its preview. Saves the old value first.
#[tauri::command]
async fn apply_fix(id: String, lang: String) -> Result<Change, String> {
    i18n::set_language(&lang);
    fixes::apply(&id)
}

#[tauri::command]
async fn revert_fix(id: String, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    fixes::revert(&id)
}

#[tauri::command]
async fn revert_all(lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    fixes::revert_all()
}

/// Everything RigCheck has changed and not yet undone.
#[tauri::command]
async fn list_changes() -> Result<Vec<Change>, String> {
    fixes::list()
}

/// Ping, jitter and packet loss. Runs only when the user clicks the button.
#[tauri::command]
async fn network_test(lang: String) -> Result<nettest::NetTest, String> {
    i18n::set_language(&lang);
    nettest::run()
}

/// Is game optimization on, and what would switching it on do now.
#[tauri::command]
async fn boost_state(lang: String) -> Result<fixes::boost::BoostState, String> {
    i18n::set_language(&lang);
    fixes::boost::state()
}

/// Switch game optimization on, only with the steps the user left ticked.
#[tauri::command]
async fn boost_on(ids: Vec<String>, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    fixes::boost::on(&ids)
}

#[tauri::command]
async fn boost_off(lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    fixes::boost::off()
}

/// Live CPU/GPU/RAM readings for the widget.
#[tauri::command]
async fn hw_stats() -> hw::HwStats {
    hw::stats()
}

const WIDGET: &str = "widget";

fn widget_pos_file() -> std::path::PathBuf {
    std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("RigCheck")
        .join("widget.json")
}

/// Show or hide the small always-on-top hardware widget. Returns true if it is now open.
#[tauri::command]
async fn toggle_widget(app: tauri::AppHandle) -> Result<bool, String> {
    if let Some(w) = app.get_webview_window(WIDGET) {
        w.close().map_err(|e| e.to_string())?;
        return Ok(false);
    }
    let w = tauri::WebviewWindowBuilder::new(&app, WIDGET, tauri::WebviewUrl::App("widget.html".into()))
        .title("RigCheck")
        .inner_size(230.0, 150.0)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .build()
        .map_err(|e| e.to_string())?;
    // Put it back where the user left it last time.
    if let Some((x, y)) = std::fs::read_to_string(widget_pos_file())
        .ok()
        .and_then(|s| serde_json::from_str::<(i32, i32)>(&s).ok())
    {
        let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
    }
    Ok(true)
}

#[tauri::command]
async fn widget_open(app: tauri::AppHandle) -> bool {
    app.get_webview_window(WIDGET).is_some()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            run_checks,
            system_language,
            apply_fix,
            revert_fix,
            revert_all,
            list_changes,
            network_test,
            boost_state,
            boost_on,
            boost_off,
            hw_stats,
            toggle_widget,
            widget_open
        ])
        .on_window_event(|window, event| {
            // Closing the main window closes the widget too and quits.
            if let tauri::WindowEvent::Destroyed = event {
                if window.label() == "main" {
                    window.app_handle().exit(0);
                }
            }
            // Remember where the user put the widget.
            if let tauri::WindowEvent::Moved(p) = event {
                if window.label() == WIDGET {
                    let f = widget_pos_file();
                    if let Some(dir) = f.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = std::fs::write(f, format!("[{}, {}]", p.x, p.y));
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running RigCheck");
}
