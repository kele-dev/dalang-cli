fn main() {
    // Stdin and stdout are not locked here: `mandor mcp` hands them to the MCP transport.
    let code = mandor_cli::main_with(
        std::env::args_os().collect(),
        mandor_adapters::HostEnv::from_process(),
        &mut std::io::stdin(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    std::process::exit(code);
}
