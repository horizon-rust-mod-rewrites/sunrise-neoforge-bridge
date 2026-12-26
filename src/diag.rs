//! Deduplicated warning logging and occurrence counters for protocol translation anomalies.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

fn counters() -> &'static Mutex<HashMap<String, usize>> {
    static COUNTERS: OnceLock<Mutex<HashMap<String, usize>>> = OnceLock::new();
    COUNTERS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn format_key(category: &str, key: &str) -> String {
    format!("{category}:{key}")
}

/// Record an occurrence of `(category, key)` and emit `message` to stderr only on the first
/// occurrence so repeated packets never flood logs.
pub fn warn_once(category: &str, key: &str, message: &str) {
    let full_key = format_key(category, key);
    let mut guard = counters().lock().unwrap_or_else(|e| e.into_inner());
    let entry = guard.entry(full_key).or_insert(0);
    *entry = entry.saturating_add(1);
    let is_first = *entry == 1;
    drop(guard);
    if is_first {
        eprintln!("[nf-bridge] {message}");
    }
}

/// Return the number of times `(category, key)` has been recorded.
#[allow(dead_code)]
pub fn count(category: &str, key: &str) -> usize {
    let full_key = format_key(category, key);
    let guard = counters().lock().unwrap_or_else(|e| e.into_inner());
    guard.get(&full_key).copied().unwrap_or(0)
}

/// Reset a single diagnostic counter key (for deterministic unit tests).
#[cfg(test)]
pub fn reset_key(category: &str, key: &str) {
    let full_key = format_key(category, key);
    let mut guard = counters().lock().unwrap_or_else(|e| e.into_inner());
    guard.remove(&full_key);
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
}
