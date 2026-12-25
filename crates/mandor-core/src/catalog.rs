//! The worker catalog: the workers `auto` may choose from, and the lowest tier per kind of
//! task. It is the built-in list unless `config.toml` replaces it.
//!
//! This module does no IO. The caller reads the file and passes its text to
//! [`Catalog::parse`]. Errors are one line each, and name only the worker or the setting
//! they are about.

use serde::{Deserialize, Serialize};

use crate::error::{ErrorKind, MandorError};
use crate::policy::{SubscriptionRule, policy_for};
use crate::spec::{AuthMode, CliId, TaskKind, validate_model};
use crate::tokens::TokenSplit;

/// The file name, in the Mandor config folder.
pub const CONFIG_FILE: &str = "config.toml";

/// Most workers a catalog may list.
pub const MAX_WORKERS: usize = 32;

/// USD per one million tokens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    pub input: f64,
    pub output: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_input: Option<f64>,
}

impl Price {
    /// The cost of one run in USD. `None` unless the run reported both input and output.
    pub fn cost(&self, tokens: &TokenSplit) -> Option<f64> {
        let input = tokens.input?;
        let output = tokens.output?;
        let written = tokens.cache_write.unwrap_or(0);
        let read = tokens.cache_read.unwrap_or(0);
        let cached = self.cached_input.unwrap_or(self.input);
        let total = (input + written) as f64 * self.input
            + read as f64 * cached
            + output as f64 * self.output;
        Some(total / 1_000_000.0)
    }
}

/// One worker the router may choose.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogWorker {
    pub id: String,
    pub cli: CliId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub tier: u8,
    #[serde(default = "default_auth")]
    pub auth: AuthMode,
    pub good_at: Vec<TaskKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<Price>,
}

fn default_auth() -> AuthMode {
    AuthMode::ApiKey
}

/// Where a setting came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueSource {
    BuiltIn,
    ConfigFile,
}

/// The lowest tier for one kind of task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct KindTier {
    pub kind: TaskKind,
    pub tier: u8,
    pub source: ValueSource,
}

/// The workers and the lowest tier per kind.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Catalog {
    pub workers: Vec<CatalogWorker>,
    pub workers_source: ValueSource,
    /// One entry per kind, in [`TaskKind::ALL`] order.
    pub min_tiers: Vec<KindTier>,
    /// The most runs one task may have, from `[router] max_runs`; 1 turns the ladder off.
    pub max_runs: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    #[serde(default)]
    router: RawRouter,
    #[serde(default)]
    workers: Option<Vec<CatalogWorker>>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawRouter {
    #[serde(default)]
    min_tier: RawMinTier,
    max_runs: Option<u8>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawMinTier {
    explore: Option<u8>,
    test: Option<u8>,
    edit: Option<u8>,
    review: Option<u8>,
    research: Option<u8>,
}

impl RawMinTier {
    fn get(&self, kind: TaskKind) -> Option<u8> {
        match kind {
            TaskKind::Explore => self.explore,
            TaskKind::Test => self.test,
            TaskKind::Edit => self.edit,
            TaskKind::Review => self.review,
            TaskKind::Research => self.research,
        }
    }
}

impl Catalog {
    /// The catalog that ships with Mandor.
    pub fn built_in() -> Self {
        Self {
            workers: built_in_workers(),
            workers_source: ValueSource::BuiltIn,
            min_tiers: TaskKind::ALL
                .iter()
                .map(|&kind| KindTier {
                    kind,
                    tier: default_min_tier(kind),
                    source: ValueSource::BuiltIn,
                })
                .collect(),
            max_runs: crate::ladder::MAX_RUNS,
        }
    }

    /// Reads the text of `config.toml`. An empty text is the built-in catalog.
    pub fn parse(text: &str) -> Result<Self, MandorError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.trim().is_empty() {
            return Ok(Self::built_in());
        }
        let raw: RawFile = toml::from_str(text).map_err(|e| toml_error(text, &e))?;

        let (workers, workers_source) = match raw.workers {
            Some(list) => (list, ValueSource::ConfigFile),
            None => (built_in_workers(), ValueSource::BuiltIn),
        };
        check_workers(&workers)?;

        let mut min_tiers = Vec::with_capacity(TaskKind::ALL.len());
        for kind in TaskKind::ALL {
            let entry = match raw.router.min_tier.get(kind) {
                Some(tier) => {
                    if !valid_tier(tier) {
                        return Err(config(format!("router.min_tier.{kind} must be 1, 2 or 3")));
                    }
                    KindTier {
                        kind,
                        tier,
                        source: ValueSource::ConfigFile,
                    }
                }
                None => KindTier {
                    kind,
                    tier: default_min_tier(kind),
                    source: ValueSource::BuiltIn,
                },
            };
            min_tiers.push(entry);
        }

        let max_runs = raw.router.max_runs.unwrap_or(crate::ladder::MAX_RUNS);
        if !(1..=crate::ladder::MAX_RUNS).contains(&max_runs) {
            return Err(config("router.max_runs must be 1 to 6"));
        }

        Ok(Self {
            workers,
            workers_source,
            min_tiers,
            max_runs,
        })
    }

    /// The lowest tier the router may pick for this kind of task.
    pub fn min_tier(&self, kind: TaskKind) -> u8 {
        self.min_tiers
            .iter()
            .find(|t| t.kind == kind)
            .map_or_else(|| default_min_tier(kind), |t| t.tier)
    }

    /// Kinds that no worker of the catalog may take: no worker lists the kind in `good_at`
    /// at a tier that is at least the kind's lowest tier.
    pub fn uncovered(&self) -> Vec<TaskKind> {
        TaskKind::ALL
            .into_iter()
            .filter(|&kind| {
                !self
                    .workers
                    .iter()
                    .any(|w| w.good_at.contains(&kind) && w.tier >= self.min_tier(kind))
            })
            .collect()
    }
}

/// The lowest tier per kind when the config does not say otherwise.
fn default_min_tier(kind: TaskKind) -> u8 {
    match kind {
        TaskKind::Explore | TaskKind::Test | TaskKind::Edit => 1,
        TaskKind::Review | TaskKind::Research => 2,
    }
}

fn built_in_workers() -> Vec<CatalogWorker> {
    vec![
        built_in_worker(
            "claude-haiku",
            CliId::Claude,
            Some("haiku"),
            1,
            vec![TaskKind::Explore, TaskKind::Test, TaskKind::Edit],
        ),
        built_in_worker(
            "claude-sonnet",
            CliId::Claude,
            Some("sonnet"),
            2,
            TaskKind::ALL.to_vec(),
        ),
        built_in_worker("codex", CliId::Codex, None, 2, TaskKind::ALL.to_vec()),
        built_in_worker(
            "claude-opus",
            CliId::Claude,
            Some("opus"),
            3,
            TaskKind::ALL.to_vec(),
        ),
    ]
}

fn built_in_worker(
    id: &str,
    cli: CliId,
    model: Option<&str>,
    tier: u8,
    good_at: Vec<TaskKind>,
) -> CatalogWorker {
    CatalogWorker {
        id: id.to_string(),
        cli,
        model: model.map(str::to_string),
        tier,
        auth: AuthMode::ApiKey,
        good_at,
        price: None,
    }
}

fn valid_tier(tier: u8) -> bool {
    (1..=3).contains(&tier)
}

fn config(message: impl Into<String>) -> MandorError {
    MandorError::new(ErrorKind::Config, message)
}

fn worker_error(id: &str, reason: impl std::fmt::Display) -> MandorError {
    config(format!("worker {id:?}: {reason}"))
}

/// A TOML error with its line (counted from 1) when the error has a place in the text.
/// The message never repeats a value from the file: someone may paste an API key in the wrong
/// place, and this text reaches the terminal, result.json and MCP.
fn toml_error(text: &str, err: &toml::de::Error) -> MandorError {
    let message = safe_toml_message(err.message());
    match err.span() {
        Some(span) => {
            let end = span.start.min(text.len());
            let line = text.as_bytes()[..end]
                .iter()
                .filter(|&&b| b == b'\n')
                .count()
                + 1;
            config(format!("line {line}: {message}"))
        }
        None => config(message),
    }
}

/// Keeps the names and the expected values of a serde message, and drops the value from the file.
/// Control characters become spaces, so a value cannot change the terminal either.
fn safe_toml_message(raw: &str) -> String {
    const EXPECTED: &str = ", expected ";
    let kept = if raw.starts_with("unknown field") {
        raw.to_string()
    } else if raw.starts_with("unknown variant")
        || raw.starts_with("invalid type")
        || raw.starts_with("invalid value")
    {
        let wording = if raw.starts_with("unknown variant") {
            "unknown value"
        } else {
            "wrong value"
        };
        match raw.rfind(EXPECTED) {
            Some(at) => format!("{wording}, expected {}", &raw[at + EXPECTED.len()..]),
            None => "this value is not allowed here".to_string(),
        }
    } else {
        raw.to_string()
    };
    kept.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The checks every worker of a catalog must pass. Errors name the worker.
fn check_workers(workers: &[CatalogWorker]) -> Result<(), MandorError> {
    if workers.is_empty() || workers.len() > MAX_WORKERS {
        return Err(config(format!(
            "the workers list needs 1 to {MAX_WORKERS} workers"
        )));
    }
    for (i, w) in workers.iter().enumerate() {
        let id_ok = (1..=40).contains(&w.id.len())
            && w.id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
        if !id_ok {
            // The id itself is not repeated: a bad id may be a pasted secret.
            return Err(config(format!(
                "worker {}: id must be 1 to 40 characters of a-z, 0-9, - and _",
                i + 1
            )));
        }
        if workers[..i].iter().any(|o| o.id == w.id) {
            return Err(worker_error(&w.id, "id is used by another worker"));
        }
        if !valid_tier(w.tier) {
            return Err(worker_error(&w.id, "tier must be 1, 2 or 3"));
        }
        if w.good_at.is_empty() {
            return Err(worker_error(&w.id, "good_at must list at least one kind"));
        }
        if w.good_at
            .iter()
            .enumerate()
            .any(|(j, k)| w.good_at[..j].contains(k))
        {
            return Err(worker_error(&w.id, "good_at lists a kind twice"));
        }
        let writes = w
            .good_at
            .iter()
            .any(|k| matches!(k, TaskKind::Edit | TaskKind::Test));
        if writes && !matches!(w.cli, CliId::Claude | CliId::Codex) {
            return Err(worker_error(
                &w.id,
                "edit and test are only allowed for claude and codex",
            ));
        }
        if let Some(model) = &w.model
            && validate_model(model).is_err()
        {
            return Err(worker_error(
                &w.id,
                "model name has characters Mandor does not pass to a CLI",
            ));
        }
        if matches!(w.cli, CliId::Opencode | CliId::Omp) {
            let provider_and_model = w
                .model
                .as_deref()
                .and_then(|m| m.split_once('/'))
                .is_some_and(|(provider, model)| !provider.is_empty() && !model.is_empty());
            if !provider_and_model {
                return Err(worker_error(
                    &w.id,
                    format!("{} needs a model written as provider/model", w.cli),
                ));
            }
        }
        let policy = policy_for(w.cli);
        if w.auth == AuthMode::ApiKey && !policy.api_key {
            return Err(worker_error(
                &w.id,
                format!("{} has no api_key login", w.cli),
            ));
        }
        if w.auth == AuthMode::Subscription && policy.subscription == SubscriptionRule::Denied {
            return Err(worker_error(
                &w.id,
                format!("{} may not use a subscription login", w.cli),
            ));
        }
        if let Some(other) = workers[..i]
            .iter()
            .find(|o| o.cli == w.cli && o.model == w.model && o.auth == w.auth)
        {
            return Err(worker_error(
                &w.id,
                format!("same cli, model and login as worker \"{}\"", other.id),
            ));
        }
        if let Some(price) = &w.price {
            if w.auth != AuthMode::ApiKey {
                return Err(worker_error(&w.id, "a price is only for api_key workers"));
            }
            let values = [Some(price.input), Some(price.output), price.cached_input];
            if !values
                .into_iter()
                .flatten()
                .all(|v| v.is_finite() && v >= 0.0)
            {
                return Err(worker_error(&w.id, "price must be finite and not negative"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(read: Option<u64>, output: Option<u64>) -> TokenSplit {
        TokenSplit {
            input: Some(800_000),
            cache_read: read,
            cache_write: None,
            output,
            reasoning: None,
        }
    }

    fn price(cached_input: Option<f64>) -> Price {
        Price {
            input: 1.0,
            output: 10.0,
            cached_input,
        }
    }

    fn refused(text: &str) -> String {
        let err = Catalog::parse(text).expect_err("the file is refused");
        assert_eq!(err.kind, ErrorKind::Config);
        err.message
    }

    #[test]
    fn built_in_catalog_is_the_documented_list() {
        let c = Catalog::built_in();
        let ids: Vec<&str> = c.workers.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(
            ids,
            ["claude-haiku", "claude-sonnet", "codex", "claude-opus"]
        );
        let tiers: Vec<u8> = c.workers.iter().map(|w| w.tier).collect();
        assert_eq!(tiers, [1, 2, 2, 3]);
        assert!(c.workers.iter().all(|w| w.auth == AuthMode::ApiKey));
        assert!(c.workers.iter().all(|w| w.price.is_none()));
        assert_eq!(c.workers_source, ValueSource::BuiltIn);
        assert!(check_workers(&c.workers).is_ok());
        assert!(c.uncovered().is_empty());
        assert_eq!(c.min_tier(TaskKind::Explore), 1);
        assert_eq!(c.min_tier(TaskKind::Review), 2);
        assert_eq!(c.min_tier(TaskKind::Research), 2);
    }

    #[test]
    fn the_file_replaces_workers_and_single_kinds() {
        let c = Catalog::parse(
            r#"
[router.min_tier]
review = 1

[[workers]]
id = "codex-chatgpt"
cli = "codex"
tier = 1
auth = "subscription"
good_at = ["explore", "edit", "test"]

[[workers]]
id = "codex-api"
cli = "codex"
model = "gpt-5"
tier = 2
good_at = ["review", "research"]
price = { input = 1.25, output = 10.0, cached_input = 0.125 }
"#,
        )
        .expect("valid file");
        assert_eq!(c.workers.len(), 2);
        assert_eq!(c.workers_source, ValueSource::ConfigFile);
        assert_eq!(c.workers[0].auth, AuthMode::Subscription);
        assert_eq!(c.workers[1].auth, AuthMode::ApiKey);
        assert_eq!(c.workers[1].model.as_deref(), Some("gpt-5"));
        assert!(c.workers[1].price.is_some());
        assert_eq!(c.min_tier(TaskKind::Review), 1);
        let review = c.min_tiers.iter().find(|t| t.kind == TaskKind::Review);
        assert_eq!(review.map(|t| t.source), Some(ValueSource::ConfigFile));
        let explore = c.min_tiers.iter().find(|t| t.kind == TaskKind::Explore);
        assert_eq!(explore.map(|t| t.source), Some(ValueSource::BuiltIn));
        assert_eq!(c.min_tiers.len(), TaskKind::ALL.len());
    }

    #[test]
    fn empty_text_and_bom_are_handled() {
        assert_eq!(Catalog::parse("").expect("empty"), Catalog::built_in());
        assert_eq!(
            Catalog::parse("\u{feff}   \n").expect("bom only"),
            Catalog::built_in()
        );
        let c = Catalog::parse("\u{feff}[router.min_tier]\nreview = 1\n").expect("bom");
        assert_eq!(c.min_tier(TaskKind::Review), 1);
        assert_eq!(c.workers_source, ValueSource::BuiltIn);
    }

    #[test]
    fn a_toml_error_names_its_line() {
        let msg = refused("[router.min_tier]\nreview = 1\nexplore = \"x\"\n");
        assert!(msg.starts_with("line 3: "), "{msg}");
        assert!(!msg.contains('\n'));
        assert!(refused("x = 1\ny = [\n").starts_with("line "));
    }

    #[test]
    fn unknown_fields_are_refused_everywhere() {
        assert!(refused("[router]\nfoo = 1\n").contains("foo"));
        assert!(refused("[router.min_tier]\nfoo = 1\n").contains("foo"));
        assert!(refused("top = 1\n").contains("top"));
        let worker = refused(
            "[[workers]]\nid = \"a\"\ncli = \"codex\"\ntier = 1\ngood_at = [\"explore\"]\nx = 1\n",
        );
        assert!(worker.contains("x"), "{worker}");
    }

    #[test]
    fn each_worker_rule_names_the_worker() {
        let cases = [
            "id = \"Bad Id\"\ncli = \"codex\"\ntier = 1\ngood_at = [\"explore\"]",
            "id = \"a\"\ncli = \"codex\"\ntier = 4\ngood_at = [\"explore\"]",
            "id = \"a\"\ncli = \"codex\"\ntier = 1\ngood_at = []",
            "id = \"a\"\ncli = \"codex\"\ntier = 1\ngood_at = [\"explore\", \"explore\"]",
            "id = \"a\"\ncli = \"agy\"\ntier = 1\ngood_at = [\"edit\"]",
            "id = \"a\"\ncli = \"codex\"\ntier = 1\ngood_at = [\"explore\"]\nmodel = \"-x\"",
            "id = \"a\"\ncli = \"opencode\"\ntier = 1\ngood_at = [\"explore\"]\nmodel = \"gpt\"",
            "id = \"a\"\ncli = \"agy\"\ntier = 1\ngood_at = [\"explore\"]",
            "id = \"a\"\ncli = \"claude\"\ntier = 1\ngood_at = [\"explore\"]\nauth = \"subscription\"",
            "id = \"a\"\ncli = \"codex\"\ntier = 1\ngood_at = [\"explore\"]\nauth = \"subscription\"\nprice = { input = 1.0, output = 1.0 }",
            "id = \"a\"\ncli = \"codex\"\ntier = 1\ngood_at = [\"explore\"]\nprice = { input = -1.0, output = 1.0 }",
        ];
        for body in cases {
            let msg = refused(&format!("[[workers]]\n{body}\n"));
            if body.starts_with("id = \"Bad") {
                assert!(msg.starts_with("worker 1: "), "{body}: {msg}");
            } else {
                assert!(msg.starts_with("worker \""), "{body}: {msg}");
            }
        }
    }

    #[test]
    fn values_from_the_file_never_reach_the_message() {
        let base = "[[workers]]\nid = \"a\"\ncli = \"codex\"\ntier = 1\ngood_at = [\"explore\"]\n";
        let auth = refused(&format!("{base}auth = \"sk-secret-value\"\n"));
        assert!(!auth.contains("sk-secret-value"), "{auth}");
        assert!(auth.starts_with("line 6: "), "{auth}");
        assert!(auth.contains("expected"), "{auth}");
        let tier =
            refused("[[workers]]\nid = \"a\"\ncli = \"codex\"\ntier = \"sk-secret-value\"\n");
        assert!(!tier.contains("sk-secret-value"), "{tier}");
        assert!(tier.contains("expected"), "{tier}");
        let cli = refused(
            "[[workers]]\nid = \"a\"\ncli = \"\\u001b[2Jsk-secret-value\"\ntier = 1\ngood_at = [\"explore\"]\n",
        );
        assert!(!cli.contains("sk-secret-value"), "{cli}");
        assert!(!cli.chars().any(char::is_control), "{cli:?}");
        assert!(cli.contains("expected"), "{cli}");
        let bad_id = refused(&format!(
            "{base}[[workers]]\nid = \"Bad Id\"\ncli = \"codex\"\ntier = 1\ngood_at = [\"explore\"]\n"
        ));
        assert!(bad_id.starts_with("worker 2: id must be"), "{bad_id}");
        assert!(!bad_id.contains("Bad Id"), "{bad_id}");
    }

    #[test]
    fn duplicate_ids_and_duplicate_logins_are_refused() {
        let two = |id_b: &str, model_b: &str| {
            format!(
                "[[workers]]\nid = \"a\"\ncli = \"codex\"\ntier = 1\ngood_at = [\"explore\"]\n\
                 [[workers]]\nid = \"{id_b}\"\ncli = \"codex\"\n{model_b}tier = 1\ngood_at = [\"explore\"]\n"
            )
        };
        assert!(refused(&two("a", "")).contains("used by another worker"));
        assert!(refused(&two("b", "")).contains("same cli, model and login"));
        assert!(Catalog::parse(&two("b", "model = \"gpt-5\"\n")).is_ok());
    }

    #[test]
    fn worker_count_is_one_to_max() {
        assert!(refused("workers = []\n").contains("1 to 32"));
        let many: String = (0..=MAX_WORKERS)
            .map(|i| {
                format!(
                    "[[workers]]\nid = \"w{i}\"\ncli = \"claude\"\nmodel = \"m{i}\"\ntier = 1\ngood_at = [\"explore\"]\n"
                )
            })
            .collect();
        assert!(refused(&many).contains("1 to 32"));
    }

    #[test]
    fn max_runs_defaults_to_six_and_must_be_one_to_six() {
        assert_eq!(Catalog::built_in().max_runs, 6);
        assert_eq!(Catalog::parse("").expect("empty").max_runs, 6);
        let one = Catalog::parse("[router]\nmax_runs = 1\n").expect("one");
        assert_eq!(one.max_runs, 1);
        let six = Catalog::parse("[router]\nmax_runs = 6\n").expect("six");
        assert_eq!(six.max_runs, 6);
        assert!(refused("[router]\nmax_runs = 0\n").contains("router.max_runs must be 1 to 6"));
        assert!(refused("[router]\nmax_runs = 7\n").contains("router.max_runs must be 1 to 6"));
    }

    #[test]
    fn min_tier_must_be_one_to_three() {
        assert!(refused("[router.min_tier]\nreview = 0\n").contains("router.min_tier.review"));
        assert!(refused("[router.min_tier]\nedit = 4\n").contains("router.min_tier.edit"));
    }

    #[test]
    fn cost_with_and_without_cached_input() {
        let with = price(Some(0.1)).cost(&usage(Some(200_000), Some(100_000)));
        assert!((with.expect("cost") - 1.82).abs() < 1e-9);
        let without = price(None).cost(&usage(Some(200_000), Some(100_000)));
        assert!((without.expect("cost") - 2.0).abs() < 1e-9);
    }

    #[test]
    fn cost_needs_input_and_output() {
        assert_eq!(price(None).cost(&usage(None, None)), None);
    }
}
