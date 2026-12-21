//! Test helpers for Dalang CLI. Not published.
//!
//! - `testworker`: a worker that builds a process tree (child and grandchild) where every
//!   process writes a heartbeat file, plus modes for silence, chatter, big lines and env.
//! - `fakecli`: copied to a temp folder as `claude` or `codex`; prints a fixture, records
//!   its arguments, the names of its environment variables and its stdin.

use std::path::Path;
use std::time::{Duration, Instant};

/// Reads a heartbeat counter written by `testworker`, or `None` if not there yet.
pub fn heartbeat(dir: &Path, role: &str) -> Option<u64> {
    std::fs::read_to_string(dir.join(format!("{role}.hb")))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Waits until every role has written at least one heartbeat.
pub fn wait_for_heartbeats(dir: &Path, roles: &[&str], limit: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if roles.iter().all(|r| heartbeat(dir, r).is_some()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// True if none of the heartbeats move during `window`.
pub fn heartbeats_stopped(dir: &Path, roles: &[&str], window: Duration) -> bool {
    let before: Vec<_> = roles.iter().map(|r| heartbeat(dir, r)).collect();
    std::thread::sleep(window);
    let after: Vec<_> = roles.iter().map(|r| heartbeat(dir, r)).collect();
    before == after
}
