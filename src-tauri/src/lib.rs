mod auto;
mod autostart;
mod battery;
mod bottleneck;
mod checks;
mod cleaner;
mod cooling;
mod cpuinfo;
mod crashes;
mod disk;
mod fixes;
mod gameperf;
mod gamenet;
mod games;
mod hw;
mod i18n;
mod leftovers;
mod nettest;
mod parts;
mod pdh;
mod programs;
mod sessions;
mod settings;
mod shell;
mod specs;
mod update;
mod upgrade;

use checks::CheckResult;
use fixes::Change;
use tauri::{Emitter, Manager};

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

#[derive(serde::Serialize)]
struct FixAllReport {
    done: Vec<String>,
    errors: Vec<String>,
}

/// "Fix everything": apply the ticked fixes one after another.
#[tauri::command]
async fn apply_fixes(ids: Vec<String>, lang: String) -> FixAllReport {
    i18n::set_language(&lang);
    let (done, errors) = fixes::apply_many(&ids);
    FixAllReport { done, errors }
}

/// Is a new refresh rate waiting for "keep it?" (it goes back on its own after 15 s).
#[tauri::command]
async fn display_pending() -> bool {
    fixes::display_guard::pending()
}

/// The user's answer to "keep the new refresh rate?".
#[tauri::command]
async fn display_answer(keep: bool, lang: String) {
    i18n::set_language(&lang);
    fixes::display_guard::answer(keep)
}

#[tauri::command]
async fn revert_fix(id: String, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    auto::undo(&id)
}

#[tauri::command]
async fn revert_all(lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    auto::undo_all()
}

/// Everything Bolid has changed and not yet undone.
#[tauri::command]
async fn list_changes(lang: String) -> Result<Vec<Change>, String> {
    i18n::set_language(&lang);
    fixes::list()
}

/// Was the list of changes damaged, and was it restored?
#[tauri::command]
async fn changes_health() -> fixes::Health {
    fixes::health()
}

#[tauri::command]
async fn changes_notice_seen() {
    fixes::notice_seen()
}

/// Set the damaged files aside and start an empty list (after the user confirmed).
#[tauri::command]
async fn changes_start_over() -> Result<(), String> {
    fixes::start_over()
}

/// Reports of the games played in automatic mode, newest first.
#[tauri::command]
async fn sessions_list() -> Vec<sessions::Report> {
    sessions::list()
}

#[tauri::command]
async fn sessions_clear() -> Result<(), String> {
    sessions::clear()
}

/// Undo again what did not go back after the last game.
#[tauri::command]
async fn session_retry(lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    auto::retry()
}

/// Running programs the user can add as a game: (path, exe name).
#[tauri::command]
async fn game_candidates() -> Vec<(String, String)> {
    checks::game_priority::candidates()
}

#[tauri::command]
async fn game_add(path: String, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    games::add(&path)
}

#[tauri::command]
async fn game_forget(id: String) -> Result<(), String> {
    games::forget(&id)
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
    auto::manual_on(&ids)
}

#[tauri::command]
async fn boost_off(lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    auto::manual_off()
}

/// Live CPU/GPU/RAM readings for the widget.
#[tauri::command]
async fn hw_stats() -> hw::HwStats {
    hw::stats()
}

/// What the cleaner would free right now, per group. Only reads.
#[tauri::command]
async fn clean_scan(lang: String) -> Vec<cleaner::Target> {
    i18n::set_language(&lang);
    cleaner::scan()
}

/// Clean the groups the user ticked after seeing their sizes.
#[tauri::command]
async fn clean_run(ids: Vec<String>, lang: String) -> cleaner::Report {
    i18n::set_language(&lang);
    cleaner::clean(&ids)
}

#[tauri::command]
async fn startup_list(lang: String) -> Vec<autostart::Entry> {
    i18n::set_language(&lang);
    autostart::list()
}

/// Switch one startup entry on or off (recorded, undoable).
#[tauri::command]
async fn startup_set(id: String, enable: bool, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    autostart::set_enabled(&id, enable)
}

#[tauri::command]
async fn programs_list() -> Vec<programs::Program> {
    programs::list()
}

/// Start the program's own uninstaller.
#[tauri::command]
async fn program_uninstall(id: String, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    programs::uninstall(&id)
}

/// After an uninstall: folders and registry keys the program left behind.
#[tauri::command]
async fn leftovers_scan(id: String, lang: String) -> Result<Vec<leftovers::Item>, String> {
    i18n::set_language(&lang);
    leftovers::scan(&id)
}

/// Remove the leftovers the user ticked: folders to the Recycle Bin, keys with a backup.
#[tauri::command]
async fn leftovers_remove(id: String, items: Vec<String>, lang: String) -> Result<leftovers::Report, String> {
    i18n::set_language(&lang);
    leftovers::remove(&id, &items)
}

#[tauri::command]
async fn drives() -> Vec<disk::Drive> {
    disk::drives()
}

#[tauri::command]
async fn disk_usage() -> disk::Usage {
    disk::usage()
}

#[tauri::command]
async fn reveal(path: String, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    disk::reveal(&path)
}

/// Open a Windows settings page or tool from a fixed list.
#[tauri::command]
async fn open_windows(page: String, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    let (file, args) = shell::page_target(&page).ok_or_else(|| i18n::t("Nieznana strona.", "Unknown page."))?;
    shell::open(file, args)
}

/// Installed games (Steam, Epic, GOG), their drive and graphics card setting.
#[tauri::command]
async fn games_list(lang: String) -> games::Games {
    i18n::set_language(&lang);
    games::list()
}

/// Which exe would be set to the powerful graphics card, before and after.
#[tauri::command]
async fn game_gpu_preview(id: String, lang: String) -> Result<games::GpuPreview, String> {
    i18n::set_language(&lang);
    games::gpu_preview(&id)
}

/// Run the game on the powerful graphics card (recorded, undoable).
#[tauri::command]
async fn game_gpu_set(id: String, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    games::set_high_performance(&id)
}

/// Crashes, blue screens, sudden restarts and hardware errors from Windows' logs.
#[tauri::command]
async fn crashes_scan(lang: String) -> Result<crashes::Report, String> {
    i18n::set_language(&lang);
    crashes::scan()
}

/// Measure the running game: FPS (PresentMon, asks for admin) and throttling.
#[tauri::command]
async fn perf_measure(app: tauri::AppHandle, lang: String) -> Result<gameperf::Measurement, String> {
    i18n::set_language(&lang);
    let pm = app.path().resource_dir().ok().map(|d| d.join("bin").join("PresentMon.exe"));
    gameperf::measure(pm, |secs| {
        let _ = app.emit_to(MAIN, "perf-phase", secs);
    })
}

/// Graphics driver and Windows build now vs. the last measurement.
#[tauri::command]
async fn driver_watch(lang: String) -> gameperf::DriverWatch {
    i18n::set_language(&lang);
    gameperf::driver_watch()
}

#[tauri::command]
async fn perf_history() -> Vec<gameperf::Measurement> {
    gameperf::history()
}

/// Ping while the line is busy (bufferbloat). Uses up to ~500 MB, only on click.
#[tauri::command]
async fn network_loaded_test(lang: String) -> Result<nettest::LoadedTest, String> {
    i18n::set_language(&lang);
    nettest::run_loaded()
}

/// Which server the running game uses and where lag comes from (~70 s, asks for admin).
#[tauri::command]
async fn game_net_test(lang: String) -> Result<gamenet::GameNet, String> {
    i18n::set_language(&lang);
    gamenet::run()
}

/// Saved cooling tests and how the latest compares with the first.
#[tauri::command]
async fn cooling_report(lang: String) -> cooling::CoolingReport {
    i18n::set_language(&lang);
    cooling::report()
}

/// 90 s full CPU load to compare cooling over time. Only on click.
#[tauri::command]
async fn cooling_run(lang: String) -> Result<cooling::CoolingReport, String> {
    i18n::set_language(&lang);
    cooling::run()
}

/// Specs for the forum report.
#[tauri::command]
async fn specs() -> specs::Specs {
    specs::read()
}

/// The language the user sees. Also relabels the tray menu.
#[tauri::command]
async fn set_language(app: tauri::AppHandle, lang: String) {
    i18n::set_language(&lang);
    if let Some(m) = app.try_state::<TrayTexts>() {
        let _ = m.open.set_text(tray_open_text());
        let _ = m.quit.set_text(tray_quit_text());
    }
}

/// False when Bolid started hidden by the clock: the page then waits with its scans.
#[tauri::command]
async fn window_visible(app: tauri::AppHandle) -> bool {
    app.get_webview_window(MAIN).is_none_or(|w| w.is_visible().unwrap_or(true))
}

#[derive(serde::Serialize)]
struct SettingsState {
    version: &'static str,
    auto: auto::State,
    autorun: bool,
    check_updates: bool,
}

#[tauri::command]
async fn settings_state(lang: String) -> SettingsState {
    i18n::set_language(&lang);
    SettingsState {
        version: update::CURRENT,
        auto: auto::state(),
        autorun: autostart::own_enabled(),
        check_updates: settings::get().check_updates,
    }
}

/// Switch automatic mode on with the steps the user left ticked, or off.
#[tauri::command]
async fn auto_set(on: bool, steps: Vec<String>, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    auto::configure(on, steps)
}

/// Start Bolid with Windows, hidden by the clock (recorded, undoable).
#[tauri::command]
async fn autorun_set(on: bool, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    autostart::set_own(on)
}

#[tauri::command]
async fn check_updates_set(on: bool) -> Result<(), String> {
    settings::update(|s| s.check_updates = on).map(|_| ())
}

/// Ask GitHub for the latest version. On click, or at start if the user chose so.
#[tauri::command]
async fn update_check(lang: String) -> Result<update::Status, String> {
    i18n::set_language(&lang);
    update::check()
}

/// Download, verify and start the installer of the version the user agreed to.
#[tauri::command]
async fn update_install(app: tauri::AppHandle, version: String, lang: String) -> Result<(), String> {
    i18n::set_language(&lang);
    let installer = update::download(&version)?;
    // The installer closes Bolid, so the game settings go back first.
    auto::finish();
    update::start_installer(&installer)?;
    app.exit(0);
    Ok(())
}

/// Which part holds this PC back, from the saved game measurements.
#[tauri::command]
async fn upgrade_advice(lang: String) -> upgrade::Advice {
    i18n::set_language(&lang);
    upgrade::advise(&gameperf::history())
}

/// Bottleneck verdict and parts advice for this PC, or for a pair the user picked.
#[tauri::command]
async fn bottleneck_report(lang: String, res: Option<usize>, fast: bool, cpu: Option<String>, gpu: Option<String>) -> bottleneck::Report {
    i18n::set_language(&lang);
    bottleneck::report(&bottleneck::Options { res, fast, cpu, gpu })
}

/// Parts the user can pick to try another pair.
#[tauri::command]
async fn parts_catalog() -> bottleneck::Catalog {
    bottleneck::catalog()
}

const MAIN: &str = "main";
/// Start hidden by the clock (used by Bolid's own startup entry).
pub(crate) const TRAY_ARG: &str = "--tray";

/* ---------- Icon by the clock ---------- */

struct TrayTexts {
    open: tauri::menu::MenuItem<tauri::Wry>,
    quit: tauri::menu::MenuItem<tauri::Wry>,
}

fn tray_open_text() -> String {
    i18n::t("Otwórz Bolid", "Open Bolid")
}

fn tray_quit_text() -> String {
    i18n::t("Zakończ", "Quit")
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = app.emit_to(MAIN, "window-shown", ());
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let open = MenuItem::with_id(app, "open", tray_open_text(), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", tray_quit_text(), true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id("bolid")
        .tooltip("Bolid")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(TrayTexts { open, quit });
    Ok(())
}

const WIDGET: &str = "widget";

fn widget_pos_file() -> std::path::PathBuf {
    crate::fixes::data_dir().join("widget.json")
}

/// Show or hide the small always-on-top hardware widget. Returns true if it is now open.
#[tauri::command]
async fn toggle_widget(app: tauri::AppHandle) -> Result<bool, String> {
    if let Some(w) = app.get_webview_window(WIDGET) {
        w.close().map_err(|e| e.to_string())?;
        return Ok(false);
    }
    let w = tauri::WebviewWindowBuilder::new(&app, WIDGET, tauri::WebviewUrl::App("widget.html".into()))
        .title("Bolid")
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
    fixes::migrate_old_data();
    i18n::set_language(i18n::system_language());
    let app = tauri::Builder::default()
        // First, so a second Bolid stops before it does anything.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|a| a == TRAY_ARG) {
                show_main(app);
            }
        }))
        .setup(|app| {
            // Without the icon there would be no way back to a hidden window.
            let tray = build_tray(app).is_ok();
            if !tray || !std::env::args().any(|a| a == TRAY_ARG) {
                show_main(app.handle());
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                update::clean_up();
                auto::watch(move || {
                    let _ = handle.emit_to(MAIN, "auto-changed", ());
                });
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            run_checks,
            system_language,
            apply_fix,
            apply_fixes,
            display_pending,
            display_answer,
            revert_fix,
            revert_all,
            list_changes,
            changes_health,
            changes_notice_seen,
            changes_start_over,
            sessions_list,
            sessions_clear,
            session_retry,
            game_candidates,
            game_add,
            game_forget,
            network_test,
            boost_state,
            boost_on,
            boost_off,
            hw_stats,
            toggle_widget,
            widget_open,
            clean_scan,
            clean_run,
            startup_list,
            startup_set,
            programs_list,
            program_uninstall,
            leftovers_scan,
            leftovers_remove,
            drives,
            disk_usage,
            reveal,
            open_windows,
            games_list,
            game_gpu_preview,
            game_gpu_set,
            crashes_scan,
            perf_measure,
            perf_history,
            driver_watch,
            network_loaded_test,
            specs,
            game_net_test,
            cooling_report,
            cooling_run,
            set_language,
            window_visible,
            settings_state,
            auto_set,
            autorun_set,
            check_updates_set,
            update_check,
            update_install,
            upgrade_advice,
            bottleneck_report,
            parts_catalog
        ])
        .on_window_event(|window, event| {
            // In automatic mode Bolid keeps watching for games from the tray.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                if window.label() == MAIN && settings::get().auto_on && app.tray_by_id("bolid").is_some() {
                    api.prevent_close();
                    let _ = window.hide();
                    let _ = app.emit_to(MAIN, "window-hidden", ());
                }
            }
            // Otherwise closing the main window closes the widget too and quits.
            if let tauri::WindowEvent::Destroyed = event {
                if window.label() == MAIN {
                    window.app_handle().exit(0);
                }
                // The widget's own X closes it too; tell the main window so
                // its show/hide button stays right.
                if window.label() == WIDGET {
                    let _ = window.app_handle().emit_to(MAIN, "widget-changed", false);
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
        .build(tauri::generate_context!())
        .expect("error while running Bolid");
    app.run(|_, event| {
        if let tauri::RunEvent::Exit = event {
            auto::finish();
        }
    });
}
