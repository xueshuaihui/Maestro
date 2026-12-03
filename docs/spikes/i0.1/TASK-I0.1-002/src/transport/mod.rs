//! Transport abstraction: UNIX domain socket, loopback TCP, and the Windows Named Pipe
//! placeholder that must stay explicitly unsupported off Windows.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::Duration;

/// Transport under comparison in this Spike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    /// UNIX domain socket. `AF_UNIX` is available on macOS and on Windows 10 1803+.
    Uds,
    /// TCP on `127.0.0.1` with an ephemeral port. Fallback when no local socket exists.
    Loopback,
    /// Windows Named Pipe. Not available on this OS; see `bind`.
    NamedPipe,
}

impl TransportKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uds => "uds",
            Self::Loopback => "loopback",
            Self::NamedPipe => "named_pipe",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "uds" => Ok(Self::Uds),
            "loopback" | "tcp" => Ok(Self::Loopback),
            "named-pipe" | "named_pipe" | "pipe" => Ok(Self::NamedPipe),
            other => Err(format!(
                "unknown transport '{other}' (expected uds, loopback or named-pipe)"
            )),
        }
    }
}

/// Peer identity of an accepted connection.
#[derive(Debug, Clone)]
pub struct PeerInfo {
    /// Effective UID of the peer when the transport exposes it (UDS only).
    pub uid: Option<u32>,
    pub gid: Option<u32>,
    /// PID of the peer when the OS can report it (macOS `LOCAL_PEERPID`).
    pub pid: Option<i32>,
    /// Human-readable peer address for logs (`uid=501` or `127.0.0.1:51234`).
    pub addr: String,
}

impl PeerInfo {
    /// Peer identity is only trustworthy when the kernel proves it.
    pub fn os_authenticated(&self) -> bool {
        self.uid.is_some()
    }
}

/// Listening socket.
#[derive(Debug)]
pub enum Listener {
    Unix(UnixListener),
    Tcp(TcpListener),
}

impl Listener {
    pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        match self {
            Self::Unix(l) => l.set_nonblocking(nonblocking),
            Self::Tcp(l) => l.set_nonblocking(nonblocking),
        }
    }
}

/// Bidirectional stream used by the framing layer.
#[derive(Debug)]
pub enum Stream {
    Unix(UnixStream),
    Tcp(TcpStream),
}

impl Stream {
    pub fn try_clone(&self) -> io::Result<Self> {
        match self {
            Self::Unix(s) => s.try_clone().map(Self::Unix),
            Self::Tcp(s) => s.try_clone().map(Self::Tcp),
        }
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        match self {
            Self::Unix(s) => s.set_read_timeout(timeout),
            Self::Tcp(s) => s.set_read_timeout(timeout),
        }
    }

    pub fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        match self {
            Self::Unix(s) => s.set_write_timeout(timeout),
            Self::Tcp(s) => s.set_write_timeout(timeout),
        }
    }

    pub fn shutdown(&self) -> io::Result<()> {
        match self {
            Self::Unix(s) => s.shutdown(std::net::Shutdown::Both),
            Self::Tcp(s) => s.shutdown(std::net::Shutdown::Both),
        }
    }

    /// UID/GID of the peer, where the OS can prove it from socket credentials.
    pub fn peer_credentials(&self) -> (Option<u32>, Option<u32>) {
        match self {
            Self::Unix(s) => {
                let (uid, gid) = get_peer_eid(s.as_raw_fd());
                (Some(uid), Some(gid))
            }
            // TCP on loopback carries no peer credential: any local process may connect.
            Self::Tcp(_) => (None, None),
        }
    }

    pub fn peer_pid(&self) -> Option<i32> {
        match self {
            Self::Unix(s) => get_peer_pid(s.as_raw_fd()),
            Self::Tcp(_) => None,
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Unix(s) => s.read(buf),
            Self::Tcp(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Unix(s) => s.write(buf),
            Self::Tcp(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Unix(s) => s.flush(),
            Self::Tcp(s) => s.flush(),
        }
    }
}

/// Bind a listener and return it with the endpoint string clients must dial.
///
/// For `Uds` the socket file is created with mode `0600`; the containing directory is the
/// caller's responsibility (`EndpointPolicy` enforces `0700`).
pub fn bind(kind: TransportKind, socket_path: &Path) -> io::Result<(Listener, String)> {
    match kind {
        TransportKind::Uds => {
            // `sun_path` is 104 bytes on macOS and 108 on Linux, NUL included. A longer
            // path fails deep inside `bind` with a misleading error, so fail early and say
            // exactly how much room is left.
            let path_len = socket_path.as_os_str().len();
            if path_len >= sun_path_limit() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "socket path is {path_len} bytes but the OS limit is {} (sun_path); \
                         use a shorter runtime directory",
                        sun_path_limit()
                    ),
                ));
            }
            // A stale socket from a crashed daemon must not block startup.
            if socket_path.exists() {
                let _ = std::fs::remove_file(socket_path);
            }
            let listener = UnixListener::bind(socket_path)?;
            std::fs::set_permissions(socket_path, std::fs::Permissions::from_mode(0o600))?;
            Ok((Listener::Unix(listener), socket_path.display().to_string()))
        }
        TransportKind::Loopback => {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            listener.set_nonblocking(false)?;
            let addr = listener.local_addr()?;
            Ok((Listener::Tcp(listener), addr.to_string()))
        }
        TransportKind::NamedPipe => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Windows Named Pipe binding is not implemented in this macOS Spike; \
             Windows 11 measurement is required and remains NOT_TESTED",
        )),
    }
}

/// Accept one connection and describe the peer.
///
/// BSD/macOS inherits `O_NONBLOCK` from the listening socket into the accepted socket, so
/// the accepted stream is explicitly switched back to blocking mode. Without this, every
/// read returns `EAGAIN` instead of waiting for the client's next frame.
pub fn accept(listener: &Listener) -> io::Result<(Stream, PeerInfo)> {
    match listener {
        Listener::Unix(l) => {
            let (stream, _addr) = l.accept()?;
            stream.set_nonblocking(false)?;
            // Credentials are read from the raw fd: the kernel owns this information.
            let fd = stream.as_raw_fd();
            let (uid, gid) = get_peer_eid(fd);
            let pid = get_peer_pid(fd);
            let addr = format!("uds:uid={uid}");
            let uid = (uid != u32::MAX).then_some(uid);
            let gid = (gid != u32::MAX).then_some(gid);
            Ok((Stream::Unix(stream), PeerInfo { uid, gid, pid, addr }))
        }
        Listener::Tcp(l) => {
            let (stream, addr) = l.accept()?;
            stream.set_nonblocking(false)?;
            Ok((
                Stream::Tcp(stream),
                PeerInfo {
                    uid: None,
                    gid: None,
                    pid: None,
                    addr: addr.to_string(),
                },
            ))
        }
    }
}

/// Connect a client to a previously advertised endpoint string.
pub fn connect(kind: TransportKind, endpoint: &str) -> io::Result<Stream> {
    match kind {
        TransportKind::Uds => UnixStream::connect(endpoint).map(Stream::Unix),
        TransportKind::Loopback => TcpStream::connect(endpoint).map(Stream::Tcp),
        TransportKind::NamedPipe => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Windows Named Pipe connect is not implemented in this macOS Spike",
        )),
    }
}

/// Effective UID of the current process.
pub fn current_uid() -> u32 {
    // `geteuid` cannot fail for a live process.
    unsafe { libc::geteuid() as u32 }
}

/// Size of `sockaddr_un.sun_path`, NUL included.
pub const fn sun_path_limit() -> usize {
    #[cfg(target_os = "macos")]
    {
        104
    }
    #[cfg(target_os = "linux")]
    {
        108
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        104
    }
}

#[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
fn get_peer_eid(fd: std::os::unix::io::RawFd) -> (u32, u32) {
    let mut uid: libc::uid_t = u32::MAX;
    let mut gid: libc::gid_t = u32::MAX;
    // SAFETY: `fd` is an open socket owned by this process for the duration of the call.
    let rc = unsafe { libc::getpeereid(fd, &mut uid, &mut gid) };
    if rc != 0 {
        return (u32::MAX, u32::MAX);
    }
    (uid as u32, gid as u32)
}

#[cfg(target_os = "linux")]
fn get_peer_eid(fd: std::os::unix::io::RawFd) -> (u32, u32) {
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: `fd` is an open socket and `cred` is a correctly sized out-parameter.
    let rc = unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut cred as *mut libc::ucred as *mut libc::c_void,
            &mut len,
        )
    };
    if rc != 0 {
        return (u32::MAX, u32::MAX);
    }
    (cred.uid, cred.gid)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "ios", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd")))]
fn get_peer_eid(_fd: std::os::unix::io::RawFd) -> (u32, u32) {
    (u32::MAX, u32::MAX)
}

#[cfg(target_os = "macos")]
fn get_peer_pid(fd: std::os::unix::io::RawFd) -> Option<i32> {
    const SOL_LOCAL: libc::c_int = 0;
    const LOCAL_PEERPID: libc::c_int = 0x002;
    let mut pid: libc::pid_t = 0;
    let mut len = std::mem::size_of::<libc::pid_t>() as libc::socklen_t;
    // SAFETY: `fd` is an open UNIX socket; `pid` is a correctly sized out-parameter.
    let rc = unsafe {
        libc::getsockopt(
            fd,
            SOL_LOCAL,
            LOCAL_PEERPID,
            &mut pid as *mut libc::pid_t as *mut libc::c_void,
            &mut len,
        )
    };
    if rc == 0 {
        Some(pid)
    } else {
        None
    }
}

#[cfg(not(target_os = "macos"))]
fn get_peer_pid(_fd: std::os::unix::io::RawFd) -> Option<i32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;

    #[test]
    fn uds_peer_credentials_report_current_uid() {
        let dir = std::env::temp_dir().join(format!(
            "maestro-ipc-spike-uds-{}",
            crate::util::random_hex(4)
        ));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("t.sock");
        let (listener, endpoint) = bind(TransportKind::Uds, &path).expect("bind");
        let handle = std::thread::spawn(move || {
            let (mut stream, peer) = accept(&listener).expect("accept");
            let mut line = String::new();
            let mut reader = io::BufReader::new(&mut stream);
            let _ = reader.read_line(&mut line);
            peer.uid
        });
        let mut client = connect(TransportKind::Uds, &endpoint).expect("connect");
        client.write_all(b"ping\n").expect("write");
        let peer_uid = handle.join().expect("join");
        assert_eq!(peer_uid, Some(current_uid()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn uds_socket_file_is_owner_only() {
        let dir = std::env::temp_dir().join(format!(
            "maestro-ipc-spike-mode-{}",
            crate::util::random_hex(4)
        ));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("t.sock");
        let (_listener, _) = bind(TransportKind::Uds, &path).expect("bind");
        let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn loopback_has_no_peer_credentials() {
        let (listener, endpoint) = bind(TransportKind::Loopback, Path::new("unused")).expect("bind");
        let handle = std::thread::spawn(move || {
            let (mut stream, peer) = accept(&listener).expect("accept");
            let mut buf = [0u8; 4];
            let _ = stream.read(&mut buf);
            peer.uid
        });
        let mut client = connect(TransportKind::Loopback, &endpoint).expect("connect");
        client.write_all(b"ping").expect("write");
        assert_eq!(handle.join().expect("join"), None);
    }

    #[test]
    fn named_pipe_is_unsupported_on_this_os() {
        let err = bind(TransportKind::NamedPipe, Path::new("/tmp/never")).expect_err("must fail");
        assert_eq!(err.kind(), io::ErrorKind::Unsupported);
    }

    #[test]
    fn overlong_socket_path_is_rejected_with_a_clear_error() {
        let long = format!("/tmp/{}.sock", "a".repeat(sun_path_limit()));
        let err = bind(TransportKind::Uds, Path::new(&long)).expect_err("must fail");
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("sun_path"));
    }
}
