//! `mandor workers` and the `mandor_workers` MCP tool: which worker CLIs are installed,
//! which login modes the ToS table allows for them, and today's token totals.
//!
//! Nothing here starts a CLI or opens a credential file. "Installed" means the program is
//! on PATH; for API key mode Mandor only checks that a key variable is set, never its value.

use std::path::Path;

use mandor_adapters::{adapter_for, experimental_enabled};
use mandor_core::catalog::{CatalogWorker, ValueSource};
use mandor_core::policy::{self, POLICY_CHECKED_ON, PolicyCtx};
use mandor_core::{AuthMode, CliId, TaskKind};
use serde::Serialize;

use crate::Runner;

pub const WORKERS_SCHEMA: &str = "mandor.workers/v0";

#[derive(Debug, Clone, Serialize)]
pub struct WorkersReport {
    pub schema: &'static str,
    pub version: &'static str,
    pub policy_checked_on: String,
    pub in_ci: bool,
    pub inside_worker: bool,
    pub workers: Vec<WorkerInfo>,
    pub catalog: CatalogInfo,
}

/// The catalog `auto` chooses from.
#[derive(Debug, Clone, Serialize)]
pub struct CatalogInfo {
    pub source: ValueSource,
    /// Where `config.toml` is, whether it exists or not.
    pub path: Option<String>,
    /// Why the file cannot be used. The list is empty then.
    pub error: Option<String>,
    pub workers: Vec<CatalogEntry>,
}

/// One worker of the catalog and whether it can run now.
#[derive(Debug, Clone, Serialize)]
pub struct CatalogEntry {
    #[serde(flatten)]
    pub worker: CatalogWorker,
    pub ready: bool,
    /// Why it is not ready.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkerInfo {
    pub cli: CliId,
    pub name: &'static str,
    pub program: Option<&'static str>,
    pub installed: bool,
    pub path: Option<String>,
    /// False when this build has no adapter for the CLI.
    pub supported: bool,
    pub experimental: bool,
    /// False for an experimental adapter that is not turned on.
    pub enabled: bool,
    pub modes: Vec<ModeInfo>,
    /// Tasks of this CLI queued or running right now, in any Mandor process.
    pub active: u64,
    pub tokens_today: Option<TokensToday>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModeInfo {
    pub auth: AuthMode,
    pub usable: bool,
    /// Why the mode is not usable, or its conditions when it is.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TokensToday {
    pub runs: u64,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cost_usd: Option<f64>,
}

impl Runner {
    pub fn workers_report(&self) -> WorkersReport {
        let host = self.host();
        let now = crate::now_unix();
        let ctx = self.policy_ctx(now);
        let cwd = std::env::current_dir().unwrap_or_default();
        let active = self.active_counts();
        let tokens = self.tokens_today();

        let workers = CliId::ALL
            .iter()
            .map(|&cli| {
                let adapter = adapter_for(cli).ok();
                let program = adapter.as_ref().map(|a| a.program());
                let path = program.and_then(|p| {
                    mandor_proc::resolve_program(p, host.get("PATH"), Path::new(&cwd))
                });
                let experimental = adapter.as_ref().is_some_and(|a| a.experimental());
                let enabled =
                    adapter.is_some() && (!experimental || experimental_enabled(host, cli));
                let key_vars = adapter.as_ref().map_or(&[][..], |a| a.api_key_vars());
                let modes = [AuthMode::ApiKey, AuthMode::Subscription]
                    .into_iter()
                    .map(|mode| mode_info(cli, mode, ctx, key_vars, host))
                    .collect();
                WorkerInfo {
                    cli,
                    name: cli.display_name(),
                    program,
                    installed: path.is_some(),
                    path: path.map(|p| p.to_string_lossy().into_owned()),
                    supported: adapter.is_some(),
                    experimental,
                    enabled,
                    modes,
                    active: active
                        .iter()
                        .find(|(c, _)| c == cli.as_str())
                        .map_or(0, |(_, n)| *n),
                    tokens_today: tokens.iter().find(|t| t.cli == cli.as_str()).map(|t| {
                        TokensToday {
                            runs: t.runs,
                            input_tokens: t.input_tokens,
                            output_tokens: t.output_tokens,
                            cost_usd: t.cost_usd,
                        }
                    }),
                }
            })
            .collect();

        WorkersReport {
            schema: WORKERS_SCHEMA,
            version: env!("CARGO_PKG_VERSION"),
            policy_checked_on: POLICY_CHECKED_ON.to_string(),
            in_ci: ctx.in_ci,
            inside_worker: self.inside_worker(),
            workers,
            catalog: self.catalog_info(),
        }
    }

    fn catalog_info(&self) -> CatalogInfo {
        let path = self.config_path().map(|p| p.display().to_string());
        match self.catalog() {
            Err(e) => CatalogInfo {
                source: ValueSource::ConfigFile,
                path,
                error: Some(e.message),
                workers: vec![],
            },
            Ok(catalog) => CatalogInfo {
                source: catalog.workers_source,
                path,
                error: None,
                workers: catalog
                    .workers
                    .into_iter()
                    .map(|worker| {
                        let kind = worker.good_at.first().copied().unwrap_or(TaskKind::Explore);
                        let reason = self.blocked(&worker, kind, false);
                        CatalogEntry {
                            ready: reason.is_none(),
                            reason,
                            worker,
                        }
                    })
                    .collect(),
            },
        }
    }

    fn active_counts(&self) -> Vec<(String, u64)> {
        let Some(store) = &self.store else {
            return vec![];
        };
        store
            .call_sync(|s| s.active_counts().ok())
            .unwrap_or_default()
    }
}

fn mode_info(
    cli: CliId,
    mode: AuthMode,
    ctx: PolicyCtx,
    key_vars: &[&str],
    host: &mandor_adapters::HostEnv,
) -> ModeInfo {
    match policy::check(cli, mode, ctx) {
        Err(e) => ModeInfo {
            auth: mode,
            usable: false,
            reason: Some(e.message),
        },
        Ok(decision) => match mode {
            AuthMode::ApiKey => {
                let present = key_vars.iter().any(|v| host.non_empty(v).is_some());
                ModeInfo {
                    auth: mode,
                    usable: present,
                    reason: if present {
                        None
                    } else if key_vars.is_empty() {
                        Some("no adapter in this build".into())
                    } else {
                        Some(format!("set {}", key_vars.join(" or ")))
                    },
                }
            }
            AuthMode::Subscription => ModeInfo {
                auth: mode,
                usable: true,
                reason: Some(format!(
                    "opt-in, personal use only, at most {} task at a time; uses the CLI's own login, which Mandor never reads",
                    decision.max_concurrent.unwrap_or(1)
                )),
            },
        },
    }
}
