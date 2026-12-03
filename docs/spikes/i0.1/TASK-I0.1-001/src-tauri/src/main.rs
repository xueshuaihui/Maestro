#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Spike-only Tauri v2 desktop shell for TASK-I0.1-001.
//!
//! Scope: prove window/tray/daemon lifecycle and notification behaviour on the first-release OS.
//! This is not production code and must not be copied into the I1.1 Monorepo without an ADR.

mod behavior;
mod daemon;

use std::sync::Mutex;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_notification::NotificationExt;

pub struct AppState {
    pub active_tasks: Mutex<u32>,
    pub daemon: Mutex<Option<daemon::DaemonSupervisor>>,
    pub last_close_decision: Mutex<String>,
    pub tray_created: Mutex<bool>,
    pub tray_items: Mutex<Vec<String>>,
}

fn build_tray(app: &AppHandle) -> tauri::Result<Vec<String>> {
    let show = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    let mut builder = TrayIconBuilder::with_id("maestro-spike-tray")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "quit" => {
                let supervisor = {
                    let state = app.state::<AppState>();
                    let mut guard = state.daemon.lock().unwrap();
                    guard.take()
                };
                if let Some(mut supervisor) = supervisor {
                    supervisor.stop();
                }
                app.exit(0);
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(vec!["show".to_string(), "quit".to_string()])
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let self_check = args.iter().any(|a| a == "--self-check");
    let out = behavior::arg_value(&args, "--out");
    let active_tasks = behavior::arg_value(&args, "--active-tasks")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let hold_ms = behavior::arg_value(&args, "--hold-ms")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);

    if args.iter().any(|a| a == "--headless-daemon") {
        behavior::run_headless_daemon_check(out.clone());
        return;
    }

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .manage(AppState {
            active_tasks: Mutex::new(active_tasks),
            daemon: Mutex::new(None),
            last_close_decision: Mutex::new("none".to_string()),
            tray_created: Mutex::new(false),
            tray_items: Mutex::new(Vec::new()),
        })
        .setup(move |app| {
            behavior::trace("setup: entered");
            let handle = app.handle().clone();
            match build_tray(&handle) {
                Ok(items) => {
                    let state = handle.state::<AppState>();
                    *state.tray_created.lock().unwrap() = true;
                    *state.tray_items.lock().unwrap() = items;
                }
                Err(err) => eprintln!("tray build failed: {err}"),
            }

            behavior::trace("setup: tray done");
            if !self_check {
                if let Some(window) = handle.get_webview_window("main") {
                    let _ = window.show();
                }
            }

            behavior::trace("setup: self_check flag checked");
            if self_check {
                behavior::run_self_check(handle.clone(), out.clone(), hold_ms);
            }
            behavior::trace("setup: self-check thread spawned, returning");
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let active = *state.active_tasks.lock().unwrap();
                if active > 0 {
                    api.prevent_close();
                    *state.last_close_decision.lock().unwrap() = "blocked".to_string();
                    let _ = window
                        .app_handle()
                        .notification()
                        .builder()
                        .title("Maestro")
                        .body(&format!("有 {active} 个活动任务，已阻止关闭"))
                        .show();
                } else {
                    *state.last_close_decision.lock().unwrap() = "allowed".to_string();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to build the spike application");

    behavior::trace("build() returned, entering app.run");
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            let supervisor = {
                let state = handle.state::<AppState>();
                let mut guard = state.daemon.lock().unwrap();
                guard.take()
            };
            if let Some(mut supervisor) = supervisor {
                supervisor.stop();
            }
        }
    });
}
