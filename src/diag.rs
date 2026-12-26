//! Deduplicated warning logging and occurrence counters for protocol translation anomalies.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const MAX_DIAG_ENTRIES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecordOutcome {
    First,
    Repeated,
    OverflowFirst,
    OverflowSuppressed,
}

struct DiagStore {
    counters: HashMap<String, usize>,
    overflow_count: usize,
}

impl DiagStore {
    fn new() -> Self {
        Self {
            counters: HashMap::new(),
            overflow_count: 0,
        }
    }

    fn record(&mut self, full_key: String, max_entries: usize) -> RecordOutcome {
        if let Some(entry) = self.counters.get_mut(&full_key) {
            *entry = entry.saturating_add(1);
            return RecordOutcome::Repeated;
        }
        if self.counters.len() < max_entries {
            self.counters.insert(full_key, 1);
            return RecordOutcome::First;
        }
        self.overflow_count = self.overflow_count.saturating_add(1);
        if self.overflow_count == 1 {
            RecordOutcome::OverflowFirst
        } else {
            RecordOutcome::OverflowSuppressed
        }
    }
}

fn counters() -> &'static Mutex<DiagStore> {
    static COUNTERS: OnceLock<Mutex<DiagStore>> = OnceLock::new();
    COUNTERS.get_or_init(|| Mutex::new(DiagStore::new()))
}

fn format_key(category: &str, key: &str) -> String {
    format!("{category}:{key}")
}

/// Record an occurrence of `(category, key)` and emit `message` to stderr only on the first
/// occurrence so repeated packets never flood logs.
pub fn warn_once(category: &str, key: &str, message: &str) {
    let full_key = format_key(category, key);
    let mut guard = counters().lock().unwrap_or_else(|e| e.into_inner());
    let outcome = guard.record(full_key, MAX_DIAG_ENTRIES);
    drop(guard);
    match outcome {
        RecordOutcome::First => eprintln!("[nf-bridge] {message}"),
        RecordOutcome::OverflowFirst => eprintln!(
            "[nf-bridge] diagnostic key table reached capacity ({MAX_DIAG_ENTRIES}); suppressing distinct-key tracking for further new anomalies"
        ),
        RecordOutcome::Repeated | RecordOutcome::OverflowSuppressed => {}
    }
}

/// Return the number of times `(category, key)` has been recorded.
#[allow(dead_code)]
pub fn count(category: &str, key: &str) -> usize {
    let full_key = format_key(category, key);
    let guard = counters().lock().unwrap_or_else(|e| e.into_inner());
    guard.counters.get(&full_key).copied().unwrap_or(0)
}

/// Reset a single diagnostic counter key (for deterministic unit tests).
#[cfg(test)]
pub fn reset_key(category: &str, key: &str) {
    let full_key = format_key(category, key);
    let mut guard = counters().lock().unwrap_or_else(|e| e.into_inner());
    guard.counters.remove(&full_key);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warn_once_counts_and_resets_cleanly() {
        let cat = "diag_unit_test";
        let key = "sample_key";
        reset_key(cat, key);
        assert_eq!(count(cat, key), 0);

        warn_once(cat, key, "first warning");
        warn_once(cat, key, "second warning (suppressed)");
        warn_once(cat, key, "third warning (suppressed)");
        assert_eq!(count(cat, key), 3);

        reset_key(cat, key);
        assert_eq!(count(cat, key), 0);
    }

    #[test]
    fn diag_store_bounds_distinct_keys_and_logs_overflow_once() {
        let mut store = DiagStore::new();
        assert_eq!(store.record("cat:a".into(), 2), RecordOutcome::First);
        assert_eq!(store.record("cat:a".into(), 2), RecordOutcome::Repeated);
        assert_eq!(store.record("cat:b".into(), 2), RecordOutcome::First);
        assert_eq!(store.counters.len(), 2);

        // Existing keys still increment when at capacity.
        assert_eq!(store.record("cat:b".into(), 2), RecordOutcome::Repeated);
        assert_eq!(store.counters.get("cat:b").copied(), Some(2));

        // New keys past capacity are not inserted and emit overflow warning once.
        assert_eq!(
            store.record("cat:c".into(), 2),
            RecordOutcome::OverflowFirst
        );
        assert_eq!(
            store.record("cat:d".into(), 2),
            RecordOutcome::OverflowSuppressed
        );
        assert_eq!(store.counters.len(), 2);
        assert!(!store.counters.contains_key("cat:c"));
        assert!(!store.counters.contains_key("cat:d"));
        assert_eq!(store.overflow_count, 2);
    }
}
