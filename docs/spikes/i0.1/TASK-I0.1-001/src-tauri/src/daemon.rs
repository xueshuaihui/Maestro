//! Minimal supervisor for the spike daemon child process.
//!
//! The spike does not implement a real Maestro Daemon; it only needs a process that can be
//! started with the desktop shell, restarted after a crash, and stopped on explicit quit, so the
//! lifecycle behaviour can be observed and recorded as evidence.

use std::fs::OpenOptions;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

pub struct DaemonSupervisor {
    child: Child,
    heartbeat: PathBuf,
    log_path: PathBuf,
    restarts: u32,
}

impl DaemonSupervisor {
    pub fn start(spike_root: &Path, heartbeat: PathBuf, log_path: PathBuf) -> io::Result<Self> {
        let script = spike_root.join("app").join("daemon-child.mjs");
        let _ = std::fs::remove_file(&heartbeat);
        let out = OpenOptions::new().create(true).append(true).open(&log_path)?;
        let err = out.try_clone()?;
        let child = Command::new("node")
            .arg(script)
            .arg("--heartbeat")
            .arg(&heartbeat)
            .stdout(Stdio::from(out))
            .stderr(Stdio::from(err))
            .spawn()?;
        Ok(Self { child, heartbeat, log_path, restarts: 0 })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn restarts(&self) -> u32 {
        self.restarts
    }

    pub fn log_path(&self) -> &Path {
        &self.log_path
    }

    pub fn heartbeat_age(&self) -> Option<Duration> {
        let meta = std::fs::metadata(&self.heartbeat).ok()?;
        let modified = meta.modified().ok()?;
        SystemTime::now().duration_since(modified).ok()
    }

    /// Sequence number of the most recent beat, read from the heartbeat file.
    pub fn heartbeat_seq(&self) -> Option<u64> {
        let raw = std::fs::read_to_string(&self.heartbeat).ok()?;
        let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
        value.get("seq")?.as_u64()
    }

    /// Waits until the child has written at least `min_seq` beats.
    ///
    /// A single file write only proves the process started; requiring two beats proves the
    /// heartbeat is actually being refreshed over time.
    pub fn wait_for_heartbeat(&self, timeout: Duration) -> bool {
        let deadline = SystemTime::now() + timeout;
        while SystemTime::now() < deadline {
            if self.heartbeat_seq().map(|seq| seq >= 2).unwrap_or(false) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    /// Simulate a crash: kill the child without any graceful shutdown.
    pub fn crash(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    pub fn restart(&mut self, spike_root: &Path) -> io::Result<u32> {
        self.stop();
        let next = Self::start(spike_root, self.heartbeat.clone(), self.log_path.clone())?;
        self.child = next.child;
        self.restarts += 1;
        Ok(self.child.id())
    }

    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.heartbeat);
    }
}
