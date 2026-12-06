//! The three transports, measured rather than assumed:
//!
//! * `pipe` — Win32 named pipe with an explicit DACL (SYSTEM + current user).
//! * `tcp`  — loopback only (`127.0.0.1:0`), never `0.0.0.0`.
//! * `unix` — Win32 AF_UNIX through `ws2_32` (Rust std has no `UnixListener` on
//!   Windows). If the OS or the socket layer refuses, the transport reports
//!   `available=false` with a stable `error_code` instead of pretending.
//!
//! Frames are NDJSON: one JSON object per `\n`-terminated line.

#![cfg(windows)]

use serde_json::Value;
use std::fs::File;
use std::io::{self, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::io::{AsRawHandle, FromRawHandle, RawHandle};
use std::path::{Path, PathBuf};
use std::ptr;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, HANDLE};
use windows_sys::Win32::Networking::WinSock::{
    accept, bind as ws_bind, closesocket, connect as ws_connect, listen as ws_listen, recv, send,
    socket, WSADATA, WSAGetLastError, WSAStartup, AF_UNIX, INVALID_SOCKET, SOCK_STREAM, SOCKET,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId,
};

use crate::acl::{self, DaclAudit, OwnedSecurityDescriptor};
use crate::error_code;

pub const PIPE_ACCESS_DUPLEX: u32 = 0x0000_0003;
pub const PIPE_UNLIMITED_INSTANCES: u32 = 255;
const PIPE_BUFFER: u32 = 64 * 1024;
const MAX_FRAME_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Pipe,
    Tcp,
    Unix,
}

impl Transport {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "pipe" => Some(Transport::Pipe),
            "tcp" => Some(Transport::Tcp),
            "unix" => Some(Transport::Unix),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Transport::Pipe => "pipe",
            Transport::Tcp => "tcp",
            Transport::Unix => "unix",
        }
    }

    pub fn all() -> [Transport; 3] {
        [Transport::Pipe, Transport::Tcp, Transport::Unix]
    }
}

/// A stable, machine-checkable transport failure.
#[derive(Debug, Clone)]
pub struct TransportError {
    pub code: &'static str,
    pub detail: String,
}

impl TransportError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

/// Who is on the other end, as far as this OS lets the daemon tell.
#[derive(Debug, Clone)]
pub struct PeerInfo {
    pub transport: String,
    pub client_pid: Option<u32>,
    pub address: Option<String>,
    pub identity_source: String,
}

impl PeerInfo {
    pub fn to_json(&self) -> Value {
        serde_json::json!({
            "transport": self.transport,
            "client_pid": self.client_pid,
            "address": self.address,
            "identity_source": self.identity_source,
        })
    }
}

/// Result of a non-blocking read attempt.
pub enum ReadOutcome {
    Data(usize),
    Idle,
    Eof,
}

/// A bidirectional byte channel (one connection).
///
/// `read_blocking` is used by the *client*, which never has a read pending while
/// it writes. `try_read` is used by the *daemon*, whose connection loop is
/// strictly single-threaded: on this platform a pending blocking `ReadFile` on a
/// named-pipe instance also blocks writes from another thread of the same
/// process, so the daemon must never hold a blocking read while it wants to
/// flush outbound frames.
pub trait Conn: Send + Sync {
    fn read_blocking(&self, buf: &mut [u8]) -> io::Result<usize>;
    fn try_read(&self, buf: &mut [u8]) -> io::Result<ReadOutcome>;
    fn send_all(&self, buf: &[u8]) -> io::Result<()>;
    fn peer(&self) -> PeerInfo;
}

fn is_pipe_eof(err: &io::Error) -> bool {
    // ERROR_BROKEN_PIPE (109), ERROR_PIPE_NOT_CONNECTED (233), ERROR_NO_DATA (232)
    matches!(err.raw_os_error(), Some(109) | Some(232) | Some(233))
}

struct PipeConn {
    reader: File,
    writer: File,
    peer: PeerInfo,
}

impl PipeConn {
    /// Bytes already sitting in the pipe, without consuming them.
    fn peek_available(&self) -> io::Result<usize> {
        use windows_sys::Win32::System::Pipes::PeekNamedPipe;
        let mut available: u32 = 0;
        // SAFETY: valid pipe handle; all out-params that are used are provided.
        let ok = unsafe {
            PeekNamedPipe(
                self.reader.as_raw_handle() as HANDLE,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut available,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = io::Error::last_os_error();
            if is_pipe_eof(&err) {
                return Ok(0);
            }
            return Err(err);
        }
        Ok(available as usize)
    }
}

impl Conn for PipeConn {
    fn read_blocking(&self, buf: &mut [u8]) -> io::Result<usize> {
        use std::io::Read;
        match (&self.reader).read(buf) {
            Ok(n) => Ok(n),
            Err(err) if is_pipe_eof(&err) => Ok(0),
            Err(err) => Err(err),
        }
    }

    fn try_read(&self, buf: &mut [u8]) -> io::Result<ReadOutcome> {
        let available = self.peek_available()?;
        if available == 0 {
            // A closed peer shows up as "no data"; the blocking read below
            // reports EOF, so peek only decides between Idle and Data.
            return Ok(ReadOutcome::Idle);
        }
        let want = available.min(buf.len());
        use std::io::Read;
        match (&self.reader).read(&mut buf[..want]) {
            Ok(0) => Ok(ReadOutcome::Eof),
            Ok(n) => Ok(ReadOutcome::Data(n)),
            Err(err) if is_pipe_eof(&err) => Ok(ReadOutcome::Eof),
            Err(err) => Err(err),
        }
    }

    fn send_all(&self, buf: &[u8]) -> io::Result<()> {
        match (&self.writer).write_all(buf) {
            Ok(()) => Ok(()),
            Err(err) if is_pipe_eof(&err) => Err(io::Error::new(io::ErrorKind::BrokenPipe, err)),
            Err(err) => Err(err),
        }
    }

    fn peer(&self) -> PeerInfo {
        self.peer.clone()
    }
}

struct TcpConn {
    stream: TcpStream,
    peer: PeerInfo,
}

impl Conn for TcpConn {
    fn read_blocking(&self, buf: &mut [u8]) -> io::Result<usize> {
        use std::io::Read;
        (&self.stream).read(buf)
    }

    fn try_read(&self, buf: &mut [u8]) -> io::Result<ReadOutcome> {
        use std::io::Read;
        match (&self.stream).read(buf) {
            Ok(0) => Ok(ReadOutcome::Eof),
            Ok(n) => Ok(ReadOutcome::Data(n)),
            Err(err)
                if err.kind() == io::ErrorKind::WouldBlock
                    || err.kind() == io::ErrorKind::TimedOut =>
            {
                Ok(ReadOutcome::Idle)
            }
            Err(err) => Err(err),
        }
    }

    fn send_all(&self, buf: &[u8]) -> io::Result<()> {
        (&self.stream).write_all(buf)
    }

    fn peer(&self) -> PeerInfo {
        self.peer.clone()
    }
}

struct UnixConn {
    sock: SOCKET,
    peer: PeerInfo,
}

impl Conn for UnixConn {
    fn read_blocking(&self, buf: &mut [u8]) -> io::Result<usize> {
        // SAFETY: valid socket owned by this connection; `buf` is writable.
        let n = unsafe { recv(self.sock, buf.as_mut_ptr(), buf.len() as i32, 0) };
        if n >= 0 {
            return Ok(n as usize);
        }
        let code = unsafe { WSAGetLastError() };
        if code == 10054 || code == 10053 {
            return Ok(0);
        }
        Err(io::Error::from_raw_os_error(code))
    }

    fn try_read(&self, buf: &mut [u8]) -> io::Result<ReadOutcome> {
        // SAFETY: valid socket owned by this connection; `buf` is writable.
        let n = unsafe { recv(self.sock, buf.as_mut_ptr(), buf.len() as i32, 0) };
        if n > 0 {
            return Ok(ReadOutcome::Data(n as usize));
        }
        if n == 0 {
            return Ok(ReadOutcome::Eof);
        }
        let code = unsafe { WSAGetLastError() };
        // 10060 WSAETIMEDOUT (SO_RCVTIMEO elapsed), 10035 WSAEWOULDBLOCK,
        // 10054/10053 mean the peer is gone.
        match code {
            10060 | 10035 | 10004 => Ok(ReadOutcome::Idle),
            10054 | 10053 => Ok(ReadOutcome::Eof),
            other => Err(io::Error::from_raw_os_error(other)),
        }
    }

    fn send_all(&self, buf: &[u8]) -> io::Result<()> {
        let mut written = 0usize;
        while written < buf.len() {
            // SAFETY: the socket is live and the slice is readable.
            let n = unsafe {
                send(
                    self.sock,
                    buf[written..].as_ptr(),
                    (buf.len() - written) as i32,
                    0,
                )
            };
            if n <= 0 {
                return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }));
            }
            written += n as usize;
        }
        Ok(())
    }

    fn peer(&self) -> PeerInfo {
        self.peer.clone()
    }
}

impl Drop for UnixConn {
    fn drop(&mut self) {
        if self.sock != INVALID_SOCKET {
            // SAFETY: closing the socket exactly once (owned by this struct).
            unsafe { closesocket(self.sock) };
        }
    }
}

/// NDJSON framing on top of a [`Conn`]; safe to share between the reader thread
/// and any number of event publishers.
pub struct Framed {
    conn: Arc<dyn Conn>,
    inbox: Mutex<Vec<u8>>,
    out_lock: Mutex<()>,
    closed: AtomicBool,
}

impl Framed {
    pub fn new(conn: Arc<dyn Conn>) -> Arc<Self> {
        Arc::new(Self {
            conn,
            inbox: Mutex::new(Vec::new()),
            out_lock: Mutex::new(()),
            closed: AtomicBool::new(false),
        })
    }

    pub fn peer(&self) -> PeerInfo {
        self.conn.peer()
    }

    fn take_line(&self) -> Option<String> {
        let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        let pos = inbox.iter().position(|b| *b == b'\n')?;
        let frame: Vec<u8> = inbox.drain(..pos).collect();
        inbox.remove(0); // the '\n'
        drop(inbox);
        let text = String::from_utf8_lossy(&frame).trim().to_string();
        Some(text)
    }

    /// Blocking read of one frame. `Ok(None)` means the peer closed the stream;
    /// a partial trailing frame is discarded.
    pub fn read_frame(&self) -> io::Result<Option<String>> {
        let mut buf = [0u8; 8192];
        loop {
            if let Some(text) = self.take_line() {
                if text.is_empty() {
                    continue;
                }
                return Ok(Some(text));
            }
            let n = match self.conn.read_blocking(&mut buf) {
                Ok(n) => n,
                Err(err) if is_pipe_eof(&err) => 0,
                Err(err) => return Err(err),
            };
            if n == 0 {
                self.closed.store(true, Ordering::SeqCst);
                return Ok(None);
            }
            let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
            inbox.extend_from_slice(&buf[..n]);
            if inbox.len() > MAX_FRAME_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "frame exceeds MAX_FRAME_BYTES",
                ));
            }
        }
    }

    pub fn write_line(&self, line: &str) -> io::Result<()> {
        let guard = self.out_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut payload = Vec::with_capacity(line.len() + 1);
        payload.extend_from_slice(line.as_bytes());
        payload.push(b'\n');
        let result = self.conn.send_all(&payload);
        drop(guard);
        result
    }

    pub fn write_json(&self, value: &Value) -> io::Result<()> {
        self.write_line(&value.to_string())
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }
}

/// Server-side connection: one thread owns all I/O, publishers only append to
/// an outbound queue and wake the owner.
///
/// This shape is required by measurement, not taste: on Windows 10 a pending
/// blocking `ReadFile` on a named-pipe instance also stalls `WriteFile` from a
/// different thread of the same process (reproduced with a minimal two-thread
/// probe; TCP does not show it). A single-threaded loop never has a read pending
/// while it flushes, so responses and events are never blocked by an idle peer.
pub struct Session {
    conn: Arc<dyn Conn>,
    inbox: Mutex<Vec<u8>>,
    outq: Mutex<VecDeque<String>>,
    cv: Condvar,
    peer: PeerInfo,
}

/// What one turn of the connection loop produced.
pub enum Poll {
    Line(String),
    Idle,
    Eof,
}

const MAX_IDLE_WAIT_US: u64 = 500;

impl Session {
    pub fn new(conn: Arc<dyn Conn>) -> Arc<Self> {
        let peer = conn.peer();
        Arc::new(Self {
            conn,
            inbox: Mutex::new(Vec::new()),
            outq: Mutex::new(VecDeque::new()),
            cv: Condvar::new(),
            peer,
        })
    }

    pub fn peer(&self) -> PeerInfo {
        self.peer.clone()
    }

    /// Queue one NDJSON frame. Never performs I/O, so it is safe to call while
    /// holding the event-bus lock or from the daemon's heartbeat thread.
    pub fn enqueue(&self, line: String) {
        if let Ok(mut queue) = self.outq.lock() {
            queue.push_back(line);
        }
        self.cv.notify_all();
    }

    pub fn enqueue_json(&self, value: &Value) {
        self.enqueue(value.to_string());
    }

    /// Write every queued frame. Only the owning thread calls this, so no read
    /// can be pending at the same time.
    pub fn flush(&self) -> io::Result<usize> {
        let lines: Vec<String> = {
            let mut queue = self.outq.lock().unwrap_or_else(|e| e.into_inner());
            queue.drain(..).collect()
        };
        for line in &lines {
            let mut payload = Vec::with_capacity(line.len() + 1);
            payload.extend_from_slice(line.as_bytes());
            payload.push(b'\n');
            self.conn.send_all(&payload)?;
        }
        Ok(lines.len())
    }

    fn take_line(&self) -> Option<String> {
        let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        let pos = inbox.iter().position(|b| *b == b'\n')?;
        let frame: Vec<u8> = inbox.drain(..pos).collect();
        inbox.remove(0);
        drop(inbox);
        Some(String::from_utf8_lossy(&frame).trim().to_string())
    }

    /// One turn: return a complete frame, or `Idle` after `backoff` (which is
    /// how the caller paces the loop), or `Eof`.
    pub fn poll(&self, backoff: Duration) -> io::Result<Poll> {
        if let Some(line) = self.take_line() {
            return Ok(Poll::Line(line));
        }
        let mut buf = [0u8; 8192];
        match self.conn.try_read(&mut buf)? {
            ReadOutcome::Data(n) => {
                let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
                inbox.extend_from_slice(&buf[..n]);
                if inbox.len() > MAX_FRAME_BYTES {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "frame exceeds MAX_FRAME_BYTES",
                    ));
                }
                drop(inbox);
                if let Some(line) = self.take_line() {
                    return Ok(Poll::Line(line));
                }
                return Ok(Poll::Idle);
            }
            ReadOutcome::Eof => return Ok(Poll::Eof),
            ReadOutcome::Idle => {}
        }
        if backoff.is_zero() {
            std::thread::yield_now();
        } else {
            let guard = self.outq.lock().unwrap_or_else(|e| e.into_inner());
            if guard.is_empty() {
                let _ = self.cv.wait_timeout(guard, backoff);
            }
        }
        Ok(Poll::Idle)
    }

    /// Paced poll: sleeps up to `timeout`, escalating the idle wait so a tight
    /// request/response loop never pays a fixed poll interval.
    pub fn poll_until(&self, timeout: Duration) -> io::Result<Poll> {
        let deadline = Instant::now() + timeout;
        let mut wait = 0u64;
        loop {
            match self.poll(Duration::from_micros(wait))? {
                Poll::Line(line) => return Ok(Poll::Line(line)),
                Poll::Eof => return Ok(Poll::Eof),
                Poll::Idle => {
                    if Instant::now() >= deadline {
                        return Ok(Poll::Idle);
                    }
                    wait = if wait == 0 {
                        50
                    } else {
                        (wait * 2).min(MAX_IDLE_WAIT_US)
                    };
                }
            }
        }
    }
}

/// What a started listener reports about itself.
pub struct Listener {
    pub transport: Transport,
    pub endpoint: String,
    pub acl: DaclAudit,
    pub acl_enforceable: bool,
    pub acl_reason: Option<String>,
}

impl Listener {
    pub fn acl_json(&self) -> Value {
        self.acl.to_json(
            self.transport.as_str(),
            self.acl_enforceable,
            self.acl_reason.as_deref(),
        )
    }
}

pub type AcceptHandler = Arc<dyn Fn(Arc<Session>) + Send + Sync + 'static>;

/// A DACL is "enforceable" only when it names the current user and no principal
/// an unrelated local account could belong to. This is derived from the audit of
/// the real object, never asserted from the SDDL we asked for.
fn perceives_as_enforceable(audit: &DaclAudit) -> bool {
    !audit.has_everyone
        && !audit.has_anonymous
        && !audit.has_authenticated_users
        && !audit.has_builtin_users
        && !audit.has_interactive
        && audit.current_user_present
}

fn wide(text: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let mut out: Vec<u16> = std::ffi::OsStr::new(text).encode_wide().collect();
    out.push(0);
    out
}

// ---------------------------------------------------------------- pipe server

fn create_pipe_instance(
    name: &str,
    sd: &OwnedSecurityDescriptor,
) -> Result<HANDLE, TransportError> {
    let w = wide(name);
    let attrs = sd.attributes();
    // SAFETY: NUL-terminated name, valid SECURITY_ATTRIBUTES that outlives the call.
    let handle = unsafe {
        CreateNamedPipeW(
            w.as_ptr(),
            PIPE_ACCESS_DUPLEX,
            0, // PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT
            PIPE_UNLIMITED_INSTANCES,
            PIPE_BUFFER,
            PIPE_BUFFER,
            0,
            &attrs,
        )
    };
    if handle.is_null() || handle as isize == -1 {
        let err = unsafe { GetLastError() };
        let code = if err == 231 {
            // ERROR_PIPE_BUSY: the instance limit is reached.
            error_code::PIPE_INSTANCE_LIMIT
        } else {
            error_code::PIPE_CREATE_FAILED
        };
        return Err(TransportError::new(
            code,
            format!("CreateNamedPipeW failed (win32={err}) name={name}"),
        ));
    }
    Ok(handle)
}

/// The pipe name used for a session. Deterministic so a client can name it.
pub fn pipe_name(session: &str) -> String {
    format!(
        r"\\.\pipe\maestro-ipc-spike-{}",
        crate::util::sanitize_session(session)
    )
}

fn pipe_peer(handle: HANDLE, name: &str) -> PeerInfo {
    let mut pid: u32 = 0;
    // SAFETY: `handle` is a connected server-side pipe instance.
    let ok = unsafe { GetNamedPipeClientProcessId(handle, &mut pid) };
    PeerInfo {
        transport: "pipe".to_string(),
        client_pid: if ok != 0 { Some(pid) } else { None },
        address: Some(name.to_string()),
        identity_source: "GetNamedPipeClientProcessId (kernel-reported peer pid)".to_string(),
    }
}

pub fn start_pipe(session: &str, handler: AcceptHandler) -> Result<Listener, TransportError> {
    let name = pipe_name(session);
    let sid = acl::current_user_sid_string()
        .map_err(|e| TransportError::new(error_code::DACL_BUILD_FAILED, e))?;
    let sddl = acl::sddl_for_current_user(&sid, false);
    let sd = OwnedSecurityDescriptor::from_sddl(&sddl)
        .map_err(|e| TransportError::new(error_code::DACL_BUILD_FAILED, e))?;

    let first = create_pipe_instance(&name, &sd)?;
    // SAFETY: `first` is a live pipe handle we just created and have not yet
    // handed to the acceptor thread.
    let mut audit = unsafe { acl::audit_handle_dacl(first, &name) }
        .map_err(|e| TransportError::new(error_code::DACL_BUILD_FAILED, e))?;
    audit.sddl_requested = sddl.clone();

    let name_for_thread = name.clone();
    // HANDLE is a raw pointer type, which is not `Send`; carry it as an address.
    let first_addr = first as usize;
    thread::spawn(move || {
        let sd = match OwnedSecurityDescriptor::from_sddl(&sddl) {
            Ok(sd) => sd,
            Err(err) => {
                eprintln!("acceptor: cannot rebuild security descriptor: {err}");
                return;
            }
        };
        let mut pending = Some(first_addr as HANDLE);
        loop {
            let handle = match pending.take() {
                Some(handle) => handle,
                None => match create_pipe_instance(&name_for_thread, &sd) {
                    Ok(handle) => handle,
                    Err(err) => {
                        eprintln!("acceptor: {} {}", err.code, err.detail);
                        thread::sleep(std::time::Duration::from_millis(50));
                        continue;
                    }
                },
            };
            // SAFETY: blocking connect on a fresh instance; null overlapped = sync.
            let connected = unsafe { ConnectNamedPipe(handle, ptr::null_mut()) };
            if connected == 0 {
                let err = unsafe { GetLastError() };
                if err != ERROR_PIPE_CONNECTED {
                    unsafe { CloseHandle(handle) };
                    continue;
                }
            }
            // SAFETY: the handle is a connected duplex pipe; ownership moves to File.
            let reader = unsafe { File::from_raw_handle(handle as RawHandle) };
            let writer = match reader.try_clone() {
                Ok(writer) => writer,
                Err(err) => {
                    eprintln!("acceptor: cannot duplicate pipe handle: {err}");
                    continue;
                }
            };
            let peer = pipe_peer(handle, &name_for_thread);
            let conn = PipeConn {
                reader,
                writer,
                peer,
            };
            let session = Session::new(Arc::new(conn));
            let handler = Arc::clone(&handler);
            thread::spawn(move || handler(session));
        }
    });

    let enforceable = perceives_as_enforceable(&audit);
    Ok(Listener {
        transport: Transport::Pipe,
        endpoint: name,
        acl_enforceable: enforceable,
        acl_reason: if enforceable {
            None
        } else {
            Some("the read-back DACL contains a principal beyond SYSTEM and the current user".to_string())
        },
        acl: audit,
    })
}

// ----------------------------------------------------------------- tcp server

pub fn start_tcp(handler: AcceptHandler) -> Result<Listener, TransportError> {
    let listener = TcpListener::bind(("127.0.0.1", 0u16)).map_err(|err| {
        let code = if err.kind() == io::ErrorKind::AddrInUse {
            error_code::TCP_PORT_IN_USE
        } else {
            // A loopback bind that fails for any other reason is, on Windows,
            // a Winsock-level refusal (e.g. no WSAStartup possible in a
            // stripped environment): report it with a stable probe code.
            error_code::WINSOCK_UNAVAILABLE
        };
        TransportError::new(code, format!("bind 127.0.0.1:0 failed: {err}"))
    })?;
    let port = listener
        .local_addr()
        .map_err(|e| TransportError::new(error_code::TRANSPORT_UNSUPPORTED, e.to_string()))?
        .port();
    let endpoint = format!("tcp://127.0.0.1:{port}");
    let current_sid = acl::current_user_sid_string().unwrap_or_default();
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let addr = stream
                        .peer_addr()
                        .map(|a| a.to_string())
                        .unwrap_or_else(|_| "unknown".to_string());
                    let peer = PeerInfo {
                        transport: "tcp".to_string(),
                        client_pid: None,
                        address: Some(addr),
                        identity_source: "none (loopback TCP exposes no peer identity)"
                            .to_string(),
                    };
                    // The daemon side never blocks in a read: a 1 ms receive
                    // timeout turns "no data" into an idle turn, so pending
                    // writes are never queued behind a blocked read.
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(1)));
                    let session = Session::new(Arc::new(TcpConn { stream, peer }));
                    let handler = Arc::clone(&handler);
                    thread::spawn(move || handler(session));
                }
                Err(err) => eprintln!("tcp acceptor: {err}"),
            }
        }
    });
    Ok(Listener {
        transport: Transport::Tcp,
        endpoint,
        // A loopback port has no per-user ACL: any local process that connects is
        // accepted at the socket layer, and only the token can refuse it.
        acl_enforceable: false,
        acl_reason: Some(
            "loopback TCP carries no per-user ACL and never reports the peer pid; any local process may connect and only the short-lived token can refuse it"
                .to_string(),
        ),
        acl: DaclAudit::not_applicable("n/a (a TCP port has no DACL)", &current_sid),
    })
}

// ----------------------------------------------------------------- unix server

#[repr(C)]
struct SockaddrUn {
    sun_family: u16,
    sun_path: [u8; 108],
}

fn wsa_startup() -> Result<(), TransportError> {
    let mut data: WSADATA = unsafe { std::mem::zeroed() };
    // SAFETY: `data` is a valid out-param for WSAStartup.
    let rc = unsafe { WSAStartup(0x0202, &mut data) };
    if rc != 0 {
        return Err(TransportError::new(
            error_code::WINSOCK_UNAVAILABLE,
            format!("WSAStartup failed (rc={rc})"),
        ));
    }
    Ok(())
}

fn sockaddr_un(path: &Path) -> Result<SockaddrUn, TransportError> {
    let bytes = path.to_string_lossy().into_owned().into_bytes();
    if bytes.len() >= 108 {
        return Err(TransportError::new(
            error_code::UNIX_SOCKET_UNSUPPORTED,
            format!(
                "AF_UNIX path too long ({} >= 108 bytes): {}",
                bytes.len(),
                path.display()
            ),
        ));
    }
    let mut addr = SockaddrUn {
        sun_family: AF_UNIX,
        sun_path: [0u8; 108],
    };
    addr.sun_path[..bytes.len()].copy_from_slice(&bytes);
    Ok(addr)
}

fn unix_listen(path: &Path) -> Result<SOCKET, TransportError> {
    wsa_startup()?;
    let addr = sockaddr_un(path)?;
    // SAFETY: standard socket creation; the handle is closed on every error path.
    let sock = unsafe { socket(AF_UNIX as i32, SOCK_STREAM, 0) };
    if sock == INVALID_SOCKET {
        return Err(TransportError::new(
            error_code::UNIX_SOCKET_UNSUPPORTED,
            format!("socket(AF_UNIX) failed (wsa={})", unsafe {
                WSAGetLastError()
            }),
        ));
    }
    let rc = unsafe {
        ws_bind(
            sock,
            &addr as *const SockaddrUn as *const _,
            std::mem::size_of::<SockaddrUn>() as i32,
        )
    };
    if rc != 0 {
        let code = unsafe { WSAGetLastError() };
        unsafe { closesocket(sock) };
        let stable = if code == 10048 {
            error_code::UNIX_SOCKET_PATH_IN_USE
        } else {
            error_code::UNIX_SOCKET_UNSUPPORTED
        };
        return Err(TransportError::new(
            stable,
            format!("bind({}) failed (wsa={code})", path.display()),
        ));
    }
    if unsafe { ws_listen(sock, 16) } != 0 {
        let code = unsafe { WSAGetLastError() };
        unsafe { closesocket(sock) };
        return Err(TransportError::new(
            error_code::UNIX_SOCKET_UNSUPPORTED,
            format!("listen failed (wsa={code})"),
        ));
    }
    Ok(sock)
}

/// AF_UNIX socket path for a session (kept short: Windows limit is 108 bytes).
pub fn unix_path(session: &str) -> PathBuf {
    let safe = crate::util::sanitize_session(session);
    let short: String = safe.chars().take(8).collect();
    crate::util::temp_root().join(format!("m{short}.sock"))
}

/// `SO_RCVTIMEO` on Winsock takes a millisecond `DWORD`.
fn set_recv_timeout_ms(sock: SOCKET, millis: u32) {
    use windows_sys::Win32::Networking::WinSock::{setsockopt, SOL_SOCKET, SO_RCVTIMEO};
    // SAFETY: 4-byte option value for a live socket.
    unsafe {
        setsockopt(
            sock,
            SOL_SOCKET,
            SO_RCVTIMEO,
            &millis as *const u32 as *const u8,
            std::mem::size_of::<u32>() as i32,
        );
    }
}

pub fn start_unix(session: &str, handler: AcceptHandler) -> Result<Listener, TransportError> {
    let path = unix_path(session);
    let sock = unix_listen(&path)?;
    // The socket file is created wherever the path points; install the same
    // SYSTEM + current-user DACL the pipe uses, then read it back.
    let sid = acl::current_user_sid_string()
        .map_err(|e| TransportError::new(error_code::DACL_BUILD_FAILED, e))?;
    let sddl = acl::sddl_for_current_user(&sid, false);
    acl::set_path_dacl(&path, &sddl)
        .map_err(|e| TransportError::new(error_code::DACL_BUILD_FAILED, e))?;
    let mut audit = acl::audit_path_dacl(&path).map_err(|e| {
        TransportError::new(
            error_code::UNIX_SOCKET_UNSUPPORTED,
            format!("cannot audit socket file DACL: {e}"),
        )
    })?;
    audit.sddl_requested = sddl;
    let path_for_thread = path.clone();
    thread::spawn(move || loop {
        // SAFETY: blocking accept on our own listening socket.
        let client = unsafe { accept(sock, ptr::null_mut(), ptr::null_mut()) };
        if client == INVALID_SOCKET {
            let code = unsafe { WSAGetLastError() };
            eprintln!("unix acceptor: accept failed (wsa={code})");
            thread::sleep(std::time::Duration::from_millis(20));
            continue;
        }
        let peer = PeerInfo {
            transport: "unix".to_string(),
            client_pid: None,
            address: Some(path_for_thread.to_string_lossy().into_owned()),
            identity_source: "none (Windows AF_UNIX has no SO_PEERCRED)".to_string(),
        };
        set_recv_timeout_ms(client, 1);
        let session = Session::new(Arc::new(UnixConn {
            sock: client,
            peer,
        }));
        let handler = Arc::clone(&handler);
        thread::spawn(move || handler(session));
    });
    let enforceable = perceives_as_enforceable(&audit);
    Ok(Listener {
        transport: Transport::Unix,
        endpoint: format!("unix:{}", path.display()),
        acl_enforceable: enforceable,
        acl_reason: Some(
            "the socket file carries an explicit NTFS DACL, but Windows AF_UNIX exposes no peer identity (no SO_PEERCRED), so the daemon cannot bind a token to a process on this transport"
                .to_string(),
        ),
        acl: audit,
    })
}

// --------------------------------------------------------------- client side

/// Connect to `endpoint` for the given transport.
pub fn connect(transport: Transport, endpoint: &str) -> Result<Arc<Framed>, TransportError> {
    match transport {
        Transport::Pipe => {
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(endpoint)
                .map_err(|e| {
                    TransportError::new(
                        error_code::CONNECT_FAILED,
                        format!("open {endpoint} failed: {e}"),
                    )
                })?;
            let writer = file.try_clone().map_err(|e| {
                TransportError::new(error_code::CONNECT_FAILED, format!("dup handle: {e}"))
            })?;
            let peer = PeerInfo {
                transport: "pipe".to_string(),
                client_pid: None,
                address: Some(endpoint.to_string()),
                identity_source: "client view (the server resolves the peer pid)".to_string(),
            };
            Ok(Framed::new(Arc::new(PipeConn {
                reader: file,
                writer,
                peer,
            })))
        }
        Transport::Tcp => {
            let text = endpoint.trim_start_matches("tcp://");
            let stream = TcpStream::connect(text).map_err(|e| {
                TransportError::new(
                    error_code::CONNECT_FAILED,
                    format!("connect {text} failed: {e}"),
                )
            })?;
            let _ = stream.set_nodelay(true);
            let peer = PeerInfo {
                transport: "tcp".to_string(),
                client_pid: None,
                address: Some(text.to_string()),
                identity_source: "client view".to_string(),
            };
            Ok(Framed::new(Arc::new(TcpConn { stream, peer })))
        }
        Transport::Unix => {
            let text = endpoint.trim_start_matches("unix:");
            wsa_startup()?;
            let addr = sockaddr_un(Path::new(text))?;
            // SAFETY: standard socket creation; closed on the error path below.
            let sock = unsafe { socket(AF_UNIX as i32, SOCK_STREAM, 0) };
            if sock == INVALID_SOCKET {
                return Err(TransportError::new(
                    error_code::CONNECT_FAILED,
                    format!("socket(AF_UNIX) failed (wsa={})", unsafe {
                        WSAGetLastError()
                    }),
                ));
            }
            let rc = unsafe {
                ws_connect(
                    sock,
                    &addr as *const SockaddrUn as *const _,
                    std::mem::size_of::<SockaddrUn>() as i32,
                )
            };
            if rc != 0 {
                let code = unsafe { WSAGetLastError() };
                unsafe { closesocket(sock) };
                return Err(TransportError::new(
                    error_code::CONNECT_FAILED,
                    format!("connect({text}) failed (wsa={code})"),
                ));
            }
            let peer = PeerInfo {
                transport: "unix".to_string(),
                client_pid: None,
                address: Some(text.to_string()),
                identity_source: "client view".to_string(),
            };
            Ok(Framed::new(Arc::new(UnixConn { sock, peer })))
        }
    }
}

/// Where per-session files live: `%TEMP%\maestro-ipc-spike-<session>`.
pub fn session_dir(session: &str) -> PathBuf {
    crate::util::temp_root().join(format!(
        "maestro-ipc-spike-{}",
        crate::util::sanitize_session(session)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_names_round_trip() {
        for t in Transport::all() {
            assert_eq!(Transport::parse(t.as_str()), Some(t));
        }
        assert_eq!(Transport::parse("udp"), None);
    }

    #[test]
    fn pipe_name_is_session_scoped_under_the_pipe_namespace() {
        let name = pipe_name("abc123");
        assert_eq!(name, r"\\.\pipe\maestro-ipc-spike-abc123");
        assert!(name.starts_with(r"\\.\pipe\"));
    }

    #[test]
    fn unix_sockaddr_rejects_over_long_paths() {
        let long = "C:/".to_string() + &"x".repeat(120);
        let err = match sockaddr_un(Path::new(&long)) {
            Ok(_) => panic!("a 120-byte AF_UNIX path must be refused"),
            Err(err) => err,
        };
        assert_eq!(err.code, error_code::UNIX_SOCKET_UNSUPPORTED);
    }

    #[test]
    fn unix_sockaddr_is_nul_terminated_and_family_tagged() {
        let addr = sockaddr_un(Path::new("C:/tmp/x.sock")).expect("short path");
        assert_eq!(addr.sun_family, AF_UNIX);
        let used = "C:/tmp/x.sock".len();
        assert_eq!(addr.sun_path[used], 0);
        assert_eq!(&addr.sun_path[..used], b"C:/tmp/x.sock");
    }

    #[test]
    fn tc_036_hostile_session_cannot_escape_temp_root() {
        let root = crate::util::temp_root();
        for hostile in [
            "..",
            "..\\..\\evil",
            "../../evil",
            "../../../../Windows/System32",
            "a/b",
            "a\\b",
            "C:////Windows////Temp////x",
            "\\\\server\\share\\x",
            "x\u{0}y",
            "   ",
            &"z".repeat(200),
        ] {
            let dir = session_dir(hostile);
            assert!(
                dir.starts_with(&root),
                "session {hostile:?} escaped to {}",
                dir.display()
            );
            let name = dir.file_name().unwrap().to_string_lossy().to_string();
            assert!(!name.contains('/') && !name.contains('\\'), "{name}");
            assert!(!name.contains(".."), "{name}");
            assert!(name.len() <= "maestro-ipc-spike-".len() + 48, "{name}");
        }
    }

    #[test]
    fn tc_036_hostile_session_cannot_leave_the_pipe_namespace() {
        for hostile in ["..\\..\\evil", "a\\b", "..", "C:////x"] {
            let name = pipe_name(hostile);
            assert!(name.starts_with(r"\\.\pipe\maestro-ipc-spike-"), "{name}");
            let tail = name.trim_start_matches(r"\\.\pipe\maestro-ipc-spike-");
            assert!(!tail.contains('\\'), "{name}");
            assert!(!tail.contains(".."), "{name}");
        }
    }

    #[test]
    fn tc_036_hostile_session_cannot_escape_the_socket_directory() {
        let root = crate::util::temp_root();
        for hostile in ["..\\..\\evil", "../../x", "a/b"] {
            let sock = unix_path(hostile);
            assert!(sock.starts_with(&root), "{}", sock.display());
            let name = sock.file_name().unwrap().to_string_lossy().to_string();
            assert!(!name.contains('/') && !name.contains('\\'), "{name}");
            assert!(name.ends_with(".sock"), "{name}");
            assert!(sock.to_string_lossy().len() < 108, "AF_UNIX path limit");
        }
    }

    #[test]
    fn session_dir_is_under_temp_and_unique_per_session() {
        let a = session_dir("aaa");
        let b = session_dir("bbb");
        assert_ne!(a, b);
        assert!(a.starts_with(crate::util::temp_root()));
        assert!(a.to_string_lossy().contains("maestro-ipc-spike-aaa"));
    }
}
