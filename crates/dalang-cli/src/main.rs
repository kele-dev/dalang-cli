fn main() {
    // Stdin and stdout are not locked here: `dalang mcp` hands them to the MCP transport.
    let code = dalang_cli::main_with(
        std::env::args_os().collect(),
        dalang_adapters::HostEnv::from_process(),
        &mut std::io::stdin(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    std::process::exit(code);
}
