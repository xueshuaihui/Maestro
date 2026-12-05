//! Round-trip latency measurement.
//!
//! A sample is one full `ping` request/response on an already-authenticated
//! single connection: client encodes a frame, writes it, the daemon parses,
//! answers, and the client parses the response. That is the number a caller
//! actually experiences, and it is identical for all three transports.

use serde_json::{json, Value};
use std::time::Instant;

use crate::client::Client;
use crate::transport::TransportError;

pub const DEFAULT_ROUNDS: usize = 200;

#[derive(Debug, Clone)]
pub struct LatencyStats {
    pub samples: usize,
    pub min_us: u64,
    pub max_us: u64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub mean_us: u64,
}

impl LatencyStats {
    /// Build stats from raw microsecond samples (unsorted input is fine).
    pub fn from_samples(samples: &[u64]) -> Option<Self> {
        if samples.is_empty() {
            return None;
        }
        let mut sorted = samples.to_vec();
        sorted.sort_unstable();
        let sum: u64 = sorted.iter().sum();
        Some(Self {
            samples: sorted.len(),
            min_us: sorted[0],
            max_us: *sorted.last().unwrap_or(&0),
            p50_us: percentile(&sorted, 50.0),
            p95_us: percentile(&sorted, 95.0),
            p99_us: percentile(&sorted, 99.0),
            mean_us: sum / sorted.len() as u64,
        })
    }

    pub fn to_json(&self) -> Value {
        json!({
            "status": "MEASURED",
            "samples": self.samples,
            "min_us": self.min_us,
            "max_us": self.max_us,
            "p50_us": self.p50_us,
            "p95_us": self.p95_us,
            "p99_us": self.p99_us,
            "mean_us": self.mean_us,
        })
    }
}

/// Nearest-rank percentile on a pre-sorted slice.
pub fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (p / 100.0 * sorted.len() as f64).ceil() as usize;
    let index = rank.saturating_sub(1).min(sorted.len() - 1);
    sorted[index]
}

/// One timed `ping` round-trip, in microseconds.
pub fn round_trip_us(client: &mut Client, correlation_id: &str) -> Result<u64, TransportError> {
    let start = Instant::now();
    let response = client.request("ping", correlation_id)?;
    let elapsed = start.elapsed().as_micros() as u64;
    if response.get("status").and_then(Value::as_str) != Some("ok") {
        return Err(TransportError::new(
            crate::error_code::BAD_FRAME,
            format!("ping returned {response}"),
        ));
    }
    Ok(elapsed)
}

/// Measure `rounds` sequential round-trips on one connection.
///
/// Sequential (not batched) so every sample is a genuine request/response pair
/// and no sample is inferred from a batch average.
pub fn measure(
    client: &mut Client,
    rounds: usize,
    prefix: &str,
) -> Result<LatencyStats, TransportError> {
    let mut samples = Vec::with_capacity(rounds);
    for index in 0..rounds {
        samples.push(round_trip_us(client, &format!("{prefix}-{index}"))?);
    }
    LatencyStats::from_samples(&samples).ok_or_else(|| {
        TransportError::new(
            crate::error_code::BAD_FRAME,
            "no latency samples were collected",
        )
    })
}

/// The canonical "not measured" shape: `samples=0` plus a reason.
pub fn not_measured(reason: &str) -> Value {
    json!({
        "status": "NOT_MEASURED",
        "samples": 0,
        "min_us": null,
        "max_us": null,
        "p50_us": null,
        "p95_us": null,
        "p99_us": null,
        "mean_us": null,
        "reason": reason,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_uses_nearest_rank() {
        let data: Vec<u64> = (1..=100).collect();
        assert_eq!(percentile(&data, 50.0), 50);
        assert_eq!(percentile(&data, 95.0), 95);
        assert_eq!(percentile(&data, 99.0), 99);
        assert_eq!(percentile(&data, 100.0), 100);
        assert_eq!(percentile(&[7], 99.0), 7);
        assert_eq!(percentile(&[], 50.0), 0);
    }

    #[test]
    fn stats_are_stable_for_a_known_sample_set() {
        let samples: Vec<u64> = vec![10, 20, 30, 40, 50];
        let stats = LatencyStats::from_samples(&samples).expect("stats");
        assert_eq!(stats.samples, 5);
        assert_eq!(stats.min_us, 10);
        assert_eq!(stats.max_us, 50);
        assert_eq!(stats.p50_us, 30);
        assert_eq!(stats.p95_us, 50);
        assert_eq!(stats.mean_us, 30);
        assert_eq!(stats.to_json()["status"], "MEASURED");
    }

    #[test]
    fn empty_sample_set_is_not_measured() {
        assert!(LatencyStats::from_samples(&[]).is_none());
        let payload = not_measured("transport unavailable");
        assert_eq!(payload["samples"], 0);
        assert_eq!(payload["status"], "NOT_MEASURED");
        assert_eq!(payload["reason"], "transport unavailable");
    }
}
