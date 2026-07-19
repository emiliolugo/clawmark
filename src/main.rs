use std::env;

use clap::Parser;
use clawmark::cli::{Cli, Commands};
use clawmark::{config, doctor, report, runner};
use tokio::runtime::Builder;

fn main() {
    let exit_code = match run(Cli::parse()) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    };
    std::process::exit(exit_code);
}

fn run(cli: Cli) -> Result<i32, String> {
    // Load clawmark.toml from the cwd (absent = Ok(None), malformed = Err).
    let cwd = env::current_dir().map_err(|e| format!("failed to read current directory: {e}"))?;
    let cfg = config::load(&cwd)?.unwrap_or_default();

    match cli.command {
        Commands::Doctor => Ok(doctor::run_doctor()),
        Commands::Run(mut args) => {
            config::apply_run_defaults(&mut args, &cfg);
            let validated = args.validate()?;
            let rt = Builder::new_multi_thread()
                .build()
                .map_err(|e| format!("failed to build tokio runtime: {e}"))?;
            rt.block_on(runner::run_all(&validated))?;
            Ok(0)
        }
        Commands::Report(mut args) => {
            config::apply_report_defaults(&mut args, &cfg);
            args.validate()?;
            let out = args.out.as_ref().expect("out is validated non-None above");
            let computed = report::compute_report(out)?;
            report::render_terminal_table(&computed);
            if args.show_patches {
                if let Err(message) = report::render_patches(out) {
                    eprintln!("warning: could not render patches: {message}");
                }
            }
            report::write_report_json(out, &computed)?;
            Ok(0)
        }
    }
}
