//! Running another program: the one place greenspotter starts a subprocess.
//! Stdin is /dev/null unless the caller passes input, and the exit and both pipe reads are bounded
//! (reliability.every-wait-is-bounded). The exit is bounded by the caller's deadline. Both pipes share
//! one end, `max(start + deadline, exit + 1 s)`, fixed when the exit is seen, so a slow read is not
//! reported as a held pipe and the 1 s is never paid twice. A program still running at the deadline
//! (`TimedOut`) is told apart from one that exited while its output was still held open at that end
//! (`PipeHeld`).

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) const DEADLINE: Duration = Duration::from_secs(30);
const KILLED_STDERR_WAIT: Duration = Duration::from_secs(1);
const EXITED_PIPE_WAIT: Duration = Duration::from_secs(1);
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Why a program gave no answer.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The program could not be started because it does not exist.
    Missing(String),
    /// Started, but timed out, could not be waited for or exited non-zero.
    Failed(String),
}

impl Failure {
    pub(crate) fn into_message(self) -> String {
        match self {
            Failure::Missing(message) | Failure::Failed(message) => message,
        }
    }
}

/// Runs `program args…` in `dir` and returns its standard output as text;
/// bytes that are not UTF-8 are replaced.
pub(crate) fn run(
    program: &str,
    args: &[&str],
    dir: &Path,
    deadline: Duration,
) -> Result<String, Failure> {
    run_bytes(program, args, dir, deadline)
        .map(|printed| String::from_utf8_lossy(&printed).into_owned())
}

/// Runs `program args…` in `dir` and returns its standard output unchanged.
/// The exit is bounded by `deadline` and both pipe reads by the shared end the
/// module doc gives; a non-zero exit reports the first line of standard error.
pub(crate) fn run_bytes(
    program: &str,
    args: &[&str],
    dir: &Path,
    deadline: Duration,
) -> Result<Vec<u8>, Failure> {
    run_fed(program, args, dir, deadline, None)
}

/// The same as `run_bytes`, with `input` written to the program's standard
/// input on a thread of its own, so a program that prints while it reads
/// cannot deadlock against the write.
pub(crate) fn run_with_input(
    program: &str,
    args: &[&str],
    dir: &Path,
    deadline: Duration,
    input: Vec<u8>,
) -> Result<Vec<u8>, Failure> {
    run_fed(program, args, dir, deadline, Some(input))
}

fn run_fed(
    program: &str,
    args: &[&str],
    dir: &Path,
    deadline: Duration,
    input: Option<Vec<u8>>,
) -> Result<Vec<u8>, Failure> {
    match launch(program, args, dir, deadline, input)? {
        Finished::TimedOut { .. } => Err(timed_out(program, deadline)),
        Finished::PipeHeld { status, .. } => Err(Failure::Failed(pipe_held(program, status))),
        Finished::Exited {
            status,
            printed,
            complained,
        } => {
            if !status.success() {
                let complaint = String::from_utf8_lossy(&complained);
                let first = complaint.lines().next().unwrap_or("").trim();
                return Err(Failure::Failed(format!(
                    "`{program}` failed ({status}): {first}"
                )));
            }
            Ok(printed)
        }
    }
}

/// How a program ended, with its exit status as a value.
pub(crate) enum Ended {
    Exited(ExitStatus),
    /// Exited, but its stdout or stderr was still held open.
    PipeHeld(ExitStatus),
    TimedOut,
}

/// Runs `program args…` in `dir` with stdin from /dev/null and returns how it
/// ended, whatever its exit status; only a program that cannot be started or
/// waited for is a `Failure`.
pub(crate) fn run_status(
    program: &str,
    args: &[&str],
    dir: &Path,
    deadline: Duration,
) -> Result<Ended, Failure> {
    Ok(match launch(program, args, dir, deadline, None)? {
        Finished::TimedOut { .. } => Ended::TimedOut,
        Finished::PipeHeld { status, .. } => Ended::PipeHeld(status),
        Finished::Exited { status, .. } => Ended::Exited(status),
    })
}

/// How a program ended, with what it wrote to standard error.
pub(crate) enum EndedWithStderr {
    Exited {
        status: ExitStatus,
        stderr: String,
    },
    /// Exited, but its stdout or stderr was still held open; `stderr` is what
    /// had been read by then.
    PipeHeld {
        status: ExitStatus,
        stderr: String,
    },
    TimedOut {
        stderr: String,
    },
}

/// The same as `run_status`, keeping the program's standard error (lossy
/// UTF-8) instead of discarding it.
pub(crate) fn run_status_with_stderr(
    program: &str,
    args: &[&str],
    dir: &Path,
    deadline: Duration,
) -> Result<EndedWithStderr, Failure> {
    Ok(match launch(program, args, dir, deadline, None)? {
        Finished::TimedOut { complained } => EndedWithStderr::TimedOut {
            stderr: String::from_utf8_lossy(&complained).into_owned(),
        },
        Finished::PipeHeld { status, complained } => EndedWithStderr::PipeHeld {
            status,
            stderr: String::from_utf8_lossy(&complained).into_owned(),
        },
        Finished::Exited {
            status, complained, ..
        } => EndedWithStderr::Exited {
            status,
            stderr: String::from_utf8_lossy(&complained).into_owned(),
        },
    })
}

enum Finished {
    TimedOut {
        complained: Vec<u8>,
    },
    PipeHeld {
        status: ExitStatus,
        complained: Vec<u8>,
    },
    Exited {
        status: ExitStatus,
        printed: Vec<u8>,
        complained: Vec<u8>,
    },
}

fn launch(
    program: &str,
    args: &[&str],
    dir: &Path,
    deadline: Duration,
    input: Option<Vec<u8>>,
) -> Result<Finished, Failure> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|cause| {
            let message = format!("cannot run `{program}`: {cause}");
            if cause.kind() == std::io::ErrorKind::NotFound {
                Failure::Missing(message)
            } else {
                Failure::Failed(message)
            }
        })?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        thread::spawn(move || {
            // A program that exits before reading everything closes the pipe;
            // its exit status reports that, not this write.
            stdin.write_all(&input).ok();
        });
    }
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() >= deadline => {
                // The process is being abandoned: a failed kill or wait
                // changes nothing about the timeout reported below.
                child.kill().ok();
                // holds-until: a killed program stuck in the kernel is seen here;
                // bound this wait after.
                child.wait().ok();
                // The killed program's pipe closes with it; a grandchild
                // holding it open leaves nothing to report.
                let collected = stderr.collect(Instant::now() + KILLED_STDERR_WAIT);
                let complained = if collected.closed {
                    collected.bytes
                } else {
                    Vec::new()
                };
                return Ok(Finished::TimedOut { complained });
            }
            Ok(None) => thread::sleep(POLL_INTERVAL),
            Err(cause) => {
                return Err(Failure::Failed(format!(
                    "cannot wait for `{program}`: {cause}"
                )))
            }
        }
    };
    // A grandchild that inherited a pipe can hold it open after the program
    // exits: both reads are bounded by the same end.
    let end = started + pipe_end(deadline, started.elapsed());
    let printed = stdout.collect(end);
    let complained = stderr.collect(end);
    if !(printed.closed && complained.closed) {
        return Ok(Finished::PipeHeld {
            status,
            complained: complained.bytes,
        });
    }
    Ok(Finished::Exited {
        status,
        printed: printed.bytes,
        complained: complained.bytes,
    })
}

/// How long after its start a program's pipes are waited for, given how long
/// after its start its exit was seen.
fn pipe_end(deadline: Duration, exited_after: Duration) -> Duration {
    deadline.max(exited_after + EXITED_PIPE_WAIT)
}

/// What is said of a program that exited while its output was still held open.
pub(crate) fn pipe_held(command: &str, status: ExitStatus) -> String {
    format!("`{command}` exited ({status}), but a process it started still held its output open")
}

fn timed_out(program: &str, deadline: Duration) -> Failure {
    Failure::Failed(format!(
        "`{program}` did not answer within {}",
        describe(deadline)
    ))
}

/// Whole seconds from one second up, milliseconds below it, so a short
/// deadline is never reported as "0 s".
fn describe(deadline: Duration) -> String {
    if deadline < Duration::from_secs(1) {
        format!("{} ms", deadline.as_millis())
    } else {
        format!("{} s", deadline.as_secs())
    }
}

/// A stream being read on a thread of its own.
struct Drain {
    /// What has been read so far; `None` once the reader has taken it.
    buffer: Arc<Mutex<Option<Vec<u8>>>>,
    /// Signalled once, at the end of the stream.
    ended: mpsc::Receiver<()>,
}

/// What a drain had read when it was collected.
struct Collected {
    bytes: Vec<u8>,
    /// Whether the stream had reached its end.
    closed: bool,
}

impl Drain {
    /// Waits for the end of the stream no later than `end`, then takes what was
    /// read, once: a process that keeps writing cannot extend the wait, and the
    /// drain keeps nothing it reads afterwards.
    fn collect(self, end: Instant) -> Collected {
        let left = end.saturating_duration_since(Instant::now());
        let closed = self.ended.recv_timeout(left).is_ok();
        let bytes = self
            .buffer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or_default();
        Collected { bytes, closed }
    }
}

/// Reads a stream to its end on a thread.
fn drain<R: Read + Send + 'static>(stream: Option<R>) -> Drain {
    let (sender, ended) = mpsc::channel();
    let buffer = Arc::new(Mutex::new(Some(Vec::new())));
    let shared = Arc::clone(&buffer);
    // holds-until: a program prints more than memory can hold before its limit;
    // cap the bytes kept after.
    thread::spawn(move || {
        if let Some(mut stream) = stream {
            let mut chunk = [0; 8192];
            loop {
                match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(read) => {
                        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                        if let Some(text) = held.as_mut() {
                            text.extend_from_slice(&chunk[..read]);
                        }
                    }
                    Err(cause) if cause.kind() == std::io::ErrorKind::Interrupted => {}
                    // A stream that stops mid-read leaves what was read; the
                    // exit status and the caller's decode report the failure.
                    Err(_) => break,
                }
            }
        }
        sender.send(()).ok(); // nobody waits for this stream any more
    });
    Drain { buffer, ended }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deadline_under_a_second_is_described_in_milliseconds() {
        assert_eq!(describe(Duration::from_millis(300)), "300 ms");
        assert_eq!(describe(Duration::from_secs(30)), "30 s");
        assert_eq!(describe(Duration::from_millis(1500)), "1 s");
    }

    #[test]
    fn the_pipes_of_a_program_that_exits_early_are_waited_for_until_the_limit() {
        let limit = Duration::from_secs(10);
        assert_eq!(pipe_end(limit, Duration::from_secs(2)), limit);
    }

    #[test]
    fn the_pipes_of_a_program_that_exits_late_are_waited_for_1_s_after_the_exit() {
        let limit = Duration::from_secs(10);
        for (exited_after, end) in [(9_500, 10_500), (10_000, 11_000), (12_000, 13_000)] {
            assert_eq!(
                pipe_end(limit, Duration::from_millis(exited_after)),
                Duration::from_millis(end)
            );
        }
    }

    #[test]
    fn a_program_that_does_not_exist_is_missing() {
        let answer = run(
            "greenspotter-no-such-program",
            &[],
            Path::new("."),
            Duration::from_secs(1),
        );
        assert!(matches!(answer, Err(Failure::Missing(_))));
    }
}
