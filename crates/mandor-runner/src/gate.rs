//! Keeps tasks that write from running at the same time on the same files.
//!
//! Two tasks that write in one repository run side by side only when their scopes are
//! clearly apart (see [`mandor_core::scope::overlap`]); otherwise the later one waits
//! until the earlier one has finished and its changes are applied, so it starts from
//! them. The gate covers this Mandor process (the app, or one MCP server); tasks started
//! by another process can still end in a conflict, which apply reports without
//! overwriting anything.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use tokio::sync::Notify;

#[derive(Debug)]
struct Slot {
    id: u64,
    repo: PathBuf,
    scope: Vec<String>,
}

#[derive(Debug, Default)]
struct Gate {
    slots: Mutex<(u64, Vec<Slot>)>,
    changed: Notify,
}

fn gate() -> &'static Gate {
    static GATE: OnceLock<Gate> = OnceLock::new();
    GATE.get_or_init(Gate::default)
}

/// Held while a task that writes runs; dropping it lets waiting tasks go.
#[derive(Debug)]
pub(crate) struct GateGuard {
    id: u64,
}

impl Drop for GateGuard {
    fn drop(&mut self) {
        let g = gate();
        let mut slots = g.slots.lock().unwrap_or_else(|e| e.into_inner());
        slots.1.retain(|s| s.id != self.id);
        drop(slots);
        g.changed.notify_waiters();
    }
}

/// The scope of a task as repository paths: each pattern under the task's folder
/// (`prefix`), and the folder itself when the scope is empty.
pub(crate) fn repo_scope(prefix: &str, scope: &[String]) -> Vec<String> {
    let base = prefix.trim_end_matches('/');
    if scope.is_empty() {
        return if base.is_empty() {
            vec![]
        } else {
            vec![base.to_string()]
        };
    }
    scope
        .iter()
        .map(|p| {
            if base.is_empty() {
                p.clone()
            } else {
                format!("{base}/{p}")
            }
        })
        .collect()
}

/// Waits until no running task in `repo` has a scope that overlaps `scope`, then takes a
/// place. Returns at once when the scopes are apart.
pub(crate) async fn acquire(repo: PathBuf, scope: Vec<String>) -> GateGuard {
    let g = gate();
    loop {
        let notified = g.changed.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        {
            let mut slots = g.slots.lock().unwrap_or_else(|e| e.into_inner());
            let busy = slots
                .1
                .iter()
                .any(|s| s.repo == repo && mandor_core::scope::overlap(&s.scope, &scope));
            if !busy {
                slots.0 += 1;
                let id = slots.0;
                slots.1.push(Slot {
                    id,
                    repo: repo.clone(),
                    scope: scope.clone(),
                });
                return GateGuard { id };
            }
        }
        notified.await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn scopes_become_repository_paths() {
        assert_eq!(repo_scope("", &[]), Vec::<String>::new());
        assert_eq!(repo_scope("app/", &[]), vec!["app".to_string()]);
        assert_eq!(
            repo_scope("app/", &["src/**".to_string()]),
            vec!["app/src/**".to_string()]
        );
    }

    #[tokio::test]
    async fn overlapping_scopes_wait_and_apart_ones_do_not() {
        let repo = PathBuf::from("/gate-test-repo");
        let first = acquire(repo.clone(), vec!["src/auth".into()]).await;
        // Apart: goes at once.
        let apart = tokio::time::timeout(
            Duration::from_secs(1),
            acquire(repo.clone(), vec!["docs".into()]),
        )
        .await
        .expect("apart scopes do not wait");
        // Overlapping: waits until the first is dropped.
        let waiter = tokio::spawn(acquire(repo.clone(), vec!["src".into()]));
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!waiter.is_finished());
        drop(first);
        let second = tokio::time::timeout(Duration::from_secs(2), waiter)
            .await
            .expect("released")
            .expect("join");
        // Another repository never waits.
        let other = tokio::time::timeout(
            Duration::from_secs(1),
            acquire(PathBuf::from("/gate-test-other"), vec![]),
        )
        .await
        .expect("other repo");
        drop((apart, second, other));
    }
}
