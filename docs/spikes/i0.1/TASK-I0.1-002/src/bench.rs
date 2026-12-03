//! Round-trip latency measurement for the two usable transports.
//!
//! Measurement method: one authenticated connection, `warmup` unmeasured calls, then
//! `iterations` serialized `system.getVersion` round trips. No sleeps, no mocks — every
//! sample is a real write+read on a real kernel socket.

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::client::Client;
use crate::server::{Daemon, ServerConfig};
use crate::transport::TransportKind;

/// Latency summary in microseconds.
#[derive(Debug, Clone)]
pub struct LatencyStats {
    pub samples: usize,
    pub min_us: f64,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    pub mean_us: f64,
}

impl LatencyStats {
    pub fn from_durations(mut values: Vec<Duration>) -> Self {
        if values.is_empty() {
            return Self {
                samples: 0,
                min_us: 0.0,
                p50_us: 0.0,
                p95_us: 0.0,
                p99_us: 0.0,
                max_us: 0.0,
                mean_us: 0.0,
            };
        }
        values.sort_unstable();
        let to_us = |d: Duration| d.as_secs_f64() * 1_000_000.0;
        let at = |q: f64| -> f64 {
            let idx = ((values.len() as f64 * q).ceil() as usize).clamp(1, values.len()) - 1;
            to_us(values[idx])
        };
        let mean = values.iter().map(|d| d.as_secs_f64()).sum::<f64>() / values.len() as f64 * 1e6;
        Self {
            samples: values.len(),
            min_us: to_us(values[0]),
            p50_us: at(0.50),
            p95_us: at(0.95),
            p99_us: at(0.99),
            max_us: to_us(*values.last().expect("non-empty")),
            mean_us: mean,
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "samples": self.samples,
            "min_us": round2(self.min_us),
            "p50_us": round2(self.p50_us),
            "p95_us": round2(self.p95_us),
            "p99_us": round2(self.p99_us),
            "max_us": round2(self.max_us),
            "mean_us": round2(self.mean_us),
        })
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Result of one transport benchmark.
#[derive(Debug, Clone)]
pub struct BenchOutcome {
    pub transport: &'static str,
    pub connect_and_auth: LatencyStats,
    pub command_rpc: LatencyStats,
    pub iterations: usize,
    pub end_to_end_us: f64,
}

impl BenchOutcome {
    pub fn to_json(&self) -> Value {
        json!({
            "transport": self.transport,
            "iterations": self.iterations,
            "connect_and_auth": self.connect_and_auth.to_json(),
            "command_rpc_system_get_version": self.command_rpc.to_json(),
            "samples_metadata": {
                "metric": "single-process client <-> in-process daemon over a real kernel socket",
                "iteration_style": "serialized request/response, one connection",
                "cpu_note": "client and daemon share one process, so this is an upper-bound-friendly measurement"
            }
        })
    }
}

/// Run the benchmark for one transport inside a temporary runtime directory.
pub fn benchmark(
    transport: TransportKind,
    runtime_dir: &Path,
    iterations: usize,
    warmup: usize,
    auth_samples: usize,
) -> Result<BenchOutcome, String> {
    let mut config = ServerConfig::new(transport, runtime_dir.to_path_buf());
    // Long TTL: the benchmark must not measure token expiry by accident.
    config.token_ttl = Duration::from_secs(3_600);
    let mut daemon = Daemon::start(&config).map_err(|e| e.to_string())?;

    let mut connect_samples = Vec::with_capacity(auth_samples);
    for _ in 0..auth_samples {
        let started = Instant::now();
        let mut client = Client::connect(&daemon.handshake).map_err(|e| e.to_string())?;
        client
            .authenticate(&daemon.handshake.token)
            .map_err(|e| e.to_string())?;
        connect_samples.push(started.elapsed());
    }

    let mut client = Client::connect(&daemon.handshake).map_err(|e| e.to_string())?;
    client
        .authenticate(&daemon.handshake.token)
        .map_err(|e| e.to_string())?;
    client
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;

    for _ in 0..warmup {
        client
            .call("system.getVersion", json!({}))
            .map_err(|e| e.to_string())?;
    }

    let mut samples = Vec::with_capacity(iterations);
    let total_started = Instant::now();
    for _ in 0..iterations {
        let started = Instant::now();
        client
            .call("system.getVersion", json!({}))
            .map_err(|e| e.to_string())?;
        samples.push(started.elapsed());
    }
    let end_to_end = total_started.elapsed();

    let outcome = BenchOutcome {
        transport: transport.as_str(),
        connect_and_auth: LatencyStats::from_durations(connect_samples),
        command_rpc: LatencyStats::from_durations(samples),
        iterations,
        end_to_end_us: round2(end_to_end.as_secs_f64() * 1e6),
    };

    daemon.stop();
    Ok(outcome)
}
