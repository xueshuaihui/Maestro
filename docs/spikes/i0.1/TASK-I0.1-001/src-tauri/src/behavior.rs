//! Scripted behaviour checks for the Tauri v2 desktop shell.
//!
//! Every check records what was actually observed on this machine. A check that cannot be
//! performed on the current OS/toolchain is reported as `UNSUPPORTED` or `NOT_TESTED`; it is never
//! reported as `PASS`.

use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::AppState;

#[derive(Serialize, Clone)]
pub struct TestCase {
    pub id: String,
    pub name: String,
    pub status: String,
    pub expected: String,
    pub observed: String,
    pub evidence_ref: String,
}

#[derive(Serialize)]
pub struct SelfCheckReport {
    pub task_id: String,
    pub run_mode: String,
    pub started_at_utc: String,
    pub finished_at_utc: String,
    pub cases: Vec<TestCase>,
    pub status: String,
}

pub fn arg_value(args: &[String], flag: &str) -> Option<String> {
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == flag {
            return it.next().cloned();
        }
    }
    None
}

pub fn now_utc() -> String {
    // The spike only needs a sortable UTC timestamp; avoid an extra dependency.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (h, mi, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Civil date from days since epoch (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

pub fn trace(msg: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "[trace] {msg}");
    let _ = std::io::stderr().flush();
}

fn spike_root() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn run_self_check(app: AppHandle, out: Option<String>, hold_ms: u64) {
    std::thread::spawn(move || {
        trace("self-check thread started");
        let started = now_utc();
        let mut cases: Vec<TestCase> = Vec::new();
        let root = spike_root();
        let heartbeat = root.join("evidence").join("daemon-heartbeat.json");

        // 1. Main window is created with a real surface.
        trace("step1: querying main window");
        let window = app.get_webview_window("main");
        trace("step1: window query returned");
        match &window {
            Some(w) => {
                let size = w.inner_size().ok();
                let scale = w.scale_factor().unwrap_or(1.0);
                let visible = w.is_visible().unwrap_or(false);
                let ok = size.map(|s| s.width > 200 && s.height > 200).unwrap_or(false);
                cases.push(TestCase {
                    id: "TC-043-W1".into(),
                    name: "主窗口创建".into(),
                    status: if ok { "PASS" } else { "FAIL" }.into(),
                    expected: "存在 main 窗口，逻辑尺寸 > 200x200，初始不可见".into(),
                    observed: format!(
                        "window_exists=true inner_size={:?} scale_factor={scale} initially_visible={visible}",
                        size
                    ),
                    evidence_ref: "evidence/selfcheck-run.json#TC-043-W1".into(),
                });
            }
            None => cases.push(TestCase {
                id: "TC-043-W1".into(),
                name: "主窗口创建".into(),
                status: "FAIL".into(),
                expected: "存在 main 窗口".into(),
                observed: "get_webview_window(\"main\") 返回 None".into(),
                evidence_ref: "evidence/selfcheck-run.json#TC-043-W1".into(),
            }),
        }

        // 2. Show / hide round trip.
        if let Some(w) = &window {
            trace("step2: calling show()");
            let shown = w.show().is_ok() && w.is_visible().unwrap_or(false);
            trace("step2: show() returned");
            std::thread::sleep(Duration::from_millis(300));
            let shown_visible = w.is_visible().unwrap_or(false);
            let hidden = w.hide().is_ok() && !w.is_visible().unwrap_or(true);
            trace("step2: hidden");
            cases.push(TestCase {
                id: "TC-043-W2".into(),
                name: "窗口显示/隐藏".into(),
                status: if shown && shown_visible && hidden { "PASS" } else { "FAIL" }.into(),
                expected: "show() 后 is_visible=true，hide() 后 is_visible=false".into(),
                observed: format!("show_ok={shown} visible_after_show={shown_visible} hidden_after_hide={hidden}"),
                evidence_ref: "evidence/selfcheck-run.json#TC-043-W2".into(),
            });
        }

        // 3. Tray icon and menu.
        trace("step3: tray state");
        let (tray_created, tray_items) = {
            let state = app.state::<AppState>();
            let created = *state.tray_created.lock().unwrap();
            let items = state.tray_items.lock().unwrap().clone();
            (created, items)
        };
        cases.push(TestCase {
            id: "TC-043-T1".into(),
            name: "系统托盘与菜单".into(),
            status: if tray_created && tray_items.len() == 2 { "PASS" } else { "FAIL" }.into(),
            expected: "托盘图标创建成功并含 show/quit 两个菜单项".into(),
            observed: format!("tray_created={tray_created} menu_items={tray_items:?}"),
            evidence_ref: "evidence/selfcheck-run.json#TC-043-T1".into(),
        });

        // 4. Daemon autostart with heartbeat.
        trace("step4: daemon start");
        {
            let state = app.state::<AppState>();
            let mut guard = state.daemon.lock().unwrap();
            match crate::daemon::DaemonSupervisor::start(
                &root,
                heartbeat.clone(),
                root.join("evidence").join("daemon-child.log"),
            ) {
                Ok(mut sup) => {
                    let daemon_pid = sup.pid();
                    let beat = sup.wait_for_heartbeat(Duration::from_secs(8));
                    let age = sup.heartbeat_age();
                    let seq = sup.heartbeat_seq();
                    let alive = sup.alive();
                    cases.push(TestCase {
                        id: "TC-043-D1".into(),
                        name: "随桌面壳自动启动 Daemon".into(),
                        status: if beat && alive { "PASS" } else { "FAIL" }.into(),
                        expected: "子进程启动后 8s 内写出心跳且进程存活".into(),
                        observed: format!(
                            "pid={daemon_pid} alive={alive} beats={seq:?} heartbeat_seen={beat} heartbeat_age_ms={:?}",
                            age.map(|d| d.as_millis())
                        ),
                        evidence_ref: "evidence/daemon-child.log".into(),
                    });
                    *guard = Some(sup);
                }
                Err(err) => cases.push(TestCase {
                    id: "TC-043-D1".into(),
                    name: "随桌面壳自动启动 Daemon".into(),
                    status: "BLOCKED".into(),
                    expected: "子进程启动后 8s 内写出心跳且进程存活".into(),
                    observed: format!("spawn 失败: {err}"),
                    evidence_ref: "evidence/daemon-child.log".into(),
                }),
            }
        }

        // 5. Crash restart.
        trace("step5: crash restart");
        {
            let state = app.state::<AppState>();
            let mut guard = state.daemon.lock().unwrap();
            if let Some(sup) = guard.as_mut() {
                let old_pid = sup.pid();
                sup.crash();
                std::thread::sleep(Duration::from_millis(200));
                let crashed_alive = sup.alive();
                let restarted = sup.restart(&root).ok();
                let new_pid = restarted.unwrap_or(0);
                let beat = sup.wait_for_heartbeat(Duration::from_secs(8));
                cases.push(TestCase {
                    id: "TC-043-D2".into(),
                    name: "Daemon 崩溃后重启".into(),
                    status: if !crashed_alive && new_pid != 0 && new_pid != old_pid && beat { "PASS" } else { "FAIL" }.into(),
                    expected: "kill 后进程不再存活，重启得到新 pid 且心跳恢复".into(),
                    observed: format!(
                        "old_pid={old_pid} alive_after_crash={crashed_alive} new_pid={new_pid} restarts={} heartbeat_seen={beat}",
                        sup.restarts()
                    ),
                    evidence_ref: "evidence/daemon-child.log".into(),
                });
            }
        }

        // 6. Active-task close guard.
        trace("step6: close guard");
        if let Some(w) = &window {
            {
                let state = app.state::<AppState>();
                *state.active_tasks.lock().unwrap() = 2;
            }
            let _ = w.show();
            let _ = w.close();
            std::thread::sleep(Duration::from_millis(400));
            let survived = app.get_webview_window("main").is_some();
            let decision = {
                let state = app.state::<AppState>();
                let guard = state.last_close_decision.lock().unwrap();
                let value = guard.clone();
                drop(guard);
                value
            };
            {
                let state = app.state::<AppState>();
                *state.active_tasks.lock().unwrap() = 0;
            }
            cases.push(TestCase {
                id: "TC-043-G1".into(),
                name: "活动任务关闭保护".into(),
                status: if survived && decision == "blocked" { "PASS" } else { "FAIL" }.into(),
                expected: "active_tasks>0 时 close() 被阻止，窗口仍存在，决策记录为 blocked".into(),
                observed: format!("window_survived={survived} close_decision={decision}"),
                evidence_ref: "evidence/selfcheck-run.json#TC-043-G1".into(),
            });
        }

        // 7. Notification: permission query, request, send, action callback registration.
        trace("step7: notification");
        {
            let n = app.notification();
            let granted_before = n.permission_state();
            trace("step7: permission_state queried");
            let requested = n.request_permission();
            trace("step7: request_permission returned");
            let granted_after = n.permission_state();
            let sent = n
                .builder()
                .title("Maestro Spike")
                .body("TASK-I0.1-001 通知通道自检")
                .show();
            let send_ok = sent.is_ok();
            trace("step7: notification show attempted");
            let callback_registered = n
                .on_action(|action| {
                    // Real clicks cannot be produced by an automated run; the handler only records
                    // that it received something if a human clicks the notification.
                    println!("notification action observed: {action:?}");
                })
                .is_ok();
            cases.push(TestCase {
                id: "TC-043-N1".into(),
                name: "通知权限查询/请求/发送".into(),
                status: if send_ok && granted_after.is_ok() { "PASS" } else { "FAIL" }.into(),
                expected: "permission_state/request_permission 可调用，send 返回 Ok".into(),
                observed: format!(
                    "before={granted_before:?} request={requested:?} after={granted_after:?} send_ok={send_ok} send_err={:?}",
                    sent.err().map(|e| e.to_string())
                ),
                evidence_ref: "evidence/notifications.md".into(),
            });
            cases.push(TestCase {
                id: "TC-043-N2".into(),
                name: "通知点击/动作回调".into(),
                status: if callback_registered { "NOT_TESTED" } else { "UNSUPPORTED" }.into(),
                expected: "注册点击/动作回调并收到真实点击".into(),
                observed: if callback_registered {
                    "on_action 回调注册成功；自动化运行无法产生真实鼠标点击，未验证回调实际触发".into()
                } else {
                    "on_action 注册失败，Windows 桌面端不提供可用回调".into()
                },
                evidence_ref: "evidence/notifications.md".into(),
            });
            cases.push(TestCase {
                id: "TC-043-N3".into(),
                name: "通知权限被拒绝时的降级".into(),
                status: "NOT_TESTED".into(),
                expected: "权限被拒绝时不崩溃，降级为托盘提示".into(),
                observed: "桌面端 permission_state 恒为 Granted，无法在不修改系统通知设置的情况下构造拒绝态；未实测".into(),
                evidence_ref: "evidence/notifications.md".into(),
            });
        }

        // 8. Explicit quit stops the daemon.
        trace("step8: quit/cleanup");
        {
            let state = app.state::<AppState>();
            let mut guard = state.daemon.lock().unwrap();
            let mut observed = "daemon_not_running".to_string();
            let mut ok = false;
            if let Some(sup) = guard.as_mut() {
                let pid = sup.pid();
                sup.stop();
                std::thread::sleep(Duration::from_millis(300));
                let alive = sup.alive();
                let beat_exists = sup.heartbeat_age().is_some();
                ok = !alive;
                observed = format!("pid={pid} alive_after_stop={alive} heartbeat_present_after_stop={beat_exists}");
            }
            *guard = None;
            drop(guard);
            cases.push(TestCase {
                id: "TC-043-Q1".into(),
                name: "显式退出停止 Daemon".into(),
                status: if ok { "PASS" } else { "FAIL" }.into(),
                expected: "退出前停止 Daemon 子进程，停止后进程不再存活".into(),
                observed,
                evidence_ref: "evidence/daemon-child.log".into(),
            });
        }

        let failed = cases.iter().any(|c| c.status == "FAIL" || c.status == "BLOCKED");
        let report = SelfCheckReport {
            task_id: "TASK-I0.1-001".into(),
            run_mode: "automated-self-check".into(),
            started_at_utc: started,
            finished_at_utc: now_utc(),
            cases,
            status: if failed { "FAIL".into() } else { "PASS".into() },
        };

        let json = serde_json::to_string_pretty(&report).unwrap_or_default();
        if let Some(path) = out {
            let p = PathBuf::from(path);
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&p, &json);
        }
        println!("{json}");

        // Optional: keep the real window on screen so rendering can be captured externally.
        if hold_ms > 0 {
            if let Some(w) = &window {
                let _ = w.show();
                let _ = w.set_focus();
                trace(&format!("holding window visible for {hold_ms}ms"));
                std::thread::sleep(Duration::from_millis(hold_ms));
                let _ = w.hide();
                trace("hold finished");
            }
        }

        // Give the notification a moment to be shown before tearing the app down.
        std::thread::sleep(Duration::from_millis(800));
        trace("self-check finished, exiting");
        let code = if report.status == "PASS" { 0 } else { 2 };
        app.exit(code);
    });
}

/// Headless variant of the daemon lifecycle check.
///
/// The desktop shell cannot start on this machine (WebView2 window creation deadlocks before
/// `RunEvent::Ready`), so the daemon lifecycle — the part that does not depend on a webview — is
/// verified here in a plain process instead of being reported as untested.
pub fn run_headless_daemon_check(out: Option<String>) {
    let started = now_utc();
    let root = spike_root();
    let evidence_dir = root.join("evidence");
    let _ = std::fs::create_dir_all(&evidence_dir);
    let heartbeat = evidence_dir.join("daemon-heartbeat.json");
    let log_path = evidence_dir.join("daemon-child.log");
    let mut cases: Vec<TestCase> = Vec::new();

    let mut supervisor = match crate::daemon::DaemonSupervisor::start(&root, heartbeat.clone(), log_path.clone()) {
        Ok(mut sup) => {
            let pid = sup.pid();
            let beat = sup.wait_for_heartbeat(Duration::from_secs(10));
            let age = sup.heartbeat_age();
            let seq = sup.heartbeat_seq();
            let alive = sup.alive();
            cases.push(TestCase {
                id: "TC-043-D1".into(),
                name: "Daemon 启动并写出心跳".into(),
                status: if beat && alive { "PASS" } else { "FAIL" }.into(),
                expected: "子进程启动后 10s 内写出心跳且进程存活".into(),
                observed: format!(
                    "pid={pid} alive={alive} beats={seq:?} heartbeat_seen={beat} heartbeat_age_ms={:?}",
                    age.map(|d| d.as_millis())
                ),
                evidence_ref: "evidence/daemon-child.log".into(),
            });
            Some(sup)
        }
        Err(err) => {
            cases.push(TestCase {
                id: "TC-043-D1".into(),
                name: "Daemon 启动并写出心跳".into(),
                status: "BLOCKED".into(),
                expected: "子进程启动后 10s 内写出心跳且进程存活".into(),
                observed: format!("spawn 失败: {err}"),
                evidence_ref: "evidence/daemon-child.log".into(),
            });
            None
        }
    };

    if let Some(sup) = supervisor.as_mut() {
        let old_pid = sup.pid();
        sup.crash();
        std::thread::sleep(Duration::from_millis(300));
        let crashed_alive = sup.alive();
        let restarted = sup.restart(&root).ok();
        let new_pid = restarted.unwrap_or(0);
        let beat = sup.wait_for_heartbeat(Duration::from_secs(10));
        cases.push(TestCase {
            id: "TC-043-D2".into(),
            name: "Daemon 崩溃后重启".into(),
            status: if !crashed_alive && new_pid != 0 && new_pid != old_pid && beat { "PASS" } else { "FAIL" }.into(),
            expected: "kill 后进程不再存活，重启得到新 pid 且心跳恢复".into(),
            observed: format!(
                "old_pid={old_pid} alive_after_crash={crashed_alive} new_pid={new_pid} restarts={} heartbeat_seen={beat}",
                sup.restarts()
            ),
            evidence_ref: "evidence/daemon-child.log".into(),
        });

        let pid = sup.pid();
        sup.stop();
        std::thread::sleep(Duration::from_millis(300));
        let alive_after_stop = sup.alive();
        let heartbeat_left = sup.heartbeat_age().is_some();
        cases.push(TestCase {
            id: "TC-043-Q1".into(),
            name: "显式停止 Daemon".into(),
            status: if !alive_after_stop { "PASS" } else { "FAIL" }.into(),
            expected: "stop() 后子进程不再存活".into(),
            observed: format!("pid={pid} alive_after_stop={alive_after_stop} heartbeat_left={heartbeat_left}"),
            evidence_ref: "evidence/daemon-child.log".into(),
        });
    }

    let failed = cases.iter().any(|c| c.status == "FAIL" || c.status == "BLOCKED");
    let report = SelfCheckReport {
        task_id: "TASK-I0.1-001".into(),
        run_mode: "headless-daemon-check".into(),
        started_at_utc: started,
        finished_at_utc: now_utc(),
        cases,
        status: if failed { "FAIL".into() } else { "PASS".into() },
    };
    let json = serde_json::to_string_pretty(&report).unwrap_or_default();
    let target = out.map(PathBuf::from).unwrap_or_else(|| evidence_dir.join("daemon-check.json"));
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&target, &json);
    println!("{json}");
}
