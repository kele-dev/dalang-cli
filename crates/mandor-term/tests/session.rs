//! Runs a real program in the pseudo-terminal: what the user types reaches it, its output
//! comes back as text, and the exit code is reported.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use mandor_term::{TermSpec, Terminal};

fn env() -> Vec<(String, String)> {
    std::env::vars().collect()
}

fn wait_for(rx: &mpsc::Receiver<String>, want: &str, out: &mut String) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !out.contains(want) {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(s) => out.push_str(&s),
            Err(_) => panic!("never saw {want:?}; output so far: {out:?}"),
        }
    }
}

#[cfg(unix)]
fn spec(script: &str) -> TermSpec {
    TermSpec {
        program: PathBuf::from("/bin/sh"),
        args: vec!["-c".into(), script.into()],
        cwd: std::env::temp_dir(),
        env: env(),
        cols: 80,
        rows: 24,
    }
}

#[cfg(windows)]
fn spec(script: &str) -> TermSpec {
    let comspec =
        std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
    TermSpec {
        program: PathBuf::from(comspec),
        args: vec!["/D".into(), "/V:ON".into(), "/C".into(), script.into()],
        cwd: std::env::temp_dir(),
        env: env(),
        cols: 80,
        rows: 24,
    }
}

#[cfg(unix)]
const ECHO_LINE: &str = "read x; echo got:$x; exit 3";
#[cfg(windows)]
const ECHO_LINE: &str = "set /p x=& echo got:!x!& exit /b 3";

#[test]
fn typed_input_reaches_the_program_and_its_output_comes_back() {
    let (out_tx, out_rx) = mpsc::channel();
    let (exit_tx, exit_rx) = mpsc::channel();
    let term = Terminal::spawn(
        &spec(ECHO_LINE),
        move |s| {
            let _ = out_tx.send(s);
        },
        move |code| {
            let _ = exit_tx.send(code);
        },
    )
    .expect("spawn");
    term.resize(100, 30).expect("resize");
    let mut out = String::new();
    // ConPTY asks where the cursor is before it starts the program; a terminal answers
    // (xterm does in the app), so the test answers too.
    if cfg!(windows) {
        wait_for(&out_rx, "\x1b[6n", &mut out);
        term.write_input(b"\x1b[1;1R").expect("answer");
    }
    term.write_input(b"halo\r").expect("type");
    wait_for(&out_rx, "got:halo", &mut out);
    let code = exit_rx.recv_timeout(Duration::from_secs(20)).expect("exit");
    assert_eq!(code, Some(3), "{out:?}");
    assert!(term.has_exited());
}

#[test]
fn killing_ends_a_program_that_waits_for_input() {
    let (exit_tx, exit_rx) = mpsc::channel();
    let term = Terminal::spawn(
        &spec(ECHO_LINE),
        |_| {},
        move |code| {
            let _ = exit_tx.send(code);
        },
    )
    .expect("spawn");
    term.kill();
    exit_rx
        .recv_timeout(Duration::from_secs(20))
        .expect("the program kept running after kill");
}

#[test]
fn a_missing_folder_is_refused() {
    let mut s = spec(ECHO_LINE);
    s.cwd = std::env::temp_dir().join("mandor-term-no-such-folder");
    let err = Terminal::spawn(&s, |_| {}, |_| {}).expect_err("missing folder");
    assert!(err.contains("does not exist"), "{err}");
}
