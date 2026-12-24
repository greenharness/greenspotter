//! Running another program: the one place greenspotter starts a subprocess.
//! Stdin is /dev/null unless the caller passes input, and the exit and both pipe reads are bounded
//! (reliability.every-wait-is-bounded). The exit is bounded by the caller's deadline. Both pipes share
//! one end, `max(start + deadline, exit + 1 s)`, fixed when the exit is seen, so a slow read is not
//! reported as a held pipe and the 1 s is never paid twice. A program still running at the deadline
//! (`TimedOut`) is told apart from one that exited while its output was still held open at that end
//! (`PipeHeld`).
//!
//! Every stream is read to its end, so no program blocks on a full pipe, but only a bounded part of it
//! is kept and the rest is counted and dropped: of an answer, the first `KEPT_ANSWER_BYTES` (1 GiB) of
//! stdout (a program that succeeds after printing more is a failure, never a cut answer) and the first
//! `KEPT_STDERR_BYTES` (16 KiB) of stderr; of a run whose stderr is reported, its last
//! `KEPT_STDERR_BYTES`; of a run judged by its status alone, nothing.

use std::collections::VecDeque;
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
const KEPT_ANSWER_BYTES: usize = 1024 * 1024 * 1024;
const KEPT_STDERR_BYTES: usize = 16 * 1024;

/// What of a stream is kept in memory; the rest is read and dropped.
#[derive(Clone, Copy)]
enum Keep {
    Nothing,
    /// At most this many bytes from the start.
    First(usize),
    /// At most this many bytes from the end.
    Last(usize),
}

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
    run_fed(
        program,
        args,
        dir,
        deadline,
        None,
        Keep::First(KEPT_ANSWER_BYTES),
        Keep::First(KEPT_STDERR_BYTES),
    )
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
    run_fed(
        program,
        args,
        dir,
        deadline,
        Some(input),
        Keep::First(KEPT_ANSWER_BYTES),
        Keep::First(KEPT_STDERR_BYTES),
    )
}

fn run_fed(
    program: &str,
    args: &[&str],
    dir: &Path,
    deadline: Duration,
    input: Option<Vec<u8>>,
    keep_stdout: Keep,
    keep_stderr: Keep,
) -> Result<Vec<u8>, Failure> {
    match launch(
        program,
        args,
        dir,
        deadline,
        input,
        keep_stdout,
        keep_stderr,
    )? {
        Finished::TimedOut { .. } => Err(timed_out(program, deadline)),
        Finished::PipeHeld { status, .. } => Err(Failure::Failed(pipe_held(program, status))),
        Finished::Exited {
            status,
            printed,
            complained,
        } => {
            if !status.success() {
                let complaint = String::from_utf8_lossy(&complained.bytes);
                let first = complaint.lines().next().unwrap_or("").trim();
                return Err(Failure::Failed(format!(
                    "`{program}` failed ({status}): {first}"
                )));
            }
            match keep_stdout {
                Keep::First(cap) if printed.dropped > 0 => Err(Failure::Failed(format!(
                    "`{program}` printed more than {}, the most greenspotter keeps",
                    describe_bytes(cap)
                ))),
                Keep::Nothing | Keep::First(_) | Keep::Last(_) => Ok(printed.bytes),
            }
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
    let finished = launch(
        program,
        args,
        dir,
        deadline,
        None,
        Keep::Nothing,
        Keep::Nothing,
    )?;
    Ok(match finished {
        Finished::TimedOut { .. } => Ended::TimedOut,
        Finished::PipeHeld { status, .. } => Ended::PipeHeld(status),
        Finished::Exited { status, .. } => Ended::Exited(status),
    })
}

/// How a program ended, with the last of what it wrote to standard error;
/// `dropped` counts the bytes written before `stderr` that were not kept.
pub(crate) enum EndedWithStderr {
    Exited {
        status: ExitStatus,
        stderr: String,
        dropped: u64,
    },
    /// Exited, but its stdout or stderr was still held open; `stderr` is what
    /// had been read by then.
    PipeHeld {
        status: ExitStatus,
        stderr: String,
        dropped: u64,
    },
    TimedOut {
        stderr: String,
        dropped: u64,
    },
}

/// The same as `run_status`, keeping the last `KEPT_STDERR_BYTES` of the
/// program's standard error (lossy UTF-8) instead of discarding it.
pub(crate) fn run_status_with_stderr(
    program: &str,
    args: &[&str],
    dir: &Path,
    deadline: Duration,
) -> Result<EndedWithStderr, Failure> {
    let finished = launch(
        program,
        args,
        dir,
        deadline,
        None,
        Keep::Nothing,
        Keep::Last(KEPT_STDERR_BYTES),
    )?;
    let text = |kept: &Kept| String::from_utf8_lossy(&kept.bytes).into_owned();
    Ok(match finished {
        Finished::TimedOut { complained } => EndedWithStderr::TimedOut {
            stderr: text(&complained),
            dropped: complained.dropped,
        },
        Finished::PipeHeld { status, complained } => EndedWithStderr::PipeHeld {
            status,
            stderr: text(&complained),
            dropped: complained.dropped,
        },
        Finished::Exited {
            status, complained, ..
        } => EndedWithStderr::Exited {
            status,
            stderr: text(&complained),
            dropped: complained.dropped,
        },
    })
}

enum Finished {
    TimedOut {
        complained: Kept,
    },
    PipeHeld {
        status: ExitStatus,
        complained: Kept,
    },
    Exited {
        status: ExitStatus,
        printed: Kept,
        complained: Kept,
    },
}

fn launch(
    program: &str,
    args: &[&str],
    dir: &Path,
    deadline: Duration,
    input: Option<Vec<u8>>,
    keep_stdout: Keep,
    keep_stderr: Keep,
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
    let stdout = drain(child.stdout.take(), keep_stdout);
    let stderr = drain(child.stderr.take(), keep_stderr);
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
                    collected.kept
                } else {
                    Kept::default()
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
            complained: complained.kept,
        });
    }
    Ok(Finished::Exited {
        status,
        printed: printed.kept,
        complained: complained.kept,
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

/// A byte cap in MiB from one MiB up, in bytes below it, as `describe` does
/// for a deadline.
fn describe_bytes(cap: usize) -> String {
    const MIB: usize = 1024 * 1024;
    if cap < MIB {
        format!("{cap} bytes")
    } else {
        format!("{} MiB", cap / MIB)
    }
}

/// What was kept of a stream, and how many of its bytes were not.
#[derive(Default)]
struct Kept {
    bytes: Vec<u8>,
    dropped: u64,
}

/// What a drain holds while it reads: a ring, so that dropping from the front
/// of a full tail does not shift the rest.
#[derive(Default)]
struct Held {
    bytes: VecDeque<u8>,
    dropped: u64,
}

impl Held {
    /// Takes in `chunk`, never holding more than the cap `keep` names.
    fn push(&mut self, chunk: &[u8], keep: Keep) {
        let dropped = match keep {
            Keep::Nothing => chunk.len(),
            Keep::First(cap) => {
                let taken = chunk.len().min(cap.saturating_sub(self.bytes.len()));
                self.bytes.extend(&chunk[..taken]);
                chunk.len() - taken
            }
            Keep::Last(cap) => {
                let skipped = chunk.len().saturating_sub(cap);
                let added = &chunk[skipped..];
                let evicted = (self.bytes.len() + added.len()).saturating_sub(cap);
                self.bytes.drain(..evicted);
                self.bytes.extend(added);
                skipped + evicted
            }
        };
        self.dropped += dropped as u64;
    }
}

/// A stream being read on a thread of its own.
struct Drain {
    /// What has been read so far; `None` once the reader has taken it.
    buffer: Arc<Mutex<Option<Held>>>,
    /// Signalled once, at the end of the stream.
    ended: mpsc::Receiver<()>,
}

/// What a drain had read when it was collected.
struct Collected {
    kept: Kept,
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
        let held = self
            .buffer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or_default();
        let kept = Kept {
            bytes: held.bytes.into(),
            dropped: held.dropped,
        };
        Collected { kept, closed }
    }
}

/// Reads a stream to its end on a thread, keeping what `keep` says.
fn drain<R: Read + Send + 'static>(stream: Option<R>, keep: Keep) -> Drain {
    let (sender, ended) = mpsc::channel();
    let buffer = Arc::new(Mutex::new(Some(Held::default())));
    let shared = Arc::clone(&buffer);
    thread::spawn(move || {
        if let Some(mut stream) = stream {
            let mut chunk = [0; 8192];
            loop {
                match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(read) => {
                        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                        if let Some(held) = held.as_mut() {
                            held.push(&chunk[..read], keep);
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

    fn drained(input: &[u8], keep: Keep) -> Kept {
        let stream = std::io::Cursor::new(input.to_vec());
        let collected = drain(Some(stream), keep).collect(Instant::now() + DEADLINE);
        assert!(collected.closed);
        collected.kept
    }

    #[test]
    fn a_tail_keeps_the_last_bytes_and_counts_the_dropped_ones() {
        let kept = drained(b"abcdefgh", Keep::Last(3));
        assert_eq!((kept.bytes, kept.dropped), (b"fgh".to_vec(), 5));
    }

    #[test]
    fn a_head_keeps_the_first_bytes_and_counts_the_dropped_ones() {
        let kept = drained(b"abcdefgh", Keep::First(3));
        assert_eq!((kept.bytes, kept.dropped), (b"abc".to_vec(), 5));
    }

    #[test]
    fn nothing_keeps_no_byte() {
        let kept = drained(b"abcdefgh", Keep::Nothing);
        assert_eq!((kept.bytes, kept.dropped), (Vec::new(), 8));
    }

    #[test]
    fn a_stream_of_exactly_the_cap_loses_nothing() {
        for keep in [Keep::First(8), Keep::Last(8)] {
            let kept = drained(b"abcdefgh", keep);
            assert_eq!((kept.bytes, kept.dropped), (b"abcdefgh".to_vec(), 0));
        }
    }

    #[test]
    fn what_is_held_never_passes_the_cap() {
        for (keep, last) in [(Keep::First(4), b"abcd"), (Keep::Last(4), b"hijk")] {
            let mut held = Held::default();
            for chunk in [&b"abc"[..], b"de", b"fghij", b"", b"k"] {
                held.push(chunk, keep);
                assert!(held.bytes.len() <= 4);
            }
            assert_eq!(held.dropped, 7);
            assert_eq!(Vec::from(held.bytes), last);
        }
    }

    #[cfg(unix)]
    fn shell(script: &str, keep_stdout: Keep) -> Result<Vec<u8>, Failure> {
        run_fed(
            "/bin/sh",
            &["-c", script],
            Path::new("."),
            DEADLINE,
            None,
            keep_stdout,
            Keep::First(KEPT_STDERR_BYTES),
        )
    }

    #[cfg(unix)]
    #[test]
    fn a_build_s_stderr_keeps_its_last_16_kib_and_counts_the_rest() {
        let script = "head -c 3145728 /dev/zero >&2; printf '\\nlast\\n' >&2";
        let ended = run_status_with_stderr("/bin/sh", &["-c", script], Path::new("."), DEADLINE);
        let Ok(EndedWithStderr::Exited {
            stderr, dropped, ..
        }) = ended
        else {
            panic!("the shell must exit");
        };
        assert_eq!(stderr.len(), 16 * 1024);
        assert_eq!(dropped, 3_145_728 + 6 - 16 * 1024);
        assert!(stderr.ends_with("\nlast\n"));
    }

    #[cfg(unix)]
    #[test]
    fn an_answer_over_its_cap_is_a_failure_and_not_a_cut_answer() {
        assert_eq!(
            shell("printf abcdefgh", Keep::First(4)),
            Err(Failure::Failed(
                "`/bin/sh` printed more than 4 bytes, the most greenspotter keeps".to_string()
            ))
        );
        assert_eq!(shell("printf abcd", Keep::First(4)), Ok(b"abcd".to_vec()));
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_program_over_its_answer_cap_reports_its_failure() {
        assert_eq!(
            shell("printf abcdefgh; echo boom >&2; exit 1", Keep::First(4)),
            Err(Failure::Failed(
                "`/bin/sh` failed (exit status: 1): boom".to_string()
            ))
        );
    }

    #[test]
    fn the_answer_cap_is_described_in_mib() {
        assert_eq!(describe_bytes(KEPT_ANSWER_BYTES), "1024 MiB");
    }

    #[cfg(unix)]
    #[test]
    fn the_first_stderr_line_is_shown_however_much_follows() {
        let script = "echo first >&2; head -c 1048576 /dev/zero >&2; exit 1";
        assert_eq!(
            run("/bin/sh", &["-c", script], Path::new("."), DEADLINE),
            Err(Failure::Failed(
                "`/bin/sh` failed (exit status: 1): first".to_string()
            ))
        );
    }
}
