//! ACP stdio client (M0 D6).
//!
//! Drives one `buddycn --acp` process over NDJSON JSON-RPC:
//! `initialize` -> `session/new` -> `session/prompt`, collecting assistant text
//! chunks and the terminal `stopReason`. The protocol driver is transport-agnostic
//! (`BufRead + Write`) so it is unit-tested with in-memory streams; the real
//! launcher only supplies piped stdio and a watchdog timeout. No contract change:
//! this module never emits IPC frames, it is called by `dispatch.rs`.

use std::io::{BufRead, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// Watchdog budget for one ACP session (initialize → session/new → prompt).
/// The CLI path is always supplied explicitly by `execution.dispatchPrompt`
/// from `cli.list`; there is no machine-specific default.
pub const DEFAULT_TIMEOUT_MS: u64 = 120_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcpError {
    Io(String),
    Protocol(String),
    Timeout { timeout_ms: u64 },
    Server { code: i64, message: String },
}

impl AcpError {
    pub fn message(&self) -> String {
        match self {
            Self::Io(message) | Self::Protocol(message) => message.clone(),
            Self::Timeout { timeout_ms } => {
                format!("ACP session timed out after {timeout_ms}ms")
            }
            Self::Server { code, message } => format!("ACP server error {code}: {message}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcpSessionResult {
    pub session_id: String,
    pub assistant_text: String,
    pub stop_reason: Option<String>,
    /// Agent-reported refusal/error detail (e.g. CodeBuddy `_meta` error).
    /// Kept separate from `assistant_text` so an error is never shown as an answer.
    pub error_message: Option<String>,
    pub protocol_version: Option<i64>,
    /// Raw notifications/responses observed during the prompt phase, used for
    /// the invocation log. Never returned on the IPC wire.
    pub transcript: Vec<Value>,
}

/// Seam for tests: the dispatch runtime never spawns a real CLI in `cargo test`.
pub trait AcpRunner: Send + Sync {
    fn run_prompt(
        &self,
        cli_path: &Path,
        cwd: &Path,
        prompt: &str,
        timeout_ms: u64,
    ) -> Result<AcpSessionResult, AcpError>;
}

pub struct ProcessAcpRunner;

impl AcpRunner for ProcessAcpRunner {
    fn run_prompt(
        &self,
        cli_path: &Path,
        cwd: &Path,
        prompt: &str,
        timeout_ms: u64,
    ) -> Result<AcpSessionResult, AcpError> {
        let is_script = cli_path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| {
                extension.eq_ignore_ascii_case("cmd") || extension.eq_ignore_ascii_case("bat")
            })
            .unwrap_or(false);

        let mut command = build_command(cli_path, is_script);
        // F4 diagnostic: capture child stderr to a bounded temp file so an
        // early exit (e.g. exit code 5) can be diagnosed without changing the
        // ACP protocol or leaking diagnostics on the IPC wire. Each spawn gets
        // its own file so concurrent runs in one daemon cannot interleave.
        static ACP_DIAG_SEQ: AtomicU64 = AtomicU64::new(0);
        let stderr_path = std::env::temp_dir().join(format!(
            "maestro-acp-{}-{}.stderr",
            std::process::id(),
            ACP_DIAG_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let stderr_file = std::fs::File::create(&stderr_path).ok();
        let stderr_redirection = stderr_file
            .as_ref()
            .and_then(|file| file.try_clone().ok())
            .map(Stdio::from)
            .unwrap_or(Stdio::null());
        command
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr_redirection);
        let spawn_description = format!("{command:?}");
        let env_summary = [
            "PATH",
            "USERNAME",
            "USERPROFILE",
            "SESSIONNAME",
            "TEMP",
            "CODEBUDDY_API_KEY",
        ]
        .iter()
        .map(|key| format!("{key}={}", std::env::var(key).is_ok()))
        .collect::<Vec<_>>()
        .join(" ");
        // Windows: never flash a console window when the daemon spawns the CLI.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                log_spawn_failure(
                    &spawn_description,
                    cwd,
                    &env_summary,
                    None,
                    &format!("spawn {} failed: {error}", cli_path.display()),
                    &stderr_path,
                );
                return Err(AcpError::Io(format!(
                    "spawn {} failed: {error}",
                    cli_path.display()
                )));
            }
        };
        drop(stderr_file);
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| AcpError::Io("ACP child has no stdin pipe".to_string()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AcpError::Io("ACP child has no stdout pipe".to_string()))?;

        let mut reader = std::io::BufReader::new(stdout);
        let mut writer = stdin;
        let child = Arc::new(Mutex::new(child));
        let done = Arc::new(AtomicBool::new(false));
        let timed_out = Arc::new(AtomicBool::new(false));

        let watchdog = {
            let child = Arc::clone(&child);
            let done = Arc::clone(&done);
            let timed_out = Arc::clone(&timed_out);
            thread::spawn(move || {
                let started = Instant::now();
                while !done.load(Ordering::Relaxed) {
                    if started.elapsed() >= Duration::from_millis(timeout_ms) {
                        timed_out.store(true, Ordering::Relaxed);
                        if let Ok(mut handle) = child.lock() {
                            let _ = handle.kill();
                        }
                        return;
                    }
                    thread::sleep(Duration::from_millis(25));
                }
            })
        };

        let result = drive_session(&mut reader, &mut writer, cwd, prompt);
        done.store(true, Ordering::Relaxed);
        let _ = watchdog.join();
        if let Ok(mut handle) = child.lock() {
            if result.is_err() {
                let exit = handle.try_wait().ok().flatten().map(|status| {
                    status
                        .code()
                        .map(|code| code.to_string())
                        .unwrap_or_else(|| "signal".to_string())
                });
                log_spawn_failure(
                    &spawn_description,
                    cwd,
                    &env_summary,
                    exit.as_deref(),
                    &result
                        .as_ref()
                        .err()
                        .map(AcpError::message)
                        .unwrap_or_default(),
                    &stderr_path,
                );
            }
            // Some ACP CLIs (e.g. CodeBuddy CN) keep the process alive after
            // `session/prompt` returns its terminal result, waiting for more
            // stdin. `drive_session` already has the final response, so the
            // session is complete: terminate the child instead of blocking on
            // `wait()` until the watchdog eventually kills it. This is a no-op
            // for CLIs that exit on their own. Never leave a live CLI behind.
            if !timed_out.load(Ordering::Relaxed) {
                let _ = handle.kill();
            }
            let _ = handle.wait();
        }
        // Failure diagnostics already removed the file; a successful run removes
        // it here so no per-spawn temp file is left behind.
        let _ = std::fs::remove_file(&stderr_path);
        if timed_out.load(Ordering::Relaxed) {
            return Err(AcpError::Timeout { timeout_ms });
        }
        result
    }
}

/// Emit one bounded diagnostic line to the daemon's own stdout/stderr log for
/// an ACP child that failed before producing a valid response. Never carries
/// secrets or prompt text; only spawn metadata, exit status and stderr tail.
fn log_spawn_failure(
    spawn_description: &str,
    cwd: &Path,
    env_summary: &str,
    exit_code: Option<&str>,
    error: &str,
    stderr_path: &Path,
) {
    let stderr_tail = std::fs::read(stderr_path)
        .map(|bytes| {
            let text = String::from_utf8_lossy(&bytes);
            let tail: String = text.chars().rev().take(500).collect();
            tail.chars().rev().collect::<String>()
        })
        .unwrap_or_default();
    let _ = std::fs::remove_file(stderr_path);
    eprintln!(
        "[maestro-acp-diag] spawn={spawn_description} cwd={} exit={} env={env_summary} error={error} stderr_tail={}",
        cwd.display(),
        exit_code.unwrap_or("running"),
        stderr_tail.replace(['\r', '\n'], " | ")
    );
}

#[cfg(windows)]
fn build_command(cli_path: &Path, is_script: bool) -> Command {
    // Rust's Command maps a bare .cmd to CreateProcessW, which cannot execute a
    // batch file directly on all Windows builds. Route scripts through cmd.exe.
    if is_script {
        let mut command = Command::new("cmd.exe");
        command.arg("/C").arg(cli_path).arg("--acp");
        command
    } else {
        let mut command = Command::new(cli_path);
        command.arg("--acp");
        command
    }
}

#[cfg(not(windows))]
fn build_command(cli_path: &Path, _is_script: bool) -> Command {
    let mut command = Command::new(cli_path);
    command.arg("--acp");
    command
}

fn request(id: i64, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

fn write_request<W: Write>(writer: &mut W, value: &Value) -> Result<(), AcpError> {
    let mut line = serde_json::to_string(value)
        .map_err(|error| AcpError::Protocol(format!("serialize ACP request: {error}")))?;
    line.push('\n');
    writer
        .write_all(line.as_bytes())
        .and_then(|_| writer.flush())
        .map_err(|error| AcpError::Io(format!("write ACP request: {error}")))
}

fn read_line<R: BufRead>(reader: &mut R) -> Result<String, AcpError> {
    let mut line = String::new();
    let count = reader
        .read_line(&mut line)
        .map_err(|error| AcpError::Io(format!("read ACP response: {error}")))?;
    if count == 0 {
        return Err(AcpError::Io(
            "ACP stream closed before a response".to_string(),
        ));
    }
    Ok(line)
}

fn parse_line(line: &str) -> Result<Value, AcpError> {
    serde_json::from_str(line.trim())
        .map_err(|error| AcpError::Protocol(format!("invalid ACP JSON: {error}")))
}

fn read_response<R: BufRead>(reader: &mut R, id: i64) -> Result<Value, AcpError> {
    loop {
        let value = parse_line(&read_line(reader)?)?;
        if value.get("id").and_then(Value::as_i64) != Some(id) {
            continue;
        }
        if let Some(error) = value.get("error") {
            let code = error.get("code").and_then(Value::as_i64).unwrap_or(-1);
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("ACP error")
                .to_string();
            return Err(AcpError::Server { code, message });
        }
        if value.get("result").is_none() {
            return Err(AcpError::Protocol(format!(
                "ACP response {id} has no result"
            )));
        }
        return Ok(value);
    }
}

/// Extract assistant text from a `session/update` notification or a terminal
/// result chunk. ACP agents send `sessionUpdate: "agent_message_chunk"` with
/// `content: {type: "text", text: "..."}`. Other update kinds (notably
/// `user_message_chunk`, which echoes the prompt) are never assistant output;
/// a terminal prompt result without `sessionUpdate` may still carry text.
fn collect_text(value: &Value) -> String {
    let mut out = String::new();
    if let Some(update) = value
        .get("params")
        .and_then(|p| p.get("update"))
        .or_else(|| value.get("update"))
    {
        push_text(&mut out, update);
    }
    push_text(&mut out, value);
    out
}

fn push_text(out: &mut String, value: &Value) {
    let update_kind = value.get("sessionUpdate").and_then(Value::as_str);
    let is_message = update_kind == Some("agent_message_chunk");
    // A terminal prompt result has no `sessionUpdate`; legacy agents may put
    // assistant text there. Any other update kind is not assistant output.
    let is_terminal_result = update_kind.is_none() && value.get("result").is_some();
    if !is_message && !is_terminal_result {
        return;
    }
    if let Some(content) = value.get("content") {
        if content.get("type").and_then(Value::as_str) == Some("text") {
            if let Some(text) = content.get("text").and_then(Value::as_str) {
                out.push_str(text);
            }
        }
    }
    // Some agents put the text directly on the update chunk. Only accept it
    // when the chunk is explicitly a message chunk.
    if is_message {
        if let Some(text) = value.get("text").and_then(Value::as_str) {
            out.push_str(text);
        }
    }
}

/// Extract agent-reported refusal/error detail from a prompt result. This is
/// displayed as an error, never as `assistant_text`.
fn collect_error_message(value: &Value) -> Option<String> {
    let result = value.get("result").unwrap_or(value);
    if let Some(meta) = result.get("_meta") {
        for key in ["codebuddy.ai/errorMessage", "errorMessage", "error"] {
            if let Some(message) = meta.get(key).and_then(Value::as_str) {
                if !message.trim().is_empty() {
                    return Some(message.to_string());
                }
            }
        }
    }
    if let Some(message) = result
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
    {
        if !message.trim().is_empty() {
            return Some(message.to_string());
        }
    }
    None
}

fn collect_stop_reason(value: &Value) -> Option<String> {
    if let Some(reason) = value
        .get("result")
        .and_then(|r| r.get("stopReason"))
        .and_then(Value::as_str)
    {
        return Some(reason.to_string());
    }
    if let Some(reason) = value
        .get("params")
        .and_then(|p| p.get("update"))
        .and_then(|u| u.get("stopReason"))
        .and_then(Value::as_str)
    {
        return Some(reason.to_string());
    }
    value
        .get("stopReason")
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

/// Transport-agnostic protocol driver. Unit-tested with `Cursor<Vec<u8>>`.
pub fn drive_session<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    cwd: &Path,
    prompt: &str,
) -> Result<AcpSessionResult, AcpError> {
    write_request(
        writer,
        &request(1, "initialize", json!({"protocolVersion": 1})),
    )?;
    let initialized = read_response(reader, 1)?;
    let protocol_version = initialized
        .get("result")
        .and_then(|result| result.get("protocolVersion"))
        .and_then(Value::as_i64);

    write_request(
        writer,
        &request(
            2,
            "session/new",
            json!({
                "cwd": cwd.to_string_lossy().to_string(),
                "mcpServers": [],
            }),
        ),
    )?;
    let created = read_response(reader, 2)?;
    let session_id = created
        .get("result")
        .and_then(|result| result.get("sessionId"))
        .and_then(Value::as_str)
        .ok_or_else(|| AcpError::Protocol("session/new result has no sessionId".to_string()))?
        .to_string();

    write_request(
        writer,
        &request(
            3,
            "session/prompt",
            json!({
                "sessionId": session_id,
                "prompt": [{"type": "text", "text": prompt}],
            }),
        ),
    )?;

    let mut assistant_text = String::new();
    let mut stop_reason = None;
    let mut error_message = None;
    let mut transcript = Vec::new();
    loop {
        let value = parse_line(&read_line(reader)?)?;
        let is_prompt_response = value.get("id").and_then(Value::as_i64) == Some(3);
        let is_notification = value.get("method").and_then(Value::as_str).is_some();
        if !is_prompt_response && !is_notification {
            continue;
        }
        if is_prompt_response {
            if let Some(error) = value.get("error") {
                let code = error.get("code").and_then(Value::as_i64).unwrap_or(-1);
                let message = error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("ACP error")
                    .to_string();
                return Err(AcpError::Server { code, message });
            }
        }
        transcript.push(value.clone());
        assistant_text.push_str(&collect_text(&value));
        if let Some(reason) = collect_stop_reason(&value) {
            stop_reason = Some(reason);
        }
        if let Some(message) = collect_error_message(&value) {
            error_message = Some(message);
        }
        if is_prompt_response {
            break;
        }
    }

    Ok(AcpSessionResult {
        session_id,
        assistant_text,
        stop_reason,
        error_message,
        protocol_version,
        transcript,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn ndjson(values: &[Value]) -> Cursor<Vec<u8>> {
        let mut text = String::new();
        for value in values {
            text.push_str(&serde_json::to_string(value).expect("serialize fixture"));
            text.push('\n');
        }
        Cursor::new(text.into_bytes())
    }

    fn fixture() -> Vec<Value> {
        vec![
            json!({"jsonrpc":"2.0","id":1,"result":{
                "protocolVersion":1,"authMethods":[],
                "agentCapabilities":{"loadSession":true}}}),
            json!({"jsonrpc":"2.0","id":2,"result":{"sessionId":"sess-d6"}}),
            json!({"jsonrpc":"2.0","method":"session/update","params":{
                "sessionId":"sess-d6","update":{
                    "sessionUpdate":"agent_message_chunk",
                    "content":{"type":"text","text":"hello "}}}}),
            json!({"jsonrpc":"2.0","method":"session/update","params":{
                "sessionId":"sess-d6","update":{
                    "sessionUpdate":"agent_message_chunk",
                    "content":{"type":"text","text":"from buddycn"}}}}),
            json!({"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}),
        ]
    }

    #[test]
    fn drive_session_sends_the_three_methods_and_collects_assistant_text() {
        let mut reader = ndjson(&fixture());
        let mut writer = Vec::new();
        let result = drive_session(
            &mut reader,
            &mut writer,
            Path::new(r"D:\repo\maestro"),
            "say hello",
        )
        .expect("drive_session");

        assert_eq!(result.session_id, "sess-d6");
        assert_eq!(result.protocol_version, Some(1));
        assert_eq!(result.assistant_text, "hello from buddycn");
        assert_eq!(result.stop_reason.as_deref(), Some("end_turn"));
        assert_eq!(result.transcript.len(), 3);

        let sent = String::from_utf8(writer).expect("utf8");
        let lines: Vec<&str> = sent.lines().collect();
        assert_eq!(lines.len(), 3, "exactly initialize/new/prompt are sent");
        let initialize: Value = serde_json::from_str(lines[0]).expect("init json");
        assert_eq!(initialize["method"], "initialize");
        assert_eq!(initialize["params"]["protocolVersion"], 1);
        let new_session: Value = serde_json::from_str(lines[1]).expect("new json");
        assert_eq!(new_session["method"], "session/new");
        assert_eq!(new_session["params"]["cwd"], r"D:\repo\maestro");
        let prompt: Value = serde_json::from_str(lines[2]).expect("prompt json");
        assert_eq!(prompt["method"], "session/prompt");
        assert_eq!(prompt["params"]["sessionId"], "sess-d6");
        assert_eq!(prompt["params"]["prompt"][0]["type"], "text");
        assert_eq!(prompt["params"]["prompt"][0]["text"], "say hello");
    }

    #[test]
    fn drive_session_ignores_user_message_chunk_echo() {
        let values = vec![
            json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}),
            json!({"jsonrpc":"2.0","id":2,"result":{"sessionId":"sess-echo"}}),
            json!({"jsonrpc":"2.0","method":"session/update","params":{"update":{
                "sessionUpdate":"user_message_chunk","content":{"type":"text","text":"say hello"}}}}),
            json!({"jsonrpc":"2.0","method":"session/update","params":{"update":{
                "sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"real answer"}}}}),
            json!({"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}),
        ];
        let result = drive_session(
            &mut ndjson(&values),
            &mut Vec::new(),
            Path::new("."),
            "say hello",
        )
        .expect("drive_session");
        assert_eq!(result.assistant_text, "real answer");
        assert_eq!(result.error_message, None);
    }

    #[test]
    fn drive_session_captures_refusal_without_prompt_echo_as_answer() {
        let values = vec![
            json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}),
            json!({"jsonrpc":"2.0","id":2,"result":{"sessionId":"sess-refusal"}}),
            json!({"jsonrpc":"2.0","method":"session/update","params":{"update":{
                "sessionUpdate":"user_message_chunk","content":{"type":"text","text":"say hello"}}}}),
            json!({"jsonrpc":"2.0","id":3,"result":{"stopReason":"refusal","_meta":{
                "codebuddy.ai/errorMessage":"agent-harness session/prompt error: Internal error (code=-32603)"}}}),
        ];
        let result = drive_session(
            &mut ndjson(&values),
            &mut Vec::new(),
            Path::new("."),
            "say hello",
        )
        .expect("drive_session");
        assert_eq!(result.assistant_text, "");
        assert_eq!(result.stop_reason.as_deref(), Some("refusal"));
        assert_eq!(
            result.error_message.as_deref(),
            Some("agent-harness session/prompt error: Internal error (code=-32603)")
        );
    }

    #[test]
    fn drive_session_reports_a_server_error() {
        let values = vec![
            json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}),
            json!({"jsonrpc":"2.0","id":2,"result":{"sessionId":"s"}}),
            json!({"jsonrpc":"2.0","id":3,"error":{"code":-32000,"message":"prompt rejected"}}),
        ];
        let mut reader = ndjson(&values);
        let mut writer = Vec::new();
        let error = drive_session(&mut reader, &mut writer, Path::new("."), "x")
            .expect_err("server error must surface");
        assert_eq!(
            error,
            AcpError::Server {
                code: -32000,
                message: "prompt rejected".to_string()
            }
        );
    }

    #[test]
    fn drive_session_rejects_a_missing_session_id() {
        let values = vec![
            json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}),
            json!({"jsonrpc":"2.0","id":2,"result":{}}),
        ];
        let mut reader = ndjson(&values);
        let mut writer = Vec::new();
        let error = drive_session(&mut reader, &mut writer, Path::new("."), "x")
            .expect_err("missing sessionId must fail closed");
        assert!(matches!(error, AcpError::Protocol(_)));
    }
}
