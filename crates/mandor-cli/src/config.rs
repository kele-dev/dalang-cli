//! `mandor config check`: the catalog `auto` uses, read from `config.toml` or built in.

use std::io::Write;
use std::path::Path;

use clap::{Args, Subcommand};
use mandor_adapters::HostEnv;
use mandor_core::catalog::ValueSource;
use mandor_core::{Catalog, Price, TaskKind};
use mandor_runner::Runner;

use crate::usage::aligned;

/// Schema name of the `--json` output.
const CONFIG_SCHEMA: &str = "mandor.config/v0";

#[derive(Debug, Args)]
pub(crate) struct ConfigArgs {
    #[command(subcommand)]
    pub command: ConfigCommand,
}

#[derive(Debug, Subcommand)]
pub(crate) enum ConfigCommand {
    /// Read config.toml and show the workers and the lowest tier per kind that auto uses.
    Check(CheckArgs),
}

#[derive(Debug, Args)]
pub(crate) struct CheckArgs {
    /// Print the result as JSON.
    #[arg(long)]
    pub json: bool,
}

pub(crate) fn cmd_config(
    args: ConfigArgs,
    host: HostEnv,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    match args.command {
        ConfigCommand::Check(check) => check_config(check.json, host, stdout, stderr),
    }
}

fn check_config(json: bool, host: HostEnv, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let runner = Runner::new(host);
    let path = runner.config_path();
    let found = path.as_deref().is_some_and(Path::is_file);
    let catalog = match runner.catalog() {
        Ok(catalog) => catalog,
        Err(e) => {
            let _ = writeln!(stderr, "mandor: error [{}]: {}", e.kind.as_str(), e.message);
            return e.exit_code();
        }
    };
    if json {
        let value = serde_json::json!({
            "schema": CONFIG_SCHEMA,
            "path": path.as_ref().map(|p| p.display().to_string()),
            "found": found,
            "workers_source": catalog.workers_source,
            "workers": catalog.workers,
            "min_tiers": catalog.min_tiers,
            "max_runs": catalog.max_runs,
            "uncovered": catalog.uncovered(),
        });
        if let Ok(text) = serde_json::to_string_pretty(&value) {
            let _ = writeln!(stdout, "{text}");
        }
    } else {
        let _ = write!(stdout, "{}", render(path.as_deref(), found, &catalog));
    }
    0
}

/// The text of `mandor config check`. Ends with a newline.
pub(crate) fn render(path: Option<&Path>, found: bool, catalog: &Catalog) -> String {
    let mut lines = vec![match path {
        Some(p) if found => format!("Config file: {}", p.display()),
        Some(p) => format!(
            "Config file: {} (not found, so the built-in values are used)",
            p.display()
        ),
        None => "Config file: none (no config folder, so the built-in values are used)".to_string(),
    }];
    lines.push(String::new());
    lines.push(
        match catalog.workers_source {
            ValueSource::BuiltIn => "Workers (built in):",
            ValueSource::ConfigFile => "Workers (config.toml):",
        }
        .to_string(),
    );
    let cols = [
        ("ID", true),
        ("TIER", false),
        ("CLI", true),
        ("MODEL", true),
        ("LOGIN", true),
        ("GOOD AT", true),
        ("PRICE", true),
    ];
    let rows: Vec<Vec<String>> = catalog
        .workers
        .iter()
        .map(|w| {
            vec![
                w.id.clone(),
                w.tier.to_string(),
                w.cli.to_string(),
                w.model.clone().unwrap_or_else(|| "default".to_string()),
                w.auth.to_string(),
                kinds(&w.good_at),
                w.price.as_ref().map_or_else(|| "-".to_string(), price_text),
            ]
        })
        .collect();
    lines.push(aligned(&cols, &rows));
    lines.push(String::new());

    let tiers: Vec<String> = catalog
        .min_tiers
        .iter()
        .map(|t| match t.source {
            ValueSource::BuiltIn => format!("{} {}", t.kind, t.tier),
            ValueSource::ConfigFile => format!("{} {} (config.toml)", t.kind, t.tier),
        })
        .collect();
    let all_built_in = catalog
        .min_tiers
        .iter()
        .all(|t| t.source == ValueSource::BuiltIn);
    lines.push(format!(
        "Lowest tier per kind: {}{}",
        tiers.join(", "),
        if all_built_in { " (all built in)" } else { "" }
    ));
    lines.push(runs_text(catalog.max_runs));
    for kind in catalog.uncovered() {
        let article = if matches!(kind, TaskKind::Edit | TaskKind::Explore) {
            "an"
        } else {
            "a"
        };
        lines.push(format!("No worker can take {article} {kind} task."));
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// The line about the runs of one task. With 1 the ladder is off, which is worth saying.
fn runs_text(max_runs: u8) -> String {
    if max_runs == 1 {
        "Runs per task: 1 (auto does not try again)".to_string()
    } else {
        format!("Runs per task: at most {max_runs}")
    }
}

/// Kinds as a comma-separated list, in the order given.
pub(crate) fn kinds(kinds: &[TaskKind]) -> String {
    kinds
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// A price as the user wrote it, in USD per one million tokens.
fn price_text(p: &Price) -> String {
    match p.cached_input {
        Some(cached) => format!("${} in, ${} out, ${cached} cached", p.input, p.output),
        None => format!("${} in, ${} out", p.input, p.output),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_catalog_renders_as_documented() {
        let text = render(Some(Path::new("config.toml")), false, &Catalog::built_in());
        let expected = "Config file: config.toml (not found, so the built-in values are used)

Workers (built in):
ID             TIER  CLI     MODEL    LOGIN    GOOD AT                                PRICE
claude-haiku      1  claude  haiku    api_key  explore, test, edit                    -
claude-sonnet     2  claude  sonnet   api_key  explore, test, edit, review, research  -
codex             2  codex   default  api_key  explore, test, edit, review, research  -
claude-opus       3  claude  opus     api_key  explore, test, edit, review, research  -

Lowest tier per kind: explore 1, test 1, edit 1, review 2, research 2 (all built in)
Runs per task: at most 6
";
        assert_eq!(text, expected);
    }

    #[test]
    fn example_file_renders_as_documented() {
        let text = "[router.min_tier]
review = 1

[[workers]]
id = \"codex-chatgpt\"
cli = \"codex\"
tier = 1
auth = \"subscription\"
good_at = [\"explore\", \"edit\", \"test\"]

[[workers]]
id = \"codex-api\"
cli = \"codex\"
model = \"gpt-5\"
tier = 2
good_at = [\"review\", \"research\"]
price = { input = 1.25, output = 10.0, cached_input = 0.125 }
";
        let catalog = Catalog::parse(text).expect("the example is valid");
        let rendered = render(Some(Path::new("config.toml")), true, &catalog);
        let expected = "Config file: config.toml

Workers (config.toml):
ID             TIER  CLI    MODEL    LOGIN         GOOD AT              PRICE
codex-chatgpt     1  codex  default  subscription  explore, edit, test  -
codex-api         2  codex  gpt-5    api_key       review, research     $1.25 in, $10 out, $0.125 cached

Lowest tier per kind: explore 1, test 1, edit 1, review 1 (config.toml), research 2
Runs per task: at most 6
";
        assert_eq!(rendered, expected);
    }

    #[test]
    fn a_kind_no_worker_covers_is_named() {
        let text = "[[workers]]
id = \"only-explore\"
cli = \"claude\"
tier = 1
good_at = [\"explore\"]
";
        let catalog = Catalog::parse(text).expect("the example is valid");
        let rendered = render(None, false, &catalog);
        assert!(rendered.starts_with("Config file: none (no config folder"));
        assert!(rendered.ends_with(
            "\nNo worker can take a test task.\nNo worker can take an edit task.\nNo worker can take a review task.\nNo worker can take a research task.\n"
        ));
    }
}
