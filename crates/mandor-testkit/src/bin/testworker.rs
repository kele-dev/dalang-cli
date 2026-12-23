//! A stand-in worker for process tests.
//!
//! Modes (first argument):
//! - `tree DIR`: starts `child DIR`, which starts `leaf DIR`; each writes `<role>.hb` every
//!   50 ms and prints one line, then runs until killed.
//! - `tree-exit DIR`: like `tree`, but the top process exits 0 once the tree is up.
//! - `stubborn-tree DIR`: like `tree`, but every process ignores the soft stop
//!   (SIGINT on Unix, Ctrl+C and Ctrl+Break on Windows), so only the hard kill works.
//! - `silent`: prints nothing and sleeps.
//! - `chatty`: prints a line every 100 ms forever.
//! - `empty`: exits 0 without output.
//! - `echo-stdin`: reads stdin to the end, prints it as `{"stdin": ...}` and exits 0.
//! - `chat`: answers every stdin line with `{"echo": line}` at once, and `{"eof":true}` at
//!   the end of stdin.
//! - `env`: prints the sorted names of its environment variables as JSON and exits 0.
//! - `bigline N`: prints a line of N bytes, then `{"after":true}`, and exits 0.
//! - `exit CODE`: exits with CODE.
//! - `write PATH TEXT`: writes TEXT to PATH (relative to the current directory, folders
//!   made as needed) and exits 0.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("");
    let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
    match mode {
        "tree" => tree("top", &PathBuf::from(arg(1)), Some("child"), false),
        "stubborn-tree" => {
            ignore_soft_stop();
            tree("top", &PathBuf::from(arg(1)), Some("stubborn-child"), false)
        }
        "stubborn-child" => {
            ignore_soft_stop();
            tree(
                "child",
                &PathBuf::from(arg(1)),
                Some("stubborn-leaf"),
                false,
            )
        }
        "stubborn-leaf" => {
            ignore_soft_stop();
            tree("leaf", &PathBuf::from(arg(1)), None, false)
        }
        "tree-exit" => tree("top", &PathBuf::from(arg(1)), Some("child"), true),
        "child" => tree("child", &PathBuf::from(arg(1)), Some("leaf"), false),
        "leaf" => tree("leaf", &PathBuf::from(arg(1)), None, false),
        "silent" => loop {
            sleep(Duration::from_secs(1));
        },
        "chatty" => {
            let mut n = 0u64;
            loop {
                println!("{{\"tick\":{n}}}");
                let _ = std::io::stdout().flush();
                n += 1;
                sleep(Duration::from_millis(100));
            }
        }
        "empty" => {}
        "echo-stdin" => {
            let mut s = String::new();
            let _ = std::io::stdin().read_to_string(&mut s);
            println!("{}", serde_json::json!({ "stdin": s }));
        }
        "rpc" => {
            // Like a session protocol: answers the first line, then waits for stdin to close.
            let mut lines = std::io::stdin().lines();
            if let Some(Ok(first)) = lines.next() {
                println!("{}", serde_json::json!({ "got": first }));
                println!("{{\"type\":\"done\"}}");
                let _ = std::io::stdout().flush();
            }
            for _ in lines.by_ref() {}
            println!("{{\"eof\":true}}");
        }
        "chat" => {
            for line in std::io::stdin().lines().map_while(Result::ok) {
                println!("{}", serde_json::json!({ "echo": line }));
                let _ = std::io::stdout().flush();
            }
            println!("{{\"eof\":true}}");
        }
        "env" => {
            let mut names: Vec<String> = std::env::vars_os()
                .filter_map(|(k, _)| k.into_string().ok())
                .collect();
            names.sort();
            println!("{}", serde_json::json!({ "env": names }));
        }
        "bigline" => {
            let n: usize = arg(1).parse().unwrap_or(0);
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(&vec![b'x'; n]);
            let _ = out.write_all(b"\n{\"after\":true}\n");
        }
        "exit" => std::process::exit(arg(1).parse().unwrap_or(1)),
        "write" => {
            let path = PathBuf::from(arg(1));
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if std::fs::write(&path, arg(2)).is_err() {
                std::process::exit(1);
            }
        }
        other => {
            eprintln!("testworker: unknown mode {other:?}");
            std::process::exit(64);
        }
    }
}

fn tree(role: &str, dir: &Path, next: Option<&str>, exit_after_spawn: bool) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(
        dir.join(format!("{role}.pid")),
        std::process::id().to_string(),
    );
    if let Some(next) = next {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("testworker"));
        // stdout and stderr are inherited, so the child keeps the worker's pipes open.
        let spawned = Command::new(exe)
            .arg(next)
            .arg(dir)
            .stdin(Stdio::null())
            .spawn();
        if let Err(e) = spawned {
            eprintln!("testworker: cannot start {next}: {e}");
            std::process::exit(65);
        }
    }
    println!("{{\"role\":\"{role}\",\"ready\":true}}");
    let _ = std::io::stdout().flush();
    if exit_after_spawn {
        // Leave only once the child and the grandchild are both running.
        for _ in 0..400 {
            if dir.join("child.hb").exists() && dir.join("leaf.hb").exists() {
                break;
            }
            sleep(Duration::from_millis(25));
        }
        return;
    }
    let hb = dir.join(format!("{role}.hb"));
    let tmp = dir.join(format!("{role}.hb.tmp"));
    let mut n: u64 = 0;
    loop {
        n += 1;
        if std::fs::write(&tmp, n.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, &hb);
        }
        sleep(Duration::from_millis(50));
    }
}

#[cfg(unix)]
#[allow(unsafe_code)]
fn ignore_soft_stop() {
    // SAFETY: setting a signal disposition to SIG_IGN has no preconditions.
    unsafe {
        libc::signal(libc::SIGINT, libc::SIG_IGN);
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn ignore_soft_stop() {
    use windows_sys::Win32::Foundation::TRUE;
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
    unsafe extern "system" fn swallow(_ctrl_type: u32) -> windows_sys::core::BOOL {
        TRUE
    }
    // SAFETY: registers a handler that only returns TRUE, which marks the event handled.
    unsafe {
        SetConsoleCtrlHandler(Some(swallow), TRUE);
    }
}
