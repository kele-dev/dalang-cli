//! The automatic choice of a worker (`auto`). It is rules, not a model, so it costs no
//! tokens. [`choose`] narrows the candidates step by step, in the order of the rules in
//! the PRD (decision 2). There is no combined comparator: each step keeps the candidates
//! that pass it.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::catalog::CatalogWorker;
use crate::error::{ErrorKind, MandorError};
use crate::spec::{AuthMode, TaskKind};

/// Fewer finished tasks of a kind than this: the worker is not judged yet.
pub const JUDGED_AFTER: u64 = 5;
/// How far back the history goes.
pub const HISTORY_DAYS: i64 = 14;

/// How one worker did with one kind of task, over the history window.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct History {
    pub passed: u64,
    pub failed: u64,
    /// Average per task, in USD. `None` when a task had no known cost.
    pub cost_usd: Option<f64>,
}

impl History {
    fn finished(&self) -> u64 {
        self.passed + self.failed
    }

    /// The pass rate in steps of 10 points (0 to 10). A worker that is not judged yet
    /// counts as 10.
    fn pass_step(&self) -> u64 {
        let n = self.finished();
        if n < JUDGED_AFTER {
            return 10;
        }
        (self.passed * 20 + n) / (2 * n)
    }

    /// Judged and passing less than half of its tasks.
    fn keeps_failing(&self) -> bool {
        self.finished() >= JUDGED_AFTER && self.pass_step() < 5
    }
}

/// One worker of the catalog, with its state now and its history.
#[derive(Debug, Clone)]
pub struct Candidate<'a> {
    pub worker: &'a CatalogWorker,
    /// Why it cannot run now. `None` when it is ready.
    pub blocked: Option<String>,
    pub history: History,
}

/// Why `auto` took a worker. Stored in `result.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    pub worker: String,
    pub tier: u8,
    pub reason: String,
}

/// The index of the chosen candidate, and why. Candidates are in catalog order.
pub fn choose(
    kind: TaskKind,
    min_tier: u8,
    candidates: &[Candidate<'_>],
) -> Result<(usize, Route), MandorError> {
    // Rule 1: the kind, at least the lowest tier, and ready.
    let mut left: Vec<usize> = (0..candidates.len())
        .filter(|&i| {
            let c = &candidates[i];
            c.worker.good_at.contains(&kind) && c.worker.tier >= min_tier && c.blocked.is_none()
        })
        .collect();
    let Some(&first) = left.first() else {
        return Err(no_worker(kind, min_tier, candidates));
    };

    // Rule 2: leave out the workers that keep failing, unless that leaves nobody.
    let failing: Vec<usize> = left
        .iter()
        .copied()
        .filter(|&i| candidates[i].history.keeps_failing())
        .collect();
    let mut left_out: Vec<usize> = Vec::new();
    if !failing.is_empty() && failing.len() < left.len() {
        left.retain(|i| !failing.contains(i));
        left_out = failing;
    }

    // Rule 3: only the lowest tier that is left.
    let lowest = left
        .iter()
        .map(|&i| candidates[i].worker.tier)
        .min()
        .unwrap_or_default();
    left.retain(|&i| candidates[i].worker.tier == lowest);

    // Rule 4: the best pass rate, in steps of 10 points.
    let best = left
        .iter()
        .map(|&i| candidates[i].history.pass_step())
        .max()
        .unwrap_or_default();
    left.retain(|&i| candidates[i].history.pass_step() == best);

    // Rule 5: a subscription login first; then the lowest cost, only when every
    // worker still equal has a known cost.
    if left
        .iter()
        .any(|&i| candidates[i].worker.auth == AuthMode::Subscription)
    {
        left.retain(|&i| candidates[i].worker.auth == AuthMode::Subscription);
    }
    let mut pick = left.first().copied().unwrap_or(first);
    if left
        .iter()
        .all(|&i| candidates[i].history.cost_usd.is_some())
    {
        let cost = |i: usize| candidates[i].history.cost_usd.unwrap_or(f64::INFINITY);
        pick = left.iter().copied().fold(pick, |best, i| {
            if cost(i).total_cmp(&cost(best)) == Ordering::Less {
                i
            } else {
                best
            }
        });
    }

    // Rule 6: the first in catalog order, which is `pick` (left keeps catalog order).
    let c = &candidates[pick];
    let left_out: Vec<String> = left_out
        .iter()
        .map(|&i| {
            let h = candidates[i].history;
            format!(
                "{} (passed {} of {})",
                candidates[i].worker.id,
                h.passed,
                h.finished()
            )
        })
        .collect();
    let mut reason = describe(kind, c.worker, &c.history);
    if !left_out.is_empty() {
        reason.push_str("; left out ");
        reason.push_str(&left_out.join(", "));
    }
    let route = Route {
        worker: c.worker.id.clone(),
        tier: c.worker.tier,
        reason,
    };
    Ok((pick, route))
}

/// The reason for one chosen worker, without the workers left out.
fn describe(kind: TaskKind, worker: &CatalogWorker, h: &History) -> String {
    let n = h.finished();
    let history = if n == 0 {
        format!("no {kind} tasks in the last {HISTORY_DAYS} days")
    } else {
        format!(
            "passed {} of {n} {kind} tasks in the last {HISTORY_DAYS} days",
            h.passed
        )
    };
    let cost = match h.cost_usd {
        Some(usd) if worker.auth == AuthMode::ApiKey && n > 0 => {
            format!(", about ${usd:.4} per task")
        }
        _ => String::new(),
    };
    format!("tier {}, {history}{cost}", worker.tier)
}

/// The error when no candidate can take the task. Each worker gives its first reason, in
/// the order good_at, tier, blocked.
fn no_worker(kind: TaskKind, min_tier: u8, candidates: &[Candidate<'_>]) -> MandorError {
    let parts: Vec<String> = candidates
        .iter()
        .map(|c| {
            let w = c.worker;
            if !w.good_at.contains(&kind) {
                format!("{} is not set up for it (good_at)", w.id)
            } else if w.tier < min_tier {
                format!(
                    "{} is tier {}, below the lowest tier for {kind} ({min_tier})",
                    w.id, w.tier
                )
            } else {
                format!("{}: {}", w.id, c.blocked.as_deref().unwrap_or("not ready"))
            }
        })
        .collect();
    let article = if matches!(kind, TaskKind::Explore | TaskKind::Edit) {
        "an"
    } else {
        "a"
    };
    MandorError::new(
        ErrorKind::NoWorker,
        format!(
            "no worker in the catalog can take {article} {kind} task: {}. Change the catalog in config.toml or name a worker",
            parts.join("; ")
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::CliId;

    fn worker(id: &str, tier: u8, good_at: &[TaskKind]) -> CatalogWorker {
        CatalogWorker {
            id: id.to_string(),
            cli: CliId::Codex,
            model: None,
            tier,
            auth: AuthMode::ApiKey,
            good_at: good_at.to_vec(),
            price: None,
        }
    }

    fn history(passed: u64, failed: u64) -> History {
        History {
            passed,
            failed,
            cost_usd: None,
        }
    }

    fn cand(worker: &CatalogWorker, history: History) -> Candidate<'_> {
        Candidate {
            worker,
            blocked: None,
            history,
        }
    }

    /// Chooses for explore with the lowest tier 1, and returns the id and the route.
    fn explore(candidates: &[Candidate<'_>]) -> (String, Route) {
        let (i, route) = choose(TaskKind::Explore, 1, candidates).expect("a worker is chosen");
        assert_eq!(candidates[i].worker.id, route.worker);
        (route.worker.clone(), route)
    }

    #[test]
    fn rule_1_keeps_only_workers_that_list_the_kind() {
        let review = worker("review-only", 1, &[TaskKind::Review]);
        let explorer = worker("explorer", 1, &[TaskKind::Explore]);
        let c = [cand(&review, history(0, 0)), cand(&explorer, history(0, 0))];
        assert_eq!(explore(&c).0, "explorer");
    }

    #[test]
    fn rule_1_keeps_only_the_lowest_tier_of_the_kind() {
        let cheap = worker("cheap", 1, &[TaskKind::Explore]);
        let mid = worker("mid", 2, &[TaskKind::Explore]);
        let c = [cand(&cheap, history(0, 0)), cand(&mid, history(0, 0))];
        let (i, route) = choose(TaskKind::Explore, 2, &c).expect("a worker is chosen");
        assert_eq!(c[i].worker.id, "mid");
        assert_eq!(route.tier, 2);
    }

    #[test]
    fn rule_1_a_blocked_worker_in_the_lowest_tier_moves_up() {
        let cheap = worker("cheap", 1, &[TaskKind::Explore]);
        let mid = worker("mid", 2, &[TaskKind::Explore]);
        let top = worker("top", 3, &[TaskKind::Explore]);
        let mut blocked = cand(&cheap, history(0, 0));
        blocked.blocked = Some("no key".to_string());
        let c = [
            blocked,
            cand(&mid, history(0, 0)),
            cand(&top, history(0, 0)),
        ];
        let (i, route) = choose(TaskKind::Explore, 1, &c).expect("a worker is chosen");
        assert_eq!(c[i].worker.id, "mid");
        assert_eq!(route.tier, 2);
    }

    #[test]
    fn rule_2_four_failures_of_four_are_not_judged() {
        let cheap = worker("cheap", 1, &[TaskKind::Explore]);
        let mid = worker("mid", 2, &[TaskKind::Explore]);
        let c = [cand(&cheap, history(0, 4)), cand(&mid, history(4, 0))];
        let (id, route) = explore(&c);
        assert_eq!(id, "cheap");
        assert_eq!(
            route.reason,
            "tier 1, passed 0 of 4 explore tasks in the last 14 days"
        );
    }

    #[test]
    fn rule_2_five_failures_of_five_move_the_task_up_a_tier() {
        let cheap = worker("cheap", 1, &[TaskKind::Explore]);
        let mid = worker("mid", 2, &[TaskKind::Explore]);
        let c = [cand(&cheap, history(0, 5)), cand(&mid, history(0, 0))];
        let (id, route) = explore(&c);
        assert_eq!(id, "mid");
        assert_eq!(
            route.reason,
            "tier 2, no explore tasks in the last 14 days; left out cheap (passed 0 of 5)"
        );
    }

    #[test]
    fn rule_2_when_every_worker_keeps_failing_one_is_still_chosen() {
        let cheap = worker("cheap", 1, &[TaskKind::Explore]);
        let mid = worker("mid", 2, &[TaskKind::Explore]);
        let c = [cand(&cheap, history(0, 5)), cand(&mid, history(0, 5))];
        let (id, route) = explore(&c);
        assert_eq!(id, "cheap");
        assert_eq!(
            route.reason,
            "tier 1, passed 0 of 5 explore tasks in the last 14 days"
        );
    }

    #[test]
    fn rule_4_the_best_pass_rate_wins() {
        let first = worker("first", 1, &[TaskKind::Explore]);
        let second = worker("second", 1, &[TaskKind::Explore]);
        let c = [cand(&first, history(6, 4)), cand(&second, history(9, 1))];
        assert_eq!(explore(&c).0, "second");
    }

    #[test]
    fn rule_4_ninety_five_and_hundred_percent_tie_so_the_cheaper_wins() {
        let cheap = worker("cheap", 1, &[TaskKind::Explore]);
        let steady = worker("steady", 1, &[TaskKind::Explore]);
        let mut a = cand(&cheap, history(19, 1));
        a.history.cost_usd = Some(0.02);
        let mut b = cand(&steady, history(5, 0));
        b.history.cost_usd = Some(0.01);
        let c = [a, b];
        let (id, route) = explore(&c);
        assert_eq!(id, "steady");
        assert_eq!(
            route.reason,
            "tier 1, passed 5 of 5 explore tasks in the last 14 days, about $0.0100 per task"
        );
    }

    #[test]
    fn rule_5_a_subscription_comes_before_a_known_cost() {
        let cheap = worker("cheap", 1, &[TaskKind::Explore]);
        let mut sub = worker("sub", 1, &[TaskKind::Explore]);
        sub.auth = AuthMode::Subscription;
        let mut a = cand(&cheap, history(0, 0));
        a.history.cost_usd = Some(0.01);
        let c = [a, cand(&sub, history(0, 0))];
        let (id, route) = explore(&c);
        assert_eq!(id, "sub");
        assert_eq!(route.reason, "tier 1, no explore tasks in the last 14 days");
    }

    #[test]
    fn rule_5_one_unknown_cost_means_catalog_order() {
        let first = worker("first", 1, &[TaskKind::Explore]);
        let second = worker("second", 1, &[TaskKind::Explore]);
        let mut b = cand(&second, history(0, 0));
        b.history.cost_usd = Some(0.01);
        let c = [cand(&first, history(0, 0)), b];
        assert_eq!(explore(&c).0, "first");
    }

    #[test]
    fn no_worker_error_lists_every_candidate_with_its_first_reason() {
        let haiku = worker("claude-haiku", 1, &[TaskKind::Explore]);
        let cheap = worker("cheap", 1, &[TaskKind::Review]);
        let codex = worker("codex", 2, &[TaskKind::Review]);
        let mut blocked = cand(&codex, history(0, 0));
        blocked.blocked = Some("needs OPENAI_API_KEY".to_string());
        let c = [
            cand(&haiku, history(0, 0)),
            cand(&cheap, history(0, 0)),
            blocked,
        ];
        let err = choose(TaskKind::Review, 2, &c).expect_err("nobody can take it");
        assert_eq!(err.kind, ErrorKind::NoWorker);
        assert_eq!(
            err.message,
            "no worker in the catalog can take a review task: claude-haiku is not set up for it (good_at); cheap is tier 1, below the lowest tier for review (2); codex: needs OPENAI_API_KEY. Change the catalog in config.toml or name a worker"
        );
    }
}
