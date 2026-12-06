//! Ports (hexagonal boundaries). No implementations live here.
//!
//! Dependency-free by design (D-K7): a port that needs a crate is not a port,
//! it is an adapter decision leaking inward.

/// Wall clock boundary. Tests substitute a fixed clock instead of sleeping.
pub trait Clock {
    fn now_unix_ms(&self) -> i64;
}

/// Identity boundary. Idempotency keys and Run ids must be minted behind this
/// trait so tests can produce deterministic values.
pub trait IdGenerator {
    fn next_id(&self) -> String;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedClock(i64);
    impl Clock for FixedClock {
        fn now_unix_ms(&self) -> i64 {
            self.0
        }
    }

    struct SeqIds(std::cell::Cell<u32>);
    impl IdGenerator for SeqIds {
        fn next_id(&self) -> String {
            let next = self.0.get() + 1;
            self.0.set(next);
            format!("run-{next:04}")
        }
    }

    #[test]
    fn clock_is_injectable_without_sleeping() {
        let clock = FixedClock(1_700_000_000_000);
        assert_eq!(clock.now_unix_ms(), 1_700_000_000_000);
    }

    #[test]
    fn id_generator_is_deterministic_in_tests() {
        let ids = SeqIds(std::cell::Cell::new(0));
        assert_eq!(ids.next_id(), "run-0001");
        assert_eq!(ids.next_id(), "run-0002");
    }
}
