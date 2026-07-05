use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Spawn `program` with `args`, enforcing a wall-clock timeout.
///
/// Returns the collected output on completion, or an error string describing a
/// spawn failure, wait failure, or timeout. The error string is prefixed with
/// `<program> failed: ...` / `<program> timed out ...` so callers can surface it
/// directly as a per-task error.
pub fn run_with_timeout(
    program: &str,
    args: &[impl AsRef<OsStr>],
    cwd: Option<&Path>,
    timeout: Duration,
) -> Result<Output, String> {
    let mut command = Command::new(program);
    command
        .args(args.iter().map(AsRef::as_ref))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        command.current_dir(dir);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("{program} failed: failed to spawn {program}: {e}"))?;

    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "{program} timed out after {}s",
                        timeout.as_secs()
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(format!("{program} failed: error waiting for process: {e}")),
        }
    }

    child
        .wait_with_output()
        .map_err(|e| format!("{program} failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn run_with_timeout_kills_overrunning_process() {
        // `sleep 30` far exceeds the 1s budget, so it must be killed and
        // reported as a timeout rather than blocking for the full duration.
        let argv = vec![OsString::from("30")];
        let started = Instant::now();
        let result = run_with_timeout("sleep", &argv, None, Duration::from_secs(1));
        let elapsed = started.elapsed();

        let err = result.expect_err("sleep 30 should time out under a 1s budget");
        assert!(err.contains("timed out"), "unexpected error: {err}");
        assert!(
            elapsed < Duration::from_secs(10),
            "timeout should fire promptly, took {elapsed:?}"
        );
    }

    #[test]
    fn run_with_timeout_returns_output_for_fast_process() {
        let argv = vec![OsString::from("clawmark-ok")];
        let output = run_with_timeout("echo", &argv, Some(Path::new(".")), Duration::from_secs(30))
            .expect("echo should complete within budget");
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("clawmark-ok"));
    }

    #[test]
    fn run_with_timeout_reports_spawn_failure() {
        let args: &[OsString] = &[];
        let err = run_with_timeout(
            "clawmark-nonexistent-binary-xyz",
            args,
            None,
            Duration::from_secs(5),
        )
        .expect_err("spawning a missing binary should fail");
        assert!(err.contains("failed to spawn"), "unexpected error: {err}");
    }
}
