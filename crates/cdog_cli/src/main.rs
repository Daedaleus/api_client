//! `clidog`: see the `cdog_cli` crate.

fn main() -> std::process::ExitCode {
    cdog_cli::main(std::env::args_os())
}
