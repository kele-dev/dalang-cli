// No console window behind the app in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The CLI in the terminal panel starts this program as its MCP server: no window then.
    if std::env::args_os().nth(1).is_some_and(|a| a == "mcp") {
        std::process::exit(mandor_dev::serve_mcp());
    }
    mandor_dev::run();
}
