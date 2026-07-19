use clap::Parser;
use clawmark::cli::{Cli, Commands};
use clawmark::runner::RunError;
use clawmark::{doctor, report, runner};
use tokio::runtime::Builder;

/// Structured exit codes returned by clawmark.
///
/// - 0: success
/// - 1: validation error (bad flags/args, invalid variant files, out-dir already exists, malformed inputs)
/// - 2: run failed (agent invocation phase failed)
/// - 3: harness failure (SWE-bench harness invocation or result-parsing failed)
const EXIT_VALIDATION: i32 = 1;
const EXIT_RUN_FAILED: i32 = 2;
const EXIT_HARNESS_FAILED: i32 = 3;

fn main() {
    let (exit_code, message) = match run(Cli::parse().command) {
        Ok(code) => (code, None),
        Err((code, msg)) => (code, Some(msg)),
    };
    if let Some(msg) = message {
        eprintln!("error: {msg}");
    }
    std::process::exit(exit_code);
}

fn run(command: Commands) -> Result<i32, (i32, String)> {
    match command {
        Commands::Doctor => Ok(doctor::run_doctor()),
        Commands::Run(args) => {
            let validated = args.validate().map_err(|e| (EXIT_VALIDATION, e))?;
            let rt = Builder::new_multi_thread().build().map_err(|e| {
                (
                    EXIT_VALIDATION,
                    format!("failed to build tokio runtime: {e}"),
                )
            })?;
            rt.block_on(runner::run_all(&validated))
                .map_err(|e| match e {
                    RunError::RunFailed(msg) => (EXIT_RUN_FAILED, msg),
                    RunError::HarnessFailed(msg) => (EXIT_HARNESS_FAILED, msg),
                })?;
            Ok(0)
        }
        Commands::Report(args) => {
            args.validate().map_err(|e| (EXIT_VALIDATION, e))?;
            let computed = report::compute_report(&args.out).map_err(|e| (EXIT_VALIDATION, e))?;
            report::render_terminal_table(&computed);
            if args.show_patches {
                if let Err(message) = report::render_patches(&args.out) {
                    eprintln!("warning: could not render patches: {message}");
                }
            }
            report::write_report_json(&args.out, &computed).map_err(|e| (EXIT_VALIDATION, e))?;
            Ok(0)
        }
    }
}

#[cfg(test)]
mod tests {
    use clawmark::runner::RunError;

    use super::*;

    #[test]
    fn exit_code_constants_have_correct_values() {
        assert_eq!(EXIT_VALIDATION, 1);
        assert_eq!(EXIT_RUN_FAILED, 2);
        assert_eq!(EXIT_HARNESS_FAILED, 3);
    }

    #[test]
    fn run_error_maps_to_correct_exit_code() {
        let run_failed = RunError::RunFailed("agent failed".to_string());
        let harness_failed = RunError::HarnessFailed("harness failed".to_string());

        let (run_code, run_msg) = match run_failed {
            RunError::RunFailed(msg) => (EXIT_RUN_FAILED, msg),
            RunError::HarnessFailed(msg) => (EXIT_HARNESS_FAILED, msg),
        };
        assert_eq!(run_code, 2);
        assert_eq!(run_msg, "agent failed");

        let (harness_code, harness_msg) = match harness_failed {
            RunError::RunFailed(msg) => (EXIT_RUN_FAILED, msg),
            RunError::HarnessFailed(msg) => (EXIT_HARNESS_FAILED, msg),
        };
        assert_eq!(harness_code, 3);
        assert_eq!(harness_msg, "harness failed");
    }
}
