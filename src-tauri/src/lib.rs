mod checks;
mod fixes;
mod i18n;

use checks::CheckResult;
use fixes::Change;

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
    checks::run_all()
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            run_checks,
            system_language,
            apply_fix,
            revert_fix,
            revert_all,
            list_changes
        ])
        .run(tauri::generate_context!())
        .expect("error while running RigCheck");
}
