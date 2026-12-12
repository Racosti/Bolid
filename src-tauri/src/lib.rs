mod checks;
mod i18n;

use checks::CheckResult;

/// Language of the Windows UI: "pl" or "en".
#[tauri::command]
fn system_language() -> &'static str {
    i18n::system_language()
}

/// Runs every check and returns the results to the UI.
/// This version is read-only: nothing on the system is changed.
#[tauri::command]
fn run_checks(lang: String) -> Vec<CheckResult> {
    i18n::set_language(&lang);
    checks::run_all()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![run_checks, system_language])
        .run(tauri::generate_context!())
        .expect("error while running RigCheck");
}
