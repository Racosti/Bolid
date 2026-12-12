mod checks;

use checks::CheckResult;

/// Runs every check and returns the results to the UI.
/// Version 0.1 is read-only: nothing on the system is changed.
#[tauri::command]
fn run_checks() -> Vec<CheckResult> {
    checks::run_all()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![run_checks])
        .run(tauri::generate_context!())
        .expect("error while running RigCheck");
}
