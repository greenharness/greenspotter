//! `greenspotter cli-probe` through the real binary, against small shell scripts
//! written to a temp dir and probed as `/bin/sh <script>`. The script is read
//! by `sh`, never executed itself: macOS scans a fresh executable on its first
//! exec, one at a time, which took 18–52 s for 24 scripts started together
//! and timed the probe out.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const SHELL: &str = "/bin/sh";

fn greenspotter(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_greenspotter"))
        .args(args)
        .output()
        .expect("greenspotter runs")
}

/// A script that removes its temp dir when dropped.
struct Fixture {
    path: PathBuf,
}

impl std::ops::Deref for Fixture {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(dir) = self.path.parent() {
            std::fs::remove_dir_all(dir).ok(); // best-effort cleanup; a leftover temp dir is harmless
        }
    }
}

/// Writes a shell script into a fresh temp dir and returns its path.
fn fixture(name: &str, body: &str) -> Fixture {
    let dir =
        std::env::temp_dir().join(format!("greenspotter-probe-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("prog");
    std::fs::write(&path, format!("{body}\n")).expect("script");
    Fixture { path }
}

/// Probes `/bin/sh <script>`; the script is the leading argument.
fn probe(script: &Path) -> (Option<i32>, String, String) {
    let out = greenspotter(&["cli-probe", SHELL, script.to_str().expect("utf-8 path")]);
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// How the probe shows an invocation of the script.
fn shown(script: &Path) -> String {
    format!("{SHELL} {}", script.display())
}

#[test]
fn a_conforming_program_passes_every_check() {
    let path = fixture(
        "ok",
        r#"for arg; do case "$arg" in -h|--help|--version) exit 0;; esac; done; exit 2"#,
    );
    let program = shown(&path);
    let (code, out, err) = probe(&path);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        out,
        format!(
            "PASS {program} -h (exit 0)\n\
             PASS {program} --help (exit 0)\n\
             PASS {program} --bogus --help (exit 0)\n\
             PASS {program} --version (exit 0)\n\
             PASS {program} --bogus-flag-for-probe (exit 2)\n"
        )
    );
}

#[test]
fn a_program_that_fails_on_bogus_with_help_fails_that_line_and_the_run() {
    let path = fixture(
        "bogus-help",
        r#"[ "$*" = "--bogus --help" ] && exit 2
for arg; do case "$arg" in -h|--help|--version) exit 0;; esac; done; exit 2"#,
    );
    let program = shown(&path);
    let (code, out, err) = probe(&path);
    assert_eq!(code, Some(1), "{err}");
    assert!(out.contains(&format!(
        "FAIL {program} --bogus --help (exit 2, expected 0)\n"
    )));
    assert!(out.contains(&format!("PASS {program} -h (exit 0)\n")));
    assert!(out.contains(&format!("PASS {program} --bogus-flag-for-probe (exit 2)\n")));
}

#[test]
fn an_unknown_flag_that_exits_0_fails() {
    let path = fixture("lenient", "exit 0");
    let program = shown(&path);
    let (code, out, err) = probe(&path);
    assert_eq!(code, Some(1), "{err}");
    assert!(out.contains(&format!(
        "FAIL {program} --bogus-flag-for-probe (exit 0, expected 2)\n"
    )));
}

#[test]
fn a_program_that_never_returns_exits_3_naming_the_invocation() {
    let path = fixture("hang", "exec sleep 60");
    let program = shown(&path);
    let started = Instant::now();
    let (code, _, err) = probe(&path);
    assert_eq!(code, Some(3));
    assert!(
        err.contains(&format!("`{program} -h` did not exit within 10 s")),
        "{err}"
    );
    assert!(started.elapsed().as_secs() < 20);
}

#[test]
fn a_missing_program_exits_3() {
    let out = greenspotter(&["cli-probe", "/nonexistent/greenspotter-probe-prog"]);
    assert_eq!(out.status.code(), Some(3));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("cannot run"), "{err}");
}

/// A scratch directory (not a git repository) holding an `greenspotter.toml`.
fn scratch(name: &str, config: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "greenspotter-declared-{}-{name}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok(); // a leftover from an earlier run may not exist
    std::fs::create_dir_all(&dir).expect("scratch dir");
    if let Some(config) = config {
        std::fs::write(dir.join("greenspotter.toml"), config).expect("config");
    }
    dir
}

fn declared(dir: &Path) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_greenspotter"))
        .arg("cli-probe")
        .current_dir(dir)
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap_or(dir))
        .output()
        .expect("greenspotter runs");
    std::fs::remove_dir_all(dir).ok(); // a leftover temp dir is harmless
    out
}

#[test]
fn a_declared_program_is_built_and_probed() {
    let dir = scratch("ok", None);
    let script = dir.join("prog.sh");
    let config = format!(
        r#"[[cli.programs]]
name = "demo"
build = ["/bin/sh", "-c", "printf '%s\\n' 'for arg; do case $arg in -h|--help|--version) exit 0;; esac; done; exit 2' > '{0}'"]
run = ["/bin/sh", "{0}"]
"#,
        script.display()
    );
    std::fs::write(dir.join("greenspotter.toml"), config).expect("config");
    let out = declared(&dir);
    let printed = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{printed}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(printed.matches("PASS ").count(), 5, "{printed}");
}

#[test]
fn a_relative_run_path_is_taken_from_the_repository_root() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("relative", None);
    std::fs::create_dir_all(dir.join("bin")).expect("bin dir");
    let script = dir.join("bin/prog");
    std::fs::write(
        &script,
        "#!/bin/sh\nfor arg; do case $arg in -h|--help|--version) exit 0;; esac; done; exit 2\n",
    )
    .expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("mode");
    std::fs::write(
        dir.join("greenspotter.toml"),
        "[[cli.programs]]\nbuild = [\"/bin/sh\", \"-c\", \"exit 0\"]\nrun = [\"bin/prog\"]\n",
    )
    .expect("config");
    let out = declared(&dir);
    let printed = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{printed}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(printed.matches("PASS ").count(), 5, "{printed}");
}

#[test]
fn nothing_declared_exits_0_and_says_so_on_stderr() {
    for (name, config) in [("none", None), ("no-cli", Some("[other]\nkey = 1\n"))] {
        let out = declared(&scratch(name, config));
        assert_eq!(out.status.code(), Some(0), "{name}");
        assert!(out.stdout.is_empty(), "{name}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains("cli-probe: no [cli] programs declared"),
            "{err}"
        );
    }
}

#[test]
fn a_failing_build_exits_3_naming_the_program() {
    let dir = scratch(
        "build",
        Some("[[cli.programs]]\nname = \"broken-tool\"\nbuild = [\"/bin/sh\", \"-c\", \"exit 7\"]\nrun = [\"/bin/sh\", \"-c\", \"exit 0\"]\n"),
    );
    let out = declared(&dir);
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("broken-tool"), "{err}");
}

#[test]
fn a_failing_build_reports_its_stderr_tail() {
    let dir = scratch(
        "build-stderr",
        Some("[[cli.programs]]\nname = \"noisy-tool\"\nbuild = [\"/bin/sh\", \"-c\", \"echo boom >&2; exit 1\"]\nrun = [\"/bin/sh\", \"-c\", \"exit 0\"]\n"),
    );
    let out = declared(&dir);
    assert_eq!(out.status.code(), Some(3));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("boom"), "{err}");
}

#[test]
fn a_build_printing_one_huge_line_reports_a_marked_tail_of_it() {
    let out = declared(&scratch(
        "build-huge-line",
        Some("[[cli.programs]]\nname = \"loud-tool\"\nbuild = [\"/bin/sh\", \"-c\", \"head -c 2097152 /dev/zero >&2; exit 1\"]\nrun = [\"/bin/sh\", \"-c\", \"exit 0\"]\n"),
    ));
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stderr.len() < 20 * 1024, "{}", out.stderr.len());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("):\n[2080768 earlier bytes of stderr dropped]\n"),
        "{}",
        err.replace('\0', "")
    );
}

#[test]
fn a_program_that_reads_stdin_to_the_end_sees_dev_null_and_answers() {
    let path = fixture(
        "stdin",
        r#"cat >/dev/null
for arg; do case "$arg" in -h|--help|--version) exit 0;; esac; done; exit 2"#,
    );
    // Had stdin not been /dev/null, `cat` would block until the 10 s deadline
    // and the probe would exit 3, so the exit status is the whole check.
    let (code, _, err) = probe(&path);
    assert_eq!(code, Some(0), "{err}");
}

#[test]
fn an_error_line_that_looks_like_a_timeout_is_still_an_exit_code() {
    let path = fixture(
        "lookalike",
        r#"echo "did not answer within 10 s" >&2
for arg; do case "$arg" in -h|--help|--version) exit 0;; esac; done; exit 2"#,
    );
    let (code, _, err) = probe(&path);
    assert_eq!(code, Some(0), "{err}");
}

#[test]
fn a_build_past_its_limit_is_killed_and_names_the_key_to_set() {
    let dir = scratch(
        "limit",
        Some("[[cli.programs]]\nname = \"slow-tool\"\nbuild = [\"/bin/sleep\", \"30\"]\nrun = [\"/bin/sh\", \"-c\", \"exit 0\"]\nbuild_timeout_seconds = 1\n"),
    );
    let started = Instant::now();
    let out = declared(&dir);
    assert!(started.elapsed().as_secs() < 20);
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
    let err = String::from_utf8_lossy(&out.stderr);
    let building = err
        .find("cli-probe: building `slow-tool` (limit 1 s)\n")
        .unwrap_or_else(|| panic!("{err}"));
    let timed_out = err
        .find(
            "the build of `slow-tool` did not finish within 1 s; to allow longer, \
             set `build_timeout_seconds` on cli.programs entry 1 in ",
        )
        .unwrap_or_else(|| panic!("{err}"));
    assert!(building < timed_out, "{err}");
    assert!(err.contains("greenspotter.toml"), "{err}");
}

/// Runs `cli-probe` on a declared build that runs `script` with a 5 s limit,
/// and returns the exit code and stderr. The limit leaves a loaded host time to
/// start the shell. The wait is bounded here, below the 60 s a holder sleeps, so
/// a probe that waits for the holder fails the test.
fn probe_build(name: &str, script: &str) -> (Option<i32>, String) {
    let config = format!(
        "[[cli.programs]]\nname = \"held-tool\"\nbuild = [\"/bin/sh\", \"-c\", \"{script}\"]\n\
         run = [\"/bin/sh\", \"-c\", \"exit 0\"]\nbuild_timeout_seconds = 5\n"
    );
    let dir = scratch(name, Some(&config));
    let stderr = std::fs::File::create(dir.join("stderr")).expect("stderr file");
    let mut child = Command::new(env!("CARGO_BIN_EXE_greenspotter"))
        .arg("cli-probe")
        .current_dir(&dir)
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap_or(&dir))
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
        .expect("greenspotter runs");
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait") {
            break status;
        }
        if started.elapsed() >= Duration::from_secs(30) {
            child.kill().ok(); // the panic below reports the failure
            child.wait().ok(); // only reaps the killed probe
            panic!("cli-probe did not return within 30 s");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let err = std::fs::read(dir.join("stderr")).expect("stderr");
    std::fs::remove_dir_all(&dir).ok(); // a leftover temp dir is harmless
    (status.code(), String::from_utf8_lossy(&err).into_owned())
}

fn assert_held(name: &str, script: &str, ended: &str) {
    let (code, err) = probe_build(name, script);
    assert_eq!(code, Some(3), "{err}");
    assert!(
        err.contains(&format!(
            "the build of `held-tool` {ended} a process it left running still held its \
             output open at the 5 s limit; redirect that process's output and stop the one \
             still running (cli.programs entry 1 in "
        )),
        "{err}"
    );
    assert!(err.contains("):\nboom"), "{err}");
    assert!(!err.contains("build_timeout_seconds"), "{err}");
    assert!(!err.contains("did not finish"), "{err}");
}

#[test]
fn a_build_that_succeeds_with_its_output_held_is_not_reported_as_unfinished() {
    assert_held(
        "held-ok",
        "echo boom >&2; sleep 60 & exit 0",
        "exited (exit status: 0), but",
    );
}

#[test]
fn a_build_that_fails_with_its_output_held_is_not_reported_as_unfinished() {
    assert_held(
        "held-failed",
        "echo boom >&2; sleep 60 & exit 7",
        "failed (exit status: 7), and",
    );
}

#[test]
fn a_holder_that_keeps_writing_does_not_extend_the_wait() {
    let (code, err) = probe_build(
        "held-writing",
        "while :; do echo x >&2; sleep 0.1; done & exit 0",
    );
    assert_eq!(code, Some(3), "{err}");
    assert!(
        err.contains("still held its output open at the 5 s limit"),
        "{err}"
    );
}

#[test]
fn a_rejected_build_limit_exits_3_before_any_build() {
    for (name, toml_literal, got) in [
        ("zero", "0", "0"),
        ("negative", "-1", "-1"),
        ("too-large", "86401", "86401"),
        ("float", "1.5", "float"),
        ("string", "\"900\"", "\"900\""),
    ] {
        let config = format!(
            "[[cli.programs]]\nbuild = [\"/bin/sh\", \"-c\", \"exit 7\"]\nrun = [\"a\"]\n\
             [[cli.programs]]\nbuild = [\"/bin/sh\", \"-c\", \"exit 0\"]\nrun = [\"b\"]\n\
             build_timeout_seconds = {toml_literal}\n"
        );
        let out = declared(&scratch(&format!("rejected-{name}"), Some(&config)));
        assert_eq!(out.status.code(), Some(3), "{name}");
        assert!(out.stdout.is_empty(), "{name}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(&format!(
                "cli.programs entry 2: `build_timeout_seconds` must be an integer \
                 from 1 to 86400, got {got}\n"
            )),
            "{err}"
        );
        assert!(!err.contains("building"), "{err}");
    }
}

#[test]
fn each_entry_is_built_under_its_own_limit() {
    // Entry 3 sleeps past its own 1 s, after two entries with longer limits.
    let passing = "build = [\"/bin/sh\", \"-c\", \"exit 0\"]\n\
                   run = [\"/bin/sh\", \"-c\", \"for arg; do case $arg in -h|--help|--version) exit 0;; esac; done; exit 2\", \"prog\"]\n";
    let config = format!(
        "[[cli.programs]]\nname = \"long\"\n{passing}build_timeout_seconds = 900\n\
         [[cli.programs]]\nname = \"default\"\n{passing}\
         [[cli.programs]]\nname = \"short\"\nbuild = [\"/bin/sleep\", \"30\"]\n\
         run = [\"a\"]\nbuild_timeout_seconds = 1\n"
    );
    let out = declared(&scratch("independent", Some(&config)));
    let printed = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(3), "{printed}{err}");
    assert_eq!(printed.matches("PASS ").count(), 10, "{printed}{err}");
    for line in [
        "cli-probe: building `long` (limit 900 s)\n",
        "cli-probe: building `default` (limit 600 s)\n",
        "cli-probe: building `short` (limit 1 s)\n",
    ] {
        assert!(err.contains(line), "{err}");
    }
    assert!(err.contains("on cli.programs entry 3 in "), "{err}");
}

#[test]
fn help_describes_the_build_limit_key_within_80_columns() {
    let out = greenspotter(&["cli-probe", "--help"]);
    assert_eq!(out.status.code(), Some(0));
    let help = String::from_utf8_lossy(&out.stdout);
    for part in [
        "`build_timeout_seconds`",
        "default 600 s",
        "range 1 to 86400",
    ] {
        assert!(help.contains(part), "{help}");
    }
    assert!(!help.contains("10 minute"), "{help}");
    for line in help.lines() {
        assert!(line.chars().count() <= 80, "{line}");
    }
}
