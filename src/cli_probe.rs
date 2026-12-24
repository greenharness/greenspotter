//! `greenspotter cli-probe`: runs a program's own command line and checks the
//! help, version and unknown-flag exit statuses that cli.help.help-and-version
//! and cli.basics.exit-status decide. The program is started through
//! `process`, so stdin is /dev/null and each invocation has one deadline.

use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::Duration;

use greenspotter::config;

use crate::coverage::Failure;
use crate::process;

pub(crate) const USAGE: &str = "\
usage: greenspotter cli-probe [<program> [args...]]

Runs the program with stdin from /dev/null and a 10 s limit per invocation,
and checks that `-h`, `--help`, `--bogus --help` and `--version` each exit 0
and that an unknown flag exits 2. Any `args` are put before each flag, so
`greenspotter cli-probe mytool sub` probes `mytool sub --help`.

Prints one PASS or FAIL line per check, with the invocation and the exit
code observed.

With no program, reads `greenspotter.toml` at the repository root (the git
top level, else the current directory): for each `[[cli.programs]]` entry it
runs `build` (an argv array, from the root, no shell; its limit is the
entry's `build_timeout_seconds`, default 600 s, range 1 to 86400), starts
`run` (the program path, then any leading args) once with `--version` as a
warm-up (60 s limit, result ignored: macOS scans a fresh executable on its
first exec), then runs the five checks on it. With no greenspotter.toml or no
`[cli]` programs it prints `cli-probe: no [cli] programs declared` to stderr
and exits 0 (docs/formats.md).

exit status:
  0  every check passed
  1  a check failed
  2  usage error
  3  the program could not be started, or an invocation timed out, or a
     build failed or timed out, or an invocation or build exited with its
     output still held open by a process it started, or greenspotter.toml is
     unreadable or invalid (such as a `build_timeout_seconds` outside 1 to
     86400)
";

const DEADLINE: Duration = Duration::from_secs(10);
const DEFAULT_BUILD_DEADLINE: Duration = Duration::from_secs(600);
const MAX_BUILD_SECONDS: u64 = 86_400;
const BUILD_TIMEOUT_KEY: &str = "build_timeout_seconds";
const BUILD_STDERR_TAIL_LINES: usize = 20;
const WARM_UP_DEADLINE: Duration = Duration::from_secs(60);
const UNKNOWN_FLAG: &str = "--bogus-flag-for-probe";

/// The flags put after the program's own arguments, and the exit status
/// each must give.
const CHECKS: [(&[&str], i32); 5] = [
    (&["-h"], 0),
    (&["--help"], 0),
    (&["--bogus", "--help"], 0),
    (&["--version"], 0),
    (&[UNKNOWN_FLAG], 2),
];

/// What one invocation did.
#[derive(Debug, PartialEq, Eq)]
enum Observed {
    Exit(i32),
    /// Exited, but its output was still held open.
    PipeHeld(ExitStatus),
    TimedOut,
    /// Killed by a signal, so there is no exit code.
    Abnormal(String),
}

/// Runs the checks and returns how many failed.
pub(crate) fn run(args: &[String]) -> Result<usize, Failure> {
    let Some(program) = args.first() else {
        return run_declared();
    };
    if program.starts_with('-') {
        return Err(Failure::Usage(format!(
            "`{program}` is a flag, not a program"
        )));
    }
    let leading: Vec<&str> = args[1..].iter().map(String::as_str).collect();
    probe(program, &leading, Path::new("."))
}

/// A program declared in `greenspotter.toml`.
#[derive(Debug, PartialEq, Eq)]
struct Declared {
    name: String,
    build: Vec<String>,
    run: Vec<String>,
    build_limit: Duration,
}

/// Builds and probes every program `greenspotter.toml` declares.
fn run_declared() -> Result<usize, Failure> {
    let root = repository_root();
    let config = config::load(&root).map_err(|cause| Failure::CouldNotRun(cause.to_string()))?;
    let programs = parse_declared(config.text(), config.file())?;
    if programs.is_empty() {
        eprintln!("cli-probe: no [cli] programs declared");
        return Ok(0);
    }
    let mut failed = 0;
    for (index, declared) in programs.iter().enumerate() {
        build(declared, index + 1, config.file(), &root)?;
        let program = resolve_program(&declared.run[0], &root);
        let program = program.as_str();
        let leading: Vec<&str> = declared.run[1..].iter().map(String::as_str).collect();
        process::run_status(
            program,
            &leading_with(&leading, "--version"),
            &root,
            WARM_UP_DEADLINE,
        )
        .ok(); // warm-up only: the probe that follows is what is judged
        failed += probe(program, &leading, &root)?;
    }
    Ok(failed)
}

/// A program path with a separator is relative to the repository root, not
/// to whatever the platform resolves a relative path against after `chdir`.
fn resolve_program(program: &str, root: &Path) -> String {
    if program.contains('/') && Path::new(program).is_relative() {
        root.join(program).to_string_lossy().into_owned()
    } else {
        program.to_string()
    }
}

fn leading_with<'a>(leading: &[&'a str], flag: &'a str) -> Vec<&'a str> {
    leading.iter().copied().chain([flag]).collect()
}

/// The git top level, else the current directory.
pub(crate) fn repository_root() -> PathBuf {
    process::run(
        "git",
        &["rev-parse", "--show-toplevel"],
        Path::new("."),
        process::DEADLINE,
    )
    .ok()
    .map(|printed| PathBuf::from(printed.trim()))
    .filter(|root| !root.as_os_str().is_empty())
    .unwrap_or_else(|| PathBuf::from("."))
}

/// Builds `declared`, the `entry`th program (from 1) of `file`.
fn build(declared: &Declared, entry: usize, file: &str, root: &Path) -> Result<(), Failure> {
    let arguments: Vec<&str> = declared.build[1..].iter().map(String::as_str).collect();
    let limit = declared.build_limit;
    eprintln!(
        "cli-probe: building `{}` (limit {} s)",
        declared.name,
        limit.as_secs()
    );
    match process::run_status_with_stderr(&declared.build[0], &arguments, root, limit) {
        Ok(process::EndedWithStderr::Exited { status, .. }) if status.success() => Ok(()),
        Ok(process::EndedWithStderr::Exited {
            status,
            stderr,
            dropped,
        }) => Err(Failure::CouldNotRun(format!(
            "the build of `{}` failed ({status}){}",
            declared.name,
            stderr_tail(&stderr, dropped)
        ))),
        Ok(process::EndedWithStderr::PipeHeld {
            status,
            stderr,
            dropped,
        }) => Err(Failure::CouldNotRun(format!(
            "{}{}",
            held_build_message(&declared.name, status, limit, entry, file),
            stderr_tail(&stderr, dropped)
        ))),
        Ok(process::EndedWithStderr::TimedOut { stderr, dropped }) => {
            Err(Failure::CouldNotRun(format!(
                "{}{}",
                timeout_message(&declared.name, limit, entry, file),
                stderr_tail(&stderr, dropped)
            )))
        }
        Err(failure) => Err(Failure::CouldNotRun(format!(
            "the build of `{}` could not start: {}",
            declared.name,
            failure.into_message()
        ))),
    }
}

/// What a build that passed its limit reports, and what to do about it.
fn timeout_message(name: &str, limit: Duration, entry: usize, file: &str) -> String {
    let seconds = limit.as_secs();
    let advice = if seconds < MAX_BUILD_SECONDS {
        format!(
            "to allow longer, set `{BUILD_TIMEOUT_KEY}` on cli.programs entry {entry} in {file}"
        )
    } else {
        format!(
            "cli.programs entry {entry} in {file} already uses the maximum \
             `{BUILD_TIMEOUT_KEY}` of {MAX_BUILD_SECONDS}"
        )
    };
    format!("the build of `{name}` did not finish within {seconds} s; {advice}")
}

/// What a build that exited while its output was still held open reports.
fn held_build_message(
    name: &str,
    status: ExitStatus,
    limit: Duration,
    entry: usize,
    file: &str,
) -> String {
    let ended = if status.success() {
        format!("exited ({status}), but")
    } else {
        format!("failed ({status}), and")
    };
    format!(
        "the build of `{name}` {ended} a process it left running still held its output open \
         at the {} s limit; redirect that process's output and stop the one still running \
         (cli.programs entry {entry} in {file})",
        limit.as_secs()
    )
}

/// What a check that exited while its output was still held open reports.
fn held_check_message(shown: &str, status: ExitStatus) -> String {
    format!(
        "{} after {} s; redirect that process's output and stop the one still running",
        process::pipe_held(shown, status),
        DEADLINE.as_secs()
    )
}

/// The limit a configured key sets; `Err` is the rejected value as the message
/// shows it.
fn build_limit(configured: &toml::Value) -> Result<Duration, String> {
    match configured {
        toml::Value::Integer(seconds) => u64::try_from(*seconds)
            .ok()
            .filter(|seconds| (1..=MAX_BUILD_SECONDS).contains(seconds))
            .map(Duration::from_secs)
            .ok_or_else(|| seconds.to_string()),
        toml::Value::String(text) => Err(format!("{text:?}")),
        other => Err(other.type_str().to_string()),
    }
}

/// The last lines of a build's standard error, ready to append to a message;
/// empty when the build printed nothing there. `dropped` bytes came before
/// `stderr`; a marker says so when its oldest line is among those shown.
fn stderr_tail(stderr: &str, dropped: u64) -> String {
    let mut lines: Vec<&str> = stderr.lines().rev().take(BUILD_STDERR_TAIL_LINES).collect();
    lines.reverse();
    let tail = lines.join("\n");
    if tail.is_empty() {
        String::new()
    } else if dropped > 0 && stderr.lines().nth(BUILD_STDERR_TAIL_LINES).is_none() {
        format!(":\n[{dropped} earlier bytes of stderr dropped]\n{tail}")
    } else {
        format!(":\n{tail}")
    }
}

fn parse_declared(text: &str, file: &str) -> Result<Vec<Declared>, Failure> {
    let bad = |cause: String| Failure::CouldNotRun(format!("{file}: {cause}"));
    let table: toml::Table = text.parse().map_err(|cause| bad(format!("{cause}")))?;
    let Some(cli) = table.get("cli") else {
        return Ok(Vec::new());
    };
    let Some(entries) = cli.get("programs") else {
        return Ok(Vec::new());
    };
    let entries = entries
        .as_array()
        .ok_or_else(|| bad("`cli.programs` must be an array of tables".to_string()))?;
    let mut programs = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let argv = |key: &str| -> Result<Vec<String>, Failure> {
            let strings: Option<Vec<String>> = entry
                .get(key)
                .and_then(toml::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|item| item.as_str().map(str::to_string))
                        .collect::<Option<Vec<String>>>()
                })
                .unwrap_or(None);
            strings.filter(|argv| !argv.is_empty()).ok_or_else(|| {
                bad(format!(
                    "cli.programs entry {} needs `{key}` as a non-empty array of strings",
                    index + 1
                ))
            })
        };
        let run = argv("run")?;
        let name = entry
            .get("name")
            .and_then(toml::Value::as_str)
            .map_or_else(|| run[0].clone(), str::to_string);
        let build_limit = entry
            .get(BUILD_TIMEOUT_KEY)
            .map_or(Ok(DEFAULT_BUILD_DEADLINE), build_limit)
            .map_err(|got| {
                bad(format!(
                    "cli.programs entry {}: `{BUILD_TIMEOUT_KEY}` must be an integer \
                     from 1 to {MAX_BUILD_SECONDS}, got {got}",
                    index + 1
                ))
            })?;
        programs.push(Declared {
            name,
            build: argv("build")?,
            run,
            build_limit,
        });
    }
    Ok(programs)
}

/// Runs the five checks on `program` and returns how many failed.
fn probe(program: &str, leading: &[&str], dir: &Path) -> Result<usize, Failure> {
    let mut failed = 0;
    for (flags, expected) in CHECKS {
        let invocation: Vec<&str> = leading.iter().chain(flags.iter()).copied().collect();
        let shown = format!("{program} {}", invocation.join(" "));
        match observe(program, &invocation, dir) {
            Err(cause) => return Err(Failure::CouldNotRun(cause)),
            Ok(Observed::TimedOut) => {
                return Err(Failure::CouldNotRun(format!(
                    "`{shown}` did not exit within {} s",
                    DEADLINE.as_secs()
                )))
            }
            Ok(Observed::PipeHeld(status)) => {
                return Err(Failure::CouldNotRun(held_check_message(&shown, status)))
            }
            Ok(Observed::Exit(code)) if code == expected => {
                println!("PASS {shown} (exit {code})");
            }
            Ok(Observed::Exit(code)) => {
                println!("FAIL {shown} (exit {code}, expected {expected})");
                failed += 1;
            }
            Ok(Observed::Abnormal(how)) => {
                println!("FAIL {shown} ({how}, expected exit {expected})");
                failed += 1;
            }
        }
    }
    Ok(failed)
}

/// Runs one invocation; `Err` means the program could not be started.
fn observe(program: &str, invocation: &[&str], dir: &Path) -> Result<Observed, String> {
    match process::run_status(program, invocation, dir, DEADLINE) {
        Ok(process::Ended::TimedOut) => Ok(Observed::TimedOut),
        Ok(process::Ended::PipeHeld(status)) => Ok(Observed::PipeHeld(status)),
        Ok(process::Ended::Exited(status)) => Ok(match status.code() {
            Some(code) => Observed::Exit(code),
            None => Observed::Abnormal(status.to_string()),
        }),
        Err(failure) => Err(failure.into_message()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit_of(key_line: &str) -> Duration {
        let text = format!("[[cli.programs]]\nbuild = [\"b\"]\nrun = [\"r\"]\n{key_line}\n");
        let Ok(programs) = parse_declared(&text, "greenspotter.toml") else {
            panic!("{text} must parse");
        };
        programs[0].build_limit
    }

    #[test]
    fn an_entry_without_the_key_has_a_600_s_build_limit() {
        assert_eq!(limit_of(""), Duration::from_secs(600));
    }

    #[test]
    fn an_entry_with_the_key_has_that_build_limit() {
        for seconds in [1, 900, 86_400] {
            assert_eq!(
                limit_of(&format!("build_timeout_seconds = {seconds}")),
                Duration::from_secs(seconds)
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_check_with_its_output_held_says_to_redirect_it() {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(
            held_check_message("demo --help", ExitStatus::from_raw(0)),
            "`demo --help` exited (exit status: 0), but a process it started still held its \
             output open after 10 s; redirect that process's output and stop the one still running"
        );
    }

    fn numbered(lines: usize) -> String {
        (1..=lines).map(|line| format!("line {line}\n")).collect()
    }

    #[test]
    fn a_cut_stderr_shown_from_its_oldest_kept_line_is_marked() {
        let shown = stderr_tail(&numbered(20), 7);
        assert_eq!(
            shown,
            format!(
                ":\n[7 earlier bytes of stderr dropped]\n{}",
                numbered(20).trim_end()
            )
        );
    }

    #[test]
    fn a_stderr_with_kept_lines_left_out_is_not_marked() {
        let shown = stderr_tail(&numbered(21), 7);
        assert!(shown.starts_with(":\nline 2\n"), "{shown}");
        assert!(!shown.contains("dropped"), "{shown}");
    }

    #[test]
    fn a_whole_stderr_is_not_marked() {
        assert_eq!(stderr_tail("boom\n", 0), ":\nboom");
    }

    #[test]
    fn a_timeout_below_the_maximum_advises_the_key() {
        assert_eq!(
            timeout_message("demo", Duration::from_secs(900), 2, "greenspotter.toml"),
            "the build of `demo` did not finish within 900 s; to allow longer, set \
             `build_timeout_seconds` on cli.programs entry 2 in greenspotter.toml"
        );
    }

    #[test]
    fn a_timeout_at_the_maximum_does_not_advise_raising_the_key() {
        assert_eq!(
            timeout_message("demo", Duration::from_secs(86_400), 2, "greenspotter.toml"),
            "the build of `demo` did not finish within 86400 s; cli.programs entry 2 \
             in greenspotter.toml already uses the maximum `build_timeout_seconds` of 86400"
        );
    }
}
