//! Explicit quit path (ADR-0016).
//!
//! `quit_app` is the ONLY command that ends the process. It is called by the
//! frontend after the active-task decision (Cancel / Keep running in background /
//! Stop task and quit), so a hidden window or a tray click can never silently
//! kill a running task.

use std::sync::atomic::Ordering;

use tauri::{AppHandle, Manager};

use crate::shell::{hide_main, ShellState};

// Public quit modes mirrored by the frontend; the Rust decision is a
// deliberately exhaustive wildcard because any unknown mode must terminate.
#[allow(dead_code)]
pub const MODE_STOP_TASK: &str = "stop_task";
pub const MODE_KEEP_BACKGROUND: &str = "keep_background";
#[allow(dead_code)]
pub const MODE_PLAIN: &str = "plain";

#[derive(Debug, PartialEq, Eq)]
pub enum QuitPlan {
    /// Hide the window, keep the process and the daemon alive.
    KeepRunning,
    /// Terminate the process (and, with it, the daemon child).
    Terminate,
}

/// Pure decision so the three-button modal outcome is unit tested.
pub fn plan_quit(mode: &str) -> QuitPlan {
    match mode {
        MODE_KEEP_BACKGROUND => QuitPlan::KeepRunning,
        _ => QuitPlan::Terminate,
    }
}

#[tauri::command]
pub fn quit_app(app: AppHandle, mode: String) {
    match plan_quit(&mode) {
        QuitPlan::KeepRunning => hide_main(&app),
        QuitPlan::Terminate => {
            let state = app.state::<ShellState>();
            state.quitting.store(true, Ordering::SeqCst);
            crate::daemon::shutdown_managed(&app);
            app.exit(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_background_hides_but_never_terminates() {
        assert_eq!(plan_quit(MODE_KEEP_BACKGROUND), QuitPlan::KeepRunning);
    }

    #[test]
    fn stop_task_and_plain_quit_terminate_the_process() {
        assert_eq!(plan_quit(MODE_STOP_TASK), QuitPlan::Terminate);
        assert_eq!(plan_quit(MODE_PLAIN), QuitPlan::Terminate);
    }

    #[test]
    fn unknown_mode_defaults_to_the_safe_terminate_path() {
        assert_eq!(plan_quit("nonsense"), QuitPlan::Terminate);
    }
}
