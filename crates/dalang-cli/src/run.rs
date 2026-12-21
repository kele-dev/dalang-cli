//! `dalang run`: one task on one worker CLI.

use std::fs;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dalang_adapters::env::DEPTH_VAR;
use dalang_adapters::{HostEnv, adapter_for};
use dalang_core::date::rfc3339_utc;
use dalang_core::policy::{self, PolicyCtx};
use dalang_core::prompt::{self, PROMPT_VERSION};
use dalang_core::result::RESULT_SCHEMA;
use dalang_core::{
    AuthMode, DalangError, Decoded, ErrorInfo, ErrorKind, ExitInfo, RunStatus, SPEC_SCHEMA,
    StopReason, SummarySource, TaskSpec, Timeouts, Usage, WorkerResult, Ymd, classify,
};
use dalang_proc::{Limits, ProcSpec, Stop};

use crate::RunArgs;

/// Folder under the data directory that holds one folder per task.
pub const RUNS_DIR: &str = "runs";

/// Overrides the data directory (used by tests and for portable setups).
const DATA_DIR_VAR: &str = "DALANG_DATA_DIR";

pub(crate) async fn cmd_run(
    args: RunArgs,
    host: HostEnv,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let started = SystemTime::now();
    let clock = Instant::now();
    let json = args.json;

    let mut task = Task::new(&args, &host, started);
    let outcome = match task.prepare(&args, stdin) {
        Ok(()) => task.execute(&host).await,
        Err(e) => Err(e),
    };
    let result = task.result(outcome, started, clock.elapsed());
    task.write_result(&result);

    let code = result.exit_code();
    report(&result, task.run_dir.as_deref(), json, stdout, stderr);
    code
}

/// What the worker run produced, before it becomes a `WorkerResult`.
struct RunOutput {
    decoded: Decoded,
    exit: ExitInfo,
    stop: StopReason,
}

struct Task {
    spec: TaskSpec,
    data_dir: Option<PathBuf>,
    run_dir: Option<PathBuf>,
    today: Ymd,
    in_ci: bool,
}

impl Task {
    fn new(args: &RunArgs, host: &HostEnv, started: SystemTime) -> Self {
        let secs = started
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let today = Ymd::from_days_since_epoch(i64::try_from(secs / 86_400).unwrap_or(0));
        let spec = TaskSpec {
            schema: SPEC_SCHEMA.into(),
            task_id: new_task_id(started),
            goal: String::new(),
            kind: args.kind.into(),
            cli: args.cli.into(),
            model: args.model.clone(),
            auth: args.auth.into(),
            cwd: String::new(),
            scope: vec![],
            accept: None,
            timeouts: Timeouts {
                total_ms: secs_to_ms(args.timeout),
                idle_ms: secs_to_ms(args.idle_timeout),
                grace_ms: secs_to_ms(args.grace),
            },
            prompt_version: PROMPT_VERSION.into(),
        };
        Self {
            spec,
            data_dir: data_dir(host),
            run_dir: None,
            today,
            in_ci: host.flag("CI") || host.flag("GITHUB_ACTIONS"),
        }
    }

    /// Reads the goal, resolves the working directory and writes `spec.json`.
    fn prepare(&mut self, args: &RunArgs, stdin: &mut dyn Read) -> Result<(), DalangError> {
        self.spec.goal = match args.goal.as_deref() {
            Some(g) if g != "-" => g.to_string(),
            _ => {
                let mut buf = String::new();
                stdin.read_to_string(&mut buf).map_err(|e| {
                    DalangError::new(
                        ErrorKind::Usage,
                        format!("cannot read the goal from stdin: {e}"),
                    )
                })?;
                buf
            }
        };

        let cwd = match &args.cwd {
            Some(p) => p.clone(),
            None => std::env::current_dir().map_err(|e| {
                DalangError::new(ErrorKind::Io, format!("no current directory: {e}"))
            })?,
        };
        let cwd = dunce_canonicalize(&cwd).map_err(|e| {
            DalangError::new(
                ErrorKind::Usage,
                format!("working directory {} is not usable: {e}", cwd.display()),
            )
        })?;
        if !cwd.is_dir() {
            return Err(DalangError::new(
                ErrorKind::Usage,
                format!("working directory {} is not a folder", cwd.display()),
            ));
        }
        self.spec.cwd = cwd.to_string_lossy().into_owned();

        let data_dir = self.data_dir.clone().ok_or_else(|| {
            DalangError::new(
                ErrorKind::Io,
                format!("cannot find a data folder; set {DATA_DIR_VAR}"),
            )
        })?;
        let run_dir = data_dir.join(RUNS_DIR).join(&self.spec.task_id);
        fs::create_dir_all(&run_dir).map_err(|e| io_err("create", &run_dir, &e))?;
        self.run_dir = Some(run_dir.clone());
        write_json(&run_dir.join("spec.json"), &self.spec)?;

        self.spec.validate()
    }

    async fn execute(&mut self, host: &HostEnv) -> Result<RunOutput, DalangError> {
        let spec = &self.spec;
        if host.non_empty(DEPTH_VAR).is_some() {
            return Err(DalangError::new(
                ErrorKind::Recursion,
                "dalang run was started from inside a worker; workers may not start other workers",
            ));
        }
        if !spec.kind.is_read_only() {
            return Err(DalangError::new(
                ErrorKind::Usage,
                format!(
                    "task kind {} comes in v0.2; v0.0 runs read-only tasks",
                    spec.kind
                ),
            ));
        }

        let decision = policy::check(
            spec.cli,
            spec.auth,
            PolicyCtx {
                today: self.today,
                in_ci: self.in_ci,
            },
        )?;

        let adapter = adapter_for(spec.cli)?;
        let prompt = prompt::render(spec);
        let spawn = adapter.build(spec, &prompt, host)?;

        let cwd = PathBuf::from(&spec.cwd);
        let program = dalang_proc::resolve_program(spawn.program, host.get("PATH"), &cwd)
            .ok_or_else(|| {
                DalangError::new(
                    ErrorKind::CliNotFound,
                    format!(
                        "{} ({}) is not on PATH; install it first",
                        spec.cli.display_name(),
                        spawn.program
                    ),
                )
            })?;

        let data_dir = self.data_dir.clone().unwrap_or_default();
        let run_dir = self.run_dir.clone().unwrap_or_default();

        // At most `max_concurrent` (1) subscription task per CLI, across Dalang processes.
        let lock_path = data_dir
            .join("locks")
            .join(format!("{}-subscription.lock", spec.cli));
        let mut lock = None;
        if decision.mode == AuthMode::Subscription {
            fs::create_dir_all(data_dir.join("locks"))
                .map_err(|e| io_err("create", &data_dir.join("locks"), &e))?;
            let file = fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&lock_path)
                .map_err(|e| io_err("open", &lock_path, &e))?;
            lock = Some(fd_lock::RwLock::new(file));
        }
        let _guard = match lock.as_mut() {
            Some(l) => Some(l.try_write().map_err(|_| {
                DalangError::new(
                    ErrorKind::SubscriptionBusy,
                    format!(
                        "another {} subscription task is running; the ToS limit is 1 at a time",
                        spec.cli.display_name()
                    ),
                )
            })?),
            None => None,
        };

        fs::write(run_dir.join("prompt.txt"), &prompt)
            .map_err(|e| io_err("write", &run_dir.join("prompt.txt"), &e))?;
        let events_path = run_dir.join("events.jsonl");
        let mut events = BufWriter::new(
            fs::File::create(&events_path).map_err(|e| io_err("create", &events_path, &e))?,
        );
        let stderr_path = run_dir.join("stderr.log");
        let stderr_log = tokio::fs::File::create(&stderr_path)
            .await
            .map_err(|e| io_err("create", &stderr_path, &e))?;

        let mut decoder = adapter.decoder();
        let mut decoded = Decoded::default();
        let mut write_failed = false;
        let on_line = |line: &[u8], _cut: bool| {
            if events
                .write_all(line)
                .and_then(|()| events.write_all(b"\n"))
                .is_err()
            {
                write_failed = true;
            }
            for event in decoder.feed(line) {
                decoded.apply(&event);
            }
        };

        let t = spec.timeouts;
        let proc_spec = ProcSpec {
            program,
            args: spawn.args,
            env: spawn.env,
            cwd,
            stdin: spawn.stdin,
            limits: Limits {
                total: Duration::from_millis(t.total_ms),
                idle: Duration::from_millis(t.idle_ms),
                grace: Duration::from_millis(t.grace_ms),
                ..Limits::default()
            },
        };
        let cancel = async {
            if tokio::signal::ctrl_c().await.is_err() {
                std::future::pending::<()>().await;
            }
        };
        let outcome = dalang_proc::run(proc_spec, on_line, stderr_log, cancel)
            .await
            .map_err(|e| {
                DalangError::new(
                    ErrorKind::SpawnFailed,
                    format!("cannot start {}: {e}", spec.cli.display_name()),
                )
            })?;
        if events.flush().is_err() || write_failed {
            return Err(io_err(
                "write",
                &events_path,
                &std::io::Error::other("write failed"),
            ));
        }

        Ok(RunOutput {
            decoded,
            exit: ExitInfo {
                code: outcome.code,
                signal: outcome.signal,
            },
            stop: match outcome.stop {
                Stop::Exited => StopReason::Exited,
                Stop::TimeoutTotal => StopReason::TimeoutTotal,
                Stop::TimeoutIdle => StopReason::TimeoutIdle,
                Stop::Cancelled => StopReason::Cancelled,
            },
        })
    }

    fn result(
        &self,
        outcome: Result<RunOutput, DalangError>,
        started: SystemTime,
        elapsed: Duration,
    ) -> WorkerResult {
        let unix = |t: SystemTime| {
            t.duration_since(UNIX_EPOCH)
                .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
                .unwrap_or(0)
        };
        let mut r = WorkerResult {
            schema: RESULT_SCHEMA.into(),
            task_id: self.spec.task_id.clone(),
            cli: self.spec.cli,
            model: self.spec.model.clone(),
            auth_mode: self.spec.auth,
            status: RunStatus::Ok,
            error: None,
            summary: String::new(),
            summary_source: SummarySource::None,
            final_text: None,
            session_id: None,
            files_changed: vec![],
            usage: Usage::default(),
            exit: None,
            started_at: rfc3339_utc(unix(started)),
            finished_at: rfc3339_utc(unix(started + elapsed)),
            duration_ms: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
        };
        match outcome {
            Err(e) => {
                r.status = e.kind.status();
                r.error = Some(ErrorInfo::from(&e));
            }
            Ok(out) => {
                let c = classify(&out.decoded, out.exit, out.stop);
                r.status = c.error.as_ref().map_or(RunStatus::Ok, |e| e.kind.status());
                r.error = c.error.as_ref().map(ErrorInfo::from);
                r.summary = c.summary;
                r.summary_source = c.summary_source;
                r.files_changed = c.files;
                r.final_text = out.decoded.final_text;
                r.session_id = out.decoded.session_id;
                if r.model.is_none() {
                    r.model = out.decoded.model;
                }
                r.usage = out.decoded.usage;
                r.exit = Some(out.exit);
            }
        }
        r
    }

    fn write_result(&self, result: &WorkerResult) {
        if let Some(dir) = &self.run_dir {
            // Best effort: the result is still printed if the file cannot be written.
            let _ = write_json(&dir.join("result.json"), result);
        }
    }
}

fn report(
    r: &WorkerResult,
    run_dir: Option<&Path>,
    json: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) {
    let details = run_dir
        .map(|d| format!(" (details: {})", d.display()))
        .unwrap_or_default();
    if json {
        if let Ok(text) = serde_json::to_string_pretty(r) {
            let _ = writeln!(stdout, "{text}");
        }
    } else if !r.summary.is_empty() {
        let _ = writeln!(stdout, "{}", r.summary);
    }
    let line = match &r.error {
        None => {
            let tokens = match (r.usage.input_tokens, r.usage.output_tokens) {
                (Some(i), Some(o)) => format!(", tokens in {i} out {o}"),
                _ => String::new(),
            };
            format!(
                "dalang: ok, {} with {} in {:.1}s{tokens}{details}",
                r.cli,
                r.auth_mode,
                r.duration_ms as f64 / 1000.0
            )
        }
        Some(e) => format!(
            "dalang: error [{}]: {}{details}",
            e.kind.as_str(),
            e.message
        ),
    };
    let _ = writeln!(stderr, "{line}");
}

fn data_dir(host: &HostEnv) -> Option<PathBuf> {
    if let Some(d) = host.non_empty(DATA_DIR_VAR) {
        return Some(PathBuf::from(d));
    }
    directories::ProjectDirs::from("dev", "kele", "dalang")
        .map(|p| p.data_local_dir().to_path_buf())
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), DalangError> {
    let text = serde_json::to_string_pretty(value).map_err(|e| {
        DalangError::new(
            ErrorKind::Internal,
            format!("cannot encode {}: {e}", path.display()),
        )
    })?;
    fs::write(path, text + "\n").map_err(|e| io_err("write", path, &e))
}

fn io_err(what: &str, path: &Path, e: &std::io::Error) -> DalangError {
    DalangError::new(
        ErrorKind::Io,
        format!("cannot {what} {}: {e}", path.display()),
    )
}

fn secs_to_ms(secs: f64) -> u64 {
    // Bounded by the clap parser (0 < secs <= one week).
    (secs * 1000.0).round().max(1.0) as u64
}

/// `canonicalize` without the `\\?\` prefix on Windows, which some CLIs do not accept.
fn dunce_canonicalize(p: &Path) -> std::io::Result<PathBuf> {
    let c = fs::canonicalize(p)?;
    #[cfg(windows)]
    {
        let s = c.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\")
            && !rest.starts_with("UNC\\")
        {
            return Ok(PathBuf::from(rest));
        }
    }
    Ok(c)
}

fn new_task_id(now: SystemTime) -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let ms = now
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or_default();
    // RandomState is seeded from the OS; two hashers give 128 bits, of which 80 are used.
    let mut random: u128 = 0;
    for salt in [0u64, 1] {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(salt);
        h.write_u64(ms);
        h.write_u32(std::process::id());
        random = (random << 64) | u128::from(h.finish());
    }
    dalang_core::id::task_id(ms, random)
}
