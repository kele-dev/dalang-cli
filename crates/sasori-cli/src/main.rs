fn main() {
    // Stdin and stdout are not locked here: `sasori mcp` hands them to the MCP transport.
    let code = sasori_cli::main_with(
        std::env::args_os().collect(),
        sasori_adapters::HostEnv::from_process(),
        &mut std::io::stdin(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    std::process::exit(code);
}
