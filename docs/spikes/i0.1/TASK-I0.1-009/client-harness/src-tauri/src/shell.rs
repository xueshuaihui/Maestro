//! Desktop shell: main window, tray, explicit quit path.
//!
//! ADR-0016 / G-LIFECYCLE-01 behaviour implemented here:
//!  - closing the window (red button or Cmd+W) only hides it; the process and
//!    the daemon child keep running;
//!  - the tray menu holds exactly three items: Show Window / Daemon Status /
//!    Quit;
//!  - an explicit Quit is the only way to end the process, and it always goes
//!    through the frontend so that active-task protection can intervene.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

/// The three tray menu ids, in display order (client scenario 02 asserts this).
pub const TRAY_MENU_IDS: [&str; 3] = ["show-window", "daemon-status", "quit"];

#[derive(Default)]
pub struct ShellState {
    pub quitting: AtomicBool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CloseAction {
    /// Hide the window and keep the app + daemon alive.
    Hide,
    /// A real quit is in progress; let the window close.
    Exit,
}

/// Pure decision function so the lifecycle rule is unit tested.
pub fn close_action(quitting: bool) -> CloseAction {
    if quitting {
        CloseAction::Exit
    } else {
        CloseAction::Hide
    }
}

/// Bring the main window back, also when the app was hidden behind other apps.
pub fn reveal(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        let _ = app.show();
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn hide_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

fn handle_menu_event(app: &AppHandle, id: &str) {
    match id {
        "show-window" => reveal(app),
        "daemon-status" => {
            reveal(app);
            let _ = app.emit("navigate", "diagnostics");
        }
        "about" => {
            reveal(app);
            let _ = app.emit("navigate", "about");
        }
        // Quit never exits directly: the frontend decides, because it knows
        // whether an active task is running.
        "quit" => {
            let _ = app.emit("quit-requested", ());
        }
        _ => {}
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<()> {
    let about = MenuItem::with_id(app, "about", "About Maestro Spike Harness I0.1-009", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(
        app,
        "quit",
        "Quit Maestro Spike Harness",
        true,
        Some("CmdOrCtrl+Q"),
    )?;
    let app_menu = Submenu::with_items(
        app,
        "Maestro Spike Harness I0.1-009",
        true,
        &[&about, &separator, &quit],
    )?;

    let undo = PredefinedMenuItem::undo(app, None)?;
    let redo = PredefinedMenuItem::redo(app, None)?;
    let cut = PredefinedMenuItem::cut(app, None)?;
    let copy = PredefinedMenuItem::copy(app, None)?;
    let paste = PredefinedMenuItem::paste(app, None)?;
    let select_all = PredefinedMenuItem::select_all(app, None)?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[&undo, &redo, &cut, &copy, &paste, &select_all],
    )?;

    let menu = Menu::with_items(app, &[&app_menu, &edit])?;
    app.set_menu(menu)?;
    Ok(())
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, TRAY_MENU_IDS[0], "Show Window", true, None::<&str>)?;
    let status = MenuItem::with_id(app, TRAY_MENU_IDS[1], "Daemon Status", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, TRAY_MENU_IDS[2], "Quit", true, None::<&str>)?;
    let tray_menu = Menu::with_items(app, &[&show, &status, &quit])?;

    let mut builder = TrayIconBuilder::with_id("harness-tray")
        .tooltip("Maestro Spike Harness I0.1-009")
        .menu(&tray_menu)
        .show_menu_on_left_click(true)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                reveal(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| handle_menu_event(app, event.id().as_ref()));

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[tauri::command]
pub fn daemon_status(app: AppHandle) -> crate::daemon::DaemonStatus {
    let state = app.state::<crate::daemon::DaemonState>();
    crate::daemon::status(&app, state.inner())
}

#[tauri::command]
pub fn start_daemon(app: AppHandle) -> Result<crate::daemon::DaemonStatus, String> {
    let state = app.state::<crate::daemon::DaemonState>();
    crate::daemon::start(&app, state.inner())
}

#[tauri::command]
pub fn stop_daemon(app: AppHandle) -> Result<crate::daemon::DaemonStatus, String> {
    let state = app.state::<crate::daemon::DaemonState>();
    crate::daemon::stop(&app, state.inner())
}

#[tauri::command]
pub fn build_info(app: AppHandle) -> crate::build_info::BuildInfo {
    crate::build_info::build_info(&app)
}

#[tauri::command]
pub fn show_window(app: AppHandle) {
    reveal(&app);
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    hide_main(&app);
}

/// Autostart: the daemon is a child of this app, spawned once the UI exists.
/// Spawning happens on a worker thread so a slow first heartbeat never blocks
/// the window from appearing; failures are logged, not swallowed.
fn start_daemon_at_boot(app: AppHandle) {
    let data_dir = crate::build_info::data_dir(&app);
    let _ = crate::daemon::ensure_dir(&data_dir);
    let session = format!("sess-{}-{}", std::process::id(), crate::daemon::now_ms());
    crate::daemon::append_log(
        &data_dir,
        &format!(
            "{} app started pid={} build={} sha={} correlation_id={session}",
            crate::daemon::rfc3339_from_ms(crate::daemon::now_ms()),
            std::process::id(),
            crate::build_info::VERSION,
            crate::build_info::short_sha(crate::build_info::GIT_SHA)
        ),
    );

    std::thread::spawn(move || {
        let state = app.state::<crate::daemon::DaemonState>();
        match crate::daemon::start(&app, state.inner()) {
            Ok(status) if status.state == "RUNNING" => {}
            Ok(status) => crate::daemon::append_log(
                &crate::build_info::data_dir(&app),
                &format!(
                    "{} autostart: daemon did not reach RUNNING (state={} reason={}) correlation_id={session}",
                    crate::daemon::rfc3339_from_ms(crate::daemon::now_ms()),
                    status.state,
                    status.reason
                ),
            ),
            Err(error) => crate::daemon::append_log(
                &crate::build_info::data_dir(&app),
                &format!(
                    "{} autostart failed: {error} correlation_id={session}",
                    crate::daemon::rfc3339_from_ms(crate::daemon::now_ms())
                ),
            ),
        }
    });
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(ShellState::default())
        .manage(crate::daemon::DaemonState::default())
        .invoke_handler(tauri::generate_handler![
            build_info,
            show_window,
            hide_window,
            crate::lifecycle::quit_app,
            daemon_status,
            start_daemon,
            stop_daemon,
            crate::files::bundled_manifest_path,
            crate::files::read_manifest_text,
            crate::files::read_platform_matrix,
            crate::files::read_adr,
            crate::files::open_adr,
            crate::files::read_logs,
            crate::files::stat_path,
            crate::files::log_ui_event,
            crate::discovery::spike_root,
            crate::discovery::run_builtin_operation,
            crate::discovery::read_task_registry,
            crate::evidence::record_run_metadata,
            crate::evidence::export_evidence_bundle,
            crate::porting::platform_self_test,
            crate::porting::porting_provenance_command,
            crate::porting::macos_regression_status_command
        ])
        .setup(|app| {
            build_menu(app.handle())?;
            build_tray(app.handle())?;
            start_daemon_at_boot(app.handle().clone());
            Ok(())
        })
        .on_menu_event(|app, event| handle_menu_event(app, event.id().as_ref()))
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.app_handle().state::<ShellState>();
                match close_action(state.quitting.load(Ordering::SeqCst)) {
                    CloseAction::Hide => {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    CloseAction::Exit => {}
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to build the Maestro Spike Harness");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            // Last line of defence: never leave a daemon child behind.
            crate::daemon::shutdown_managed(app_handle);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_close_hides_while_the_app_is_alive() {
        assert_eq!(close_action(false), CloseAction::Hide);
    }

    #[test]
    fn window_close_exits_only_during_an_explicit_quit() {
        assert_eq!(close_action(true), CloseAction::Exit);
    }

    #[test]
    fn tray_menu_has_exactly_three_items_in_order() {
        assert_eq!(TRAY_MENU_IDS, ["show-window", "daemon-status", "quit"]);
    }
}
