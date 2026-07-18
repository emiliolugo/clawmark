use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const TICK_INTERVAL: Duration = Duration::from_millis(250);

/// Cloneable handle shared across tasks. Cheap to clone (an `Arc` bump).
///
/// In TTY mode, event methods only mutate shared state; the background
/// ticker thread owned by `ProgressTicker` is the single writer to stderr.
/// In non-TTY mode, event methods write plain lines to stderr directly.
#[derive(Clone)]
pub struct Progress {
    inner: Arc<Mutex<State>>,
    enabled: bool,
}

struct State {
    total: usize,
    completed: usize,
    running: Vec<String>,
    current_variant: String,
    start: Instant,
    pending: Vec<String>,
}

impl Progress {
    /// Start tracking a run of `total` agent invocations.
    ///
    /// Spawns a background ticker thread only when stderr is a TTY.
    pub fn start(total: usize) -> ProgressTicker {
        let enabled = std::io::stderr().is_terminal();
        let inner = Arc::new(Mutex::new(State {
            total,
            completed: 0,
            running: Vec::new(),
            current_variant: String::new(),
            start: Instant::now(),
            pending: Vec::new(),
        }));
        let progress = Progress { inner, enabled };
        let stop = Arc::new(AtomicBool::new(false));
        let handle = if enabled {
            let progress = progress.clone();
            let stop = Arc::clone(&stop);
            Some(std::thread::spawn(move || ticker_loop(&progress, &stop)))
        } else {
            None
        };
        ProgressTicker {
            stop,
            handle,
            progress,
            finished: false,
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Record the variant currently being run. Non-TTY mode logs it immediately.
    pub fn set_variant(&self, label: &str) {
        let mut state = self.lock();
        state.current_variant = label.to_string();
        if self.enabled {
            return;
        }
        drop(state);
        eprintln!("== variant {label} ==");
    }

    /// Record that a task started. Non-TTY mode logs it immediately.
    pub fn task_started(&self, instance_id: &str) {
        let mut state = self.lock();
        state.running.push(instance_id.to_string());
        if self.enabled {
            return;
        }
        let variant = state.current_variant.clone();
        drop(state);
        eprintln!("[{variant}] {instance_id}");
    }

    /// Record that a task finished, advancing the completed count. If `error`
    /// is `Some`, an error line is queued (TTY mode) or logged immediately
    /// (non-TTY mode).
    pub fn task_finished(&self, instance_id: &str, error: Option<&str>) {
        let mut state = self.lock();
        if let Some(pos) = state.running.iter().position(|id| id == instance_id) {
            state.running.remove(pos);
        }
        state.completed += 1;
        let Some(err) = error else { return };
        let variant = state.current_variant.clone();
        let line = format!("[{variant}] {instance_id}: error: {err}");
        if self.enabled {
            state.pending.push(line);
        } else {
            drop(state);
            eprintln!("{line}");
        }
    }

    /// Log a general line above the bar (TTY mode) or immediately (non-TTY mode).
    pub fn log(&self, msg: &str) {
        if self.enabled {
            self.lock().pending.push(msg.to_string());
        } else {
            eprintln!("{msg}");
        }
    }
}

fn ticker_loop(progress: &Progress, stop: &AtomicBool) {
    while !stop.load(Ordering::Acquire) {
        std::thread::sleep(TICK_INTERVAL);
        render_tick(progress);
    }
}

fn render_tick(progress: &Progress) {
    let (pending, line) = {
        let mut state = progress.lock();
        let pending = std::mem::take(&mut state.pending);
        let line = render(&state);
        (pending, line)
    };
    let mut err = std::io::stderr().lock();
    for p in pending {
        let _ = write!(err, "\r\x1b[K{p}\n");
    }
    let _ = write!(err, "\r\x1b[K{line}");
    let _ = err.flush();
}

fn render(state: &State) -> String {
    let elapsed = fmt_elapsed(state.start.elapsed().as_secs());
    let middle = match state.running.len() {
        1 => format!("{} (variant {})", state.running[0], state.current_variant),
        0 => format!("variant {}", state.current_variant),
        n => format!("{n} running \u{b7} variant {}", state.current_variant),
    };
    format!(
        "clawmark  {}/{} done \u{b7} {middle} \u{b7} {elapsed} elapsed",
        state.completed, state.total
    )
}

/// Format a duration in seconds as `MM:SS`, or `H:MM:SS` once it reaches an hour.
fn fmt_elapsed(total_secs: u64) -> String {
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

/// RAII owner of the background ticker thread. Held only by `run_all`.
pub struct ProgressTicker {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    progress: Progress,
    finished: bool,
}

impl ProgressTicker {
    /// Returns a clone of the inner `Progress` handle to pass into task code.
    pub fn handle(&self) -> Progress {
        self.progress.clone()
    }

    /// Stop the ticker thread and erase the bar line from stderr.
    pub fn finish(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if self.finished {
            return;
        }
        self.finished = true;
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        if self.progress.enabled {
            let mut err = std::io::stderr();
            let _ = write!(err, "\r\x1b[K");
            let _ = err.flush();
        }
    }
}

impl Drop for ProgressTicker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_elapsed_formats_minutes_and_seconds() {
        assert_eq!(fmt_elapsed(0), "00:00");
        assert_eq!(fmt_elapsed(9), "00:09");
        assert_eq!(fmt_elapsed(65), "01:05");
        assert_eq!(fmt_elapsed(3599), "59:59");
        assert_eq!(fmt_elapsed(3661), "1:01:01");
    }

    fn test_state(total: usize, completed: usize, running: Vec<String>, variant: &str) -> State {
        State {
            total,
            completed,
            running,
            current_variant: variant.to_string(),
            start: Instant::now(),
            pending: Vec::new(),
        }
    }

    #[test]
    fn render_shows_single_running_task() {
        let state = test_state(15, 7, vec!["astropy__astropy-14182".to_string()], "B");
        let line = render(&state);
        assert!(line.contains("7/15 done"));
        assert!(line.contains("astropy__astropy-14182 (variant B)"));
    }

    #[test]
    fn render_shows_multi_running_count() {
        let state = test_state(15, 7, vec!["a".to_string(), "b".to_string()], "B");
        let line = render(&state);
        assert!(line.contains("2 running"));
        assert!(line.contains("variant B"));
    }

    #[test]
    fn render_shows_variant_only_when_none_running() {
        let state = test_state(15, 7, Vec::new(), "B");
        let line = render(&state);
        assert!(line.contains("variant B"));
        assert!(!line.contains("running"));
    }

    #[test]
    fn task_started_and_finished_update_state_in_non_tty_mode() {
        let progress = Progress {
            inner: Arc::new(Mutex::new(test_state(1, 0, Vec::new(), "A"))),
            enabled: false,
        };
        progress.task_started("astropy__astropy-14182");
        {
            let state = progress.lock();
            assert_eq!(state.running, vec!["astropy__astropy-14182".to_string()]);
        }
        progress.task_finished("astropy__astropy-14182", None);
        let state = progress.lock();
        assert_eq!(state.completed, 1);
        assert!(state.running.is_empty());
    }
}
