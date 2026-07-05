use clap::Parser;
use clawmark::cli::{Cli, Commands};
use clawmark::{doctor, report, runner};
use tokio::runtime::Builder;

fn main() {
    let exit_code = match run(Cli::parse().command) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {message}");
            1
        }
    };
    std::process::exit(exit_code);
}

fn run(command: Commands) -> Result<i32, String> {
    match command {
        Commands::Doctor => Ok(doctor::run_doctor()),
        Commands::Run(args) => {
            let validated = args.validate()?;
            let rt = Builder::new_multi_thread()
                .build()
                .map_err(|e| format!("failed to build tokio runtime: {e}"))?;
            rt.block_on(runner::run_all(&validated))?;
            Ok(0)
        }
        Commands::Report(args) => {
            args.validate()?;
            let computed = report::compute_report(&args.out)?;
            report::render_terminal_table(&computed);
            if args.show_patches {
                if let Err(message) = report::render_patches(&args.out) {
                    eprintln!("warning: could not render patches: {message}");
                }
            }
            report::write_report_json(&args.out, &computed)?;
            Ok(0)
        }
    }
}
