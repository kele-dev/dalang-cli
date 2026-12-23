//! A fake worker CLI. Copy it as `claude` or `codex` (plus `.exe` on Windows) into a temp
//! folder. Next to it, `<name>.fake.json` says what to do:
//!
//! ```json
//! { "fixture": "/path/to/output.jsonl", "exit_code": 0, "hang": false, "write_file": null,
//!   "stdin_mode": "all", "write_files": { "src/a.txt": "new text\n" }, "delete_files": [] }
//! ```
//!
//! `write_file` is an absolute path (a file outside the worker's folder); `write_files` and
//! `delete_files` are relative to the working directory, like an agent editing its repo.
//!
//! It writes `<name>.record.json` with its arguments, the names (not the values) of its
//! environment variables, its working directory and its stdin, then prints the fixture.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use serde_json::{Value, json};

fn main() {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("fakecli"));
    let dir = exe.parent().map(PathBuf::from).unwrap_or_default();
    let name = exe
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("fakecli")
        .to_string();

    let config: Value = std::fs::read_to_string(dir.join(format!("{name}.fake.json")))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);

    // "first_line" acts like a session protocol (omp RPC): it answers after the first line
    // and exits only when stdin closes. Otherwise the whole stdin is read first.
    let first_line_mode = config.get("stdin_mode").and_then(Value::as_str) == Some("first_line");
    let mut stdin = String::new();
    if first_line_mode {
        let _ = std::io::stdin().read_line(&mut stdin);
    } else {
        let _ = std::io::stdin().read_to_string(&mut stdin);
    }
    let mut env_names: Vec<String> = std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .collect();
    env_names.sort();
    let record = json!({
        "args": std::env::args().skip(1).collect::<Vec<_>>(),
        "env_names": env_names,
        "cwd": std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_default(),
        "stdin": stdin,
    });
    let _ = std::fs::write(dir.join(format!("{name}.record.json")), record.to_string());

    // Optional misbehaviour: write a file in the working directory.
    if let Some(file) = config.get("write_file").and_then(Value::as_str) {
        let _ = std::fs::write(file, "changed\n");
    }
    if let Some(files) = config.get("write_files").and_then(Value::as_object) {
        for (rel, text) in files {
            let path = PathBuf::from(rel);
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, text.as_str().unwrap_or_default());
        }
    }
    if let Some(files) = config.get("delete_files").and_then(Value::as_array) {
        for rel in files.iter().filter_map(Value::as_str) {
            let _ = std::fs::remove_file(rel);
        }
    }

    if let Some(path) = config.get("fixture").and_then(Value::as_str)
        && let Ok(bytes) = std::fs::read(path)
    {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(&bytes);
        let _ = out.flush();
    }
    if first_line_mode {
        let mut rest = String::new();
        let _ = std::io::stdin().read_to_string(&mut rest);
    }
    if config.get("hang").and_then(Value::as_bool).unwrap_or(false) {
        loop {
            sleep(Duration::from_secs(1));
        }
    }
    let code = config.get("exit_code").and_then(Value::as_i64).unwrap_or(0);
    std::process::exit(i32::try_from(code).unwrap_or(1));
}
