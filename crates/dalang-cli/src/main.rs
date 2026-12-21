fn main() {
    let code = dalang_cli::main_with(
        std::env::args_os().collect(),
        dalang_adapters::HostEnv::from_process(),
        &mut std::io::stdin().lock(),
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    );
    std::process::exit(code);
}
