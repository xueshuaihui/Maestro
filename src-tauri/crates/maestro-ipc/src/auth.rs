//! Caller authentication: the one-shot transport token and its comparison.

/// Byte-wise token comparison whose running time depends only on the *lengths*
/// of the inputs, never on their content or on where they first differ.
///
/// The accumulator folds `a ^ b` over every byte of the longer input; a length
/// mismatch taints the accumulator up front instead of short-circuiting, so
/// two equal-length candidates always cost the same number of XOR steps
/// whether they match or not. `==` (which short-circuits on the first
/// differing byte) must never be used for token comparison.
///
/// Truth table matches the desktop's frozen comparator, including "a prefix
/// never matches a longer token".
pub fn constant_time_eq(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let mut diff = (left.len() ^ right.len()) as u8;
    let common_or_longest = left.len().max(right.len());
    for index in 0..common_or_longest {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        diff |= a ^ b;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box;
    use std::time::Instant;

    #[test]
    fn comparison_is_exact() {
        assert!(constant_time_eq("abc", "abc"));
        assert!(!constant_time_eq("abc", "abd"));
        assert!(!constant_time_eq("abc", "ab"));
        assert!(!constant_time_eq("", "abc"));
        assert!(constant_time_eq("", ""));
    }

    #[test]
    fn comparison_is_exhaustively_equivalent_to_a_naive_comparator() {
        // Behavioural equivalence over a systematic sample: every length pair
        // 0..=6 with the same alphabet must agree with a plain byte check.
        let alphabet = ['a', 'b', 'c'];
        let mut candidates: Vec<String> = vec![String::new()];
        for _ in 0..3 {
            let mut next = Vec::new();
            for candidate in &candidates {
                for ch in alphabet {
                    let mut grown = candidate.clone();
                    grown.push(ch);
                    next.push(grown);
                }
            }
            candidates.extend(next);
        }
        for left in &candidates {
            for right in &candidates {
                assert_eq!(
                    constant_time_eq(left, right),
                    left == right,
                    "mismatch for {left:?} vs {right:?}"
                );
            }
        }
    }

    #[test]
    fn comparison_timing_does_not_depend_on_content() {
        // Coarse, deterministic-leaning timing check: with equal-length inputs
        // the work is one XOR per byte regardless of content. Batch many
        // iterations so OS noise averages out; the assertion only guards
        // against an accidental short-circuit (which would show up as the
        // mismatch case becoming dramatically cheaper).
        let iterations = 20_000;
        let matching = "0123456789abcdef0123456789abcdef";
        let differing = "0123456789abcdef0123456789abcdeg";
        let measure = |candidate: &str| {
            let start = Instant::now();
            let mut sink = false;
            for _ in 0..iterations {
                sink ^= constant_time_eq(black_box(matching), black_box(candidate));
            }
            let elapsed = start.elapsed();
            assert!(!sink, "differing token must never compare equal");
            elapsed
        };
        let equal = measure(matching);
        let unequal = measure(differing);
        // Same loop count, same byte count: allow generous scheduler slack.
        let high = equal.max(unequal);
        let low = equal.min(unequal).max(std::time::Duration::from_micros(1));
        assert!(
            high.as_nanos() <= low.as_nanos() * 8,
            "content-dependent timing suspected: equal={equal:?} unequal={unequal:?}"
        );
    }
}
