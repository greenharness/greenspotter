//! `greenspotter size`: the code-size signals of ADR-0089, read from the
//! `[size]` section of `greenspotter.toml`. A repository without the section
//! gets no output and exit 0. The signals are the file-over-ceiling ratchet
//! (by path), growth, function length, package groups and the shell-directory
//! ratchet (ADR-0109), with `count` and
//! `summary` reporting them; this module parses the command line, shares the
//! history probes and routes to the signals.

mod classify;
mod functions;
mod groups;
mod growth;
mod summary;
mod tree;

use std::io::{ErrorKind, Write};
use std::path::Path;

use greenspotter::config::{self, SizeConfig};

use crate::candidates::DEFAULT_BASE_REFS;
use crate::cli_probe::repository_root;
use crate::coverage::Failure;
use crate::process::{self, Ended};

pub(crate) const USAGE: &str = "\
usage: greenspotter size [--staged|--tree] [-C <dir>] [--no-color]
       greenspotter size count [--tree] [-C <dir>] [--no-color]
       greenspotter size summary [-C <dir>] [--no-color]

Checks the size signals of the `[size]` section of greenspotter.toml
(ADR-0089, ADR-0109). Warn-only: a repository without the section prints
nothing.

  (none)  the ratchet: a production file over the ceiling that was not over
          it at the merge-base fails, by path; `--tree` is the default
  --staged  growth: a staged production file over the ceiling that grew by
          `growth_lines` or more since the last commit `growth_days` ago
          (index content, not the working tree). A path absent then counts
          as 0. A `holds-until: YYYY-MM-DD — <reason>` comment in the file's
          leading comment lines waives it until that date. It also finds
          each staged function longer than `function_lines` non-blank lines
          (ast-grep); a `holds-until:` comment on the first line above it
          that is not an attribute, decorator or doc comment waives it
  count   prints the production files and the files over the ceiling at HEAD
          and, when there is a merge-base, there, then the shell directories
          at or over `shell_dir_lines`, then the functions over
          `function_lines` at HEAD (omitted, with one line on stderr, when
          ast-grep is not installed)
  summary at most five lines of at most 80 columns on the committed tree
          (`greenspotter.size-summary/1`, docs/formats.md): the files over
          the ceiling, the growing ones, the package groups, the shell
          directories; a part that cannot be read or is empty is left out;
          nothing without `[size]`

Shell (ADR-0109): production `*.sh` and `*.bash` non-blank lines are counted
per directory, apart from the language signals. On the committed tree a
directory at or over `shell_dir_lines` (default 800) is a `warn:` line, and a
directory at or over it that was not at the merge-base fails by path (exit 1).
The signal is tree-only: `--staged` prints nothing for shell.

flags:
  --staged      the staged signals
  --tree        the committed tree (the default)
  -C <dir>      work in the repository containing <dir> (default .)
  --no-color    no colour (nothing here is coloured yet)
  -h, --help    this text

exit status:
  0  no findings, or no `[size]` section
  1  a size signal found something (ratchet, shell-directory ratchet, growth,
     function length, package group, or a waiver that has expired or has no
     reason)
  2  usage error
  3  could not run (greenspotter.toml unreadable or its `[size]` invalid,
     git failing, the -C directory cannot be entered, an unmerged staged
     file, ast-grep of the wrong version or timing out)

A shallow clone, or a repository with no merge-base, no base ref or no commit
old enough, skips the ratchet or growth with one line on stderr naming the
cause and the fix; it is not an error.
";

/// What `size` checks without a subcommand: the committed tree or the index.
#[derive(Debug, PartialEq, Eq)]
enum Scope {
    Tree,
    Staged,
}

#[derive(Debug, PartialEq, Eq)]
enum Subcommand {
    Check(Scope),
    Count,
    Summary,
}

#[derive(Debug, PartialEq, Eq)]
struct Options {
    subcommand: Subcommand,
    directory: Option<String>,
}

fn unknown_operand(arg: &str) -> Failure {
    Failure::Usage(format!(
        "unknown subcommand or operand `{arg}` (count, summary)"
    ))
}

fn parse_options(args: &[String]) -> Result<Options, Failure> {
    let (named, flags) = match args.first().map(String::as_str) {
        Some("count") => (Some(Subcommand::Count), &args[1..]),
        Some("summary") => (Some(Subcommand::Summary), &args[1..]),
        _ => (None, args),
    };
    let (mut staged, mut tree, mut directory) = (false, false, None);
    let mut remaining = flags.iter();
    while let Some(arg) = remaining.next() {
        if arg == "--" {
            return match remaining.next() {
                Some(operand) => Err(unknown_operand(operand)),
                None => break,
            };
        } else if arg == "--staged" {
            staged = true;
        } else if arg == "--tree" {
            tree = true;
        } else if arg == "--no-color" {
            // Nothing is coloured yet; the flag is part of the grammar.
        } else if arg == "-C" {
            let given = remaining
                .next()
                .ok_or_else(|| Failure::Usage("`-C` needs a directory".to_string()))?;
            directory = Some(given.clone());
        } else if let Some(attached) = arg.strip_prefix("-C") {
            directory = Some(attached.to_string());
        } else if arg.starts_with('-') {
            return Err(Failure::Usage(format!("unknown flag `{arg}`")));
        } else {
            return Err(unknown_operand(arg));
        }
    }
    let subcommand = match (named, staged, tree) {
        (None, true, true) => {
            return Err(Failure::Usage(
                "`--staged` and `--tree` exclude each other".to_string(),
            ))
        }
        (None, true, false) => Subcommand::Check(Scope::Staged),
        (None, false, _) => Subcommand::Check(Scope::Tree),
        (Some(Subcommand::Count), true, _) => {
            return Err(Failure::Usage("`count` takes no `--staged`".to_string()))
        }
        (Some(Subcommand::Summary), true, _) | (Some(Subcommand::Summary), _, true) => {
            return Err(Failure::Usage(
                "`summary` always reads the committed tree and takes no `--staged` or `--tree`"
                    .to_string(),
            ))
        }
        (Some(named), _, _) => named,
    };
    Ok(Options {
        subcommand,
        directory,
    })
}

/// Runs the command; the number is how many findings it printed.
pub(crate) fn run(args: &[String]) -> Result<usize, Failure> {
    let options = parse_options(args)?;
    if let Some(directory) = &options.directory {
        std::env::set_current_dir(directory)
            .map_err(|cause| Failure::CouldNotRun(format!("cannot enter {directory}: {cause}")))?;
    }
    let root = repository_root();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    execute(&options, &root, now_unix, &mut stdout, &mut stderr)
}

/// Writes `text` to standard output; a reader that closed the pipe early is
/// not a failure, the exit status stays what the findings made it.
pub(super) fn write_all(out: &mut impl Write, text: &str) -> Result<(), Failure> {
    match out.write_all(text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(cause) if cause.kind() == ErrorKind::BrokenPipe => Ok(()),
        Err(cause) => Err(Failure::CouldNotRun(format!(
            "cannot write to stdout: {cause}"
        ))),
    }
}

/// Writes one line to standard error.
pub(super) fn write_line(err: &mut impl Write, line: &str) -> Result<(), Failure> {
    writeln!(err, "{line}")
        .map_err(|cause| Failure::CouldNotRun(format!("cannot write to stderr: {cause}")))
}

fn execute(
    options: &Options,
    root: &Path,
    now_unix: u64,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<usize, Failure> {
    execute_with(
        options,
        root,
        &crate::check::ast_grep_program(),
        now_unix,
        out,
        err,
    )
}

fn execute_with(
    options: &Options,
    root: &Path,
    ast_grep: &str,
    now_unix: u64,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<usize, Failure> {
    let size = config::load(root)
        .and_then(|loaded| loaded.size())
        .map_err(|cause| Failure::CouldNotRun(cause.to_string()))?;
    let Some(size) = size else {
        return Ok(0);
    };
    match options.subcommand {
        Subcommand::Check(Scope::Staged) => {
            let growing = growth::check(&size, root, now_unix, out, err)?;
            let long = functions::check_staged(&size, root, ast_grep, now_unix, out, err)?;
            Ok(growing + long)
        }
        Subcommand::Check(Scope::Tree) => {
            let ratcheted = ratchet(&size, root, out, err)?;
            let grouped = if has_head_commit(root)? {
                groups::check(&size, root, now_unix, out)?
            } else {
                0
            };
            Ok(ratcheted + grouped)
        }
        Subcommand::Count => count(&size, root, ast_grep, out, err),
        Subcommand::Summary => summary::run(&size, root, now_unix, out, err),
    }
}

/// What the ratchet's skip diagnostic calls the signal.
pub(super) const RATCHET: &str = "the size ratchets (files over the ceiling, shell directories)";
/// What growth's skip diagnostic calls the signal.
pub(super) const GROWTH: &str = "growth";

/// Why the history-based signals cannot be read, with the fix.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Skip {
    NoCommit,
    Shallow,
    NoMergeBase,
    /// No commit at or before this many days ago.
    NoOldCommit(usize),
}

impl Skip {
    pub(super) fn diagnostic(&self, signal: &str) -> String {
        let (cause, fix) = match self {
            Skip::NoCommit => ("HEAD names no commit".to_string(), "make a first commit"),
            Skip::Shallow => (
                "this is a shallow clone, so history is incomplete".to_string(),
                "git fetch --unshallow",
            ),
            Skip::NoMergeBase => (
                "no merge-base with origin/HEAD, origin/main or main".to_string(),
                "git remote set-head origin -a, or fetch the base branch",
            ),
            Skip::NoOldCommit(days) => (
                format!("no commit at or before {days} days ago"),
                "wait until the history is that old, or git fetch --unshallow",
            ),
        };
        format!("greenspotter size: skipped {signal}: {cause}; fix: {fix}")
    }
}

fn git_output(root: &Path, args: &[&str]) -> Result<String, process::Failure> {
    process::run("git", args, root, process::DEADLINE)
}

/// Whether a git query that answers by exit status says yes: exit status 0
/// is yes and exit status 1 is no (`rev-parse --verify --quiet` with no such
/// ref, `merge-base` with no common ancestor); any other ending is a
/// failure to find out.
fn exit_one_means_no(
    ended: Result<Ended, process::Failure>,
    command: &str,
) -> Result<bool, Failure> {
    match ended {
        Ok(Ended::Exited(status)) if status.success() => Ok(true),
        Ok(Ended::Exited(status)) if status.code() == Some(1) => Ok(false),
        Ok(Ended::Exited(status)) => Err(Failure::CouldNotRun(format!(
            "`{command}` failed ({status})"
        ))),
        Ok(Ended::PipeHeld(status)) => {
            Err(Failure::CouldNotRun(process::pipe_held(command, status)))
        }
        Ok(Ended::TimedOut) => Err(Failure::CouldNotRun(format!(
            "`{command}` did not answer in time"
        ))),
        Err(cause) => Err(Failure::CouldNotRun(cause.into_message())),
    }
}

/// Asks git a question that it answers by exit status, and names the exact
/// command in a failure.
fn git_asks(root: &Path, args: &[&str]) -> Result<bool, Failure> {
    let command = format!("git {}", args.join(" "));
    exit_one_means_no(
        process::run_status("git", args, root, process::DEADLINE),
        &command,
    )
}

pub(super) fn has_head_commit(root: &Path) -> Result<bool, Failure> {
    git_asks(root, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])
}

/// Why history cannot be read at all: no commit yet, or a shallow clone.
pub(super) fn history_gap(root: &Path) -> Result<Option<Skip>, Failure> {
    if !has_head_commit(root)? {
        return Ok(Some(Skip::NoCommit));
    }
    let shallow = git_output(root, &["rev-parse", "--is-shallow-repository"])
        .map_err(|cause| Failure::CouldNotRun(cause.into_message()))?;
    Ok((shallow.trim() == "true").then_some(Skip::Shallow))
}

/// The merge-base of HEAD and the first base ref that exists, or why there
/// is none.
pub(super) fn merge_base(root: &Path) -> Result<Result<String, Skip>, Failure> {
    if let Some(skip) = history_gap(root)? {
        return Ok(Err(skip));
    }
    for base_ref in DEFAULT_BASE_REFS {
        let commit = format!("{base_ref}^{{commit}}");
        if !git_asks(root, &["rev-parse", "--verify", "--quiet", &commit])? {
            continue;
        }
        if !git_asks(root, &["merge-base", "HEAD", base_ref])? {
            continue;
        }
        let base = git_output(root, &["merge-base", "HEAD", base_ref])
            .map_err(|cause| Failure::CouldNotRun(cause.into_message()))?;
        let base = base.trim();
        if !base.is_empty() {
            return Ok(Ok(base.to_string()));
        }
    }
    Ok(Err(Skip::NoMergeBase))
}

fn short(commit: &str) -> &str {
    &commit[..commit.len().min(12)]
}

/// The config key the shell-directory warning names on its second line.
const SHELL_KEY: &str = "shell_dir_lines";

/// The warn lines for the shell directories at or over the mark, each a
/// stdout line and an indented second line naming the `[size]` key, under 80
/// columns.
fn shell_warnings(size: &SizeConfig, dirs: &[(String, usize)]) -> String {
    let mut text = String::new();
    for (directory, lines) in dirs {
        let tail = format!(": {lines} lines (>= {})", size.shell_dir_lines);
        let lead = "warn: shell directory ";
        let room = 79usize.saturating_sub(lead.len() + tail.len());
        text.push_str(&format!(
            "{lead}{}{tail}\n  raise {SHELL_KEY} in greenspotter.toml, or split\n",
            summary::cut_middle(directory, room)
        ));
    }
    text
}

/// The entries of `head` whose path is not in `before`: keyed by path, so a swap
/// (one drops under the mark, another crosses it) is caught, and an entry that
/// was already over may grow or shrink.
fn newly_over<'a>(
    head: &'a [(String, usize)],
    before: &[(String, usize)],
) -> Vec<&'a (String, usize)> {
    let was: std::collections::HashSet<&str> =
        before.iter().map(|(path, _)| path.as_str()).collect();
    head.iter()
        .filter(|(path, _)| !was.contains(path.as_str()))
        .collect()
}

fn newly_text(
    what: &str,
    over: &str,
    mark: usize,
    base: &str,
    newly: &[&(String, usize)],
) -> String {
    let mut text = format!(
        "{what} newly {over} {mark} lines (merge-base {}): {}\n",
        short(base),
        newly.len()
    );
    for (path, lines) in newly {
        text.push_str(&format!("  {path} {lines} lines\n"));
    }
    text
}

/// Returns how many ratchets rose: the files over the ceiling and the shell
/// directories newly at or over the mark (each keyed by path) are one finding
/// each.
fn ratchet(
    size: &SizeConfig,
    root: &Path,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<usize, Failure> {
    let base = match merge_base(root)? {
        Err(Skip::NoCommit) => return skipped(&Skip::NoCommit, err),
        other => other,
    };
    let head = tree::census(root, "HEAD", size)?;
    if let Some(line) = tree::not_utf8_note(head.not_utf8) {
        write_line(err, &line)?;
    }
    write_all(out, &shell_warnings(size, &head.shell_dirs))?;
    let base = match base {
        Ok(base) => base,
        Err(skip) => return skipped(&skip, err),
    };
    let before = tree::census(root, &base, size)?;
    let mut rose = 0;
    let files = newly_over(&head.over_ceiling, &before.over_ceiling);
    if !files.is_empty() {
        write_all(
            out,
            &newly_text("files", "over", size.ceiling, &base, &files),
        )?;
        rose += 1;
    }
    let directories = newly_over(&head.shell_dirs, &before.shell_dirs);
    if !directories.is_empty() {
        write_all(
            out,
            &newly_text(
                "shell directories",
                "at or over",
                size.shell_dir_lines,
                &base,
                &directories,
            ),
        )?;
        rose += 1;
    }
    Ok(rose)
}

fn skipped(skip: &Skip, err: &mut impl Write) -> Result<usize, Failure> {
    write_line(err, &skip.diagnostic(RATCHET))?;
    Ok(0)
}

fn count(
    size: &SizeConfig,
    root: &Path,
    ast_grep: &str,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<usize, Failure> {
    if !has_head_commit(root)? {
        return skipped(&Skip::NoCommit, err);
    }
    let head = tree::census(root, "HEAD", size)?;
    if let Some(line) = tree::not_utf8_note(head.not_utf8) {
        write_line(err, &line)?;
    }
    let mut text = format!(
        "production files: {}\nover {}: {}\n",
        head.production_files,
        size.ceiling,
        head.over_ceiling.len()
    );
    match merge_base(root)? {
        Ok(base) => {
            let before = tree::census(root, &base, size)?;
            text.push_str(&format!(
                "merge-base {} over {}: {}\n",
                short(&base),
                size.ceiling,
                before.over_ceiling.len()
            ));
        }
        Err(skip) => {
            skipped(&skip, err)?;
        }
    }
    text.push_str(&format!(
        "shell directories at or over {}: {}\n",
        size.shell_dir_lines,
        head.shell_dirs.len()
    ));
    if let Some(over) = functions::count_tree(size, root, ast_grep, "HEAD", err)? {
        text.push_str(&format!("functions over {}: {over}\n", size.function_lines));
    }
    text.push_str(&format!(
        "groups over {}: {}\n",
        size.group_lines,
        groups::count(size, root)?
    ));
    write_all(out, &text)?;
    Ok(0)
}

/// A standard output whose reader has gone away.
#[cfg(test)]
pub(super) struct ClosedPipe;

#[cfg(test)]
impl Write for ClosedPipe {
    fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
        Err(ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;
    use std::path::PathBuf;
    use std::process::Command;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir()
                .join(format!("greenspotter-size-{name}-{}", std::process::id()));
            std::fs::remove_dir_all(&dir).unwrap_or(()); // no leftover is the normal case
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap_or(()); // best-effort cleanup of a scratch directory
        }
    }

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(dir)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn write(dir: &Path, path: &str, text: &str) {
        let target = dir.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, text).unwrap();
    }

    fn lines(count: usize) -> String {
        "let x = 1;\n".repeat(count)
    }

    fn repository(dir: &Path, config: &str) {
        git(dir, &["init", "-q", "-b", "trunk"]);
        write(dir, "greenspotter.toml", config);
        write(dir, "src/small.rs", &lines(5));
        git(dir, &["add", "-A"]);
        git(dir, &["commit", "-q", "-m", "chore: first"]);
    }

    fn run_in(dir: &Path, args: &[&str]) -> (Result<usize, Failure>, String, String) {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let options = parse_options(&args).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let outcome = execute(&options, dir, 1_800_000_000, &mut out, &mut err);
        (
            outcome,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn no_size_section_is_silent_and_exit_zero_even_outside_git() {
        let scratch = Scratch::new("silent");
        write(
            &scratch.0,
            "greenspotter.toml",
            "[architecture]\ncycles = true\n",
        );
        for args in [&[][..], &["count"][..]] {
            let (outcome, out, err) = run_in(&scratch.0, args);
            assert_eq!(
                (outcome.unwrap(), out, err),
                (0, String::new(), String::new())
            );
        }
    }

    #[test]
    fn invalid_size_section_could_not_run() {
        let scratch = Scratch::new("invalid");
        write(&scratch.0, "greenspotter.toml", "[size]\nceiling = 0\n");
        let (outcome, out, _) = run_in(&scratch.0, &[]);
        match outcome {
            Err(Failure::CouldNotRun(cause)) => assert!(cause.contains("ceiling"), "{cause}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(out, "");
    }

    #[test]
    fn grammar_rejects_unknown_flags_and_conflicts() {
        let parse = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
            parse_options(&args)
        };
        assert!(matches!(parse(&["--bogus"]), Err(Failure::Usage(_))));
        assert!(matches!(
            parse(&["--staged", "--tree"]),
            Err(Failure::Usage(_))
        ));
        assert!(matches!(
            parse(&["count", "--staged"]),
            Err(Failure::Usage(_))
        ));
        assert!(matches!(
            parse(&["summary", "--tree"]),
            Err(Failure::Usage(_))
        ));
        assert!(matches!(parse(&["bogus"]), Err(Failure::Usage(_))));
        assert!(matches!(parse(&["-C"]), Err(Failure::Usage(_))));
        let attached = parse(&["count", "--tree", "-Cx"]).unwrap();
        assert_eq!(attached.directory.as_deref(), Some("x"));
    }

    #[test]
    fn ratchet_finds_a_rise_in_files_over_the_ceiling() {
        let scratch = Scratch::new("rise");
        repository(&scratch.0, "[size]\nceiling = 10\n");
        git(&scratch.0, &["branch", "-q", "main", "trunk"]);
        git(&scratch.0, &["checkout", "-q", "-b", "work"]);
        write(&scratch.0, "src/big.rs", &lines(20));
        write(&scratch.0, "src/big_test.go", &lines(30));
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: grow"]);
        let (outcome, out, err) = run_in(&scratch.0, &["--tree"]);
        assert_eq!(outcome.unwrap(), 1);
        assert!(out.contains("files newly over 10 lines"), "{out}");
        assert!(out.contains("  src/big.rs 20 lines\n"), "{out}");
        assert!(!out.contains("big_test.go"), "{out}");
        assert_eq!(err, "");
        let (outcome, out, _) = run_in(&scratch.0, &["count"]);
        assert_eq!(outcome.unwrap(), 0);
        assert!(
            out.starts_with("production files: 2\nover 10: 1\n"),
            "{out}"
        );
        assert!(out.contains("over 10: 0"), "{out}");
    }

    /// A repository on `trunk` (also `main`) with one 20-line file over a
    /// ceiling of 10, then branch `work`.
    fn file_repository(name: &str) -> Scratch {
        let scratch = Scratch::new(name);
        repository(&scratch.0, "[size]\nceiling = 10\n");
        write(&scratch.0, "src/old.rs", &lines(20));
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: old"]);
        git(&scratch.0, &["branch", "-q", "main", "trunk"]);
        git(&scratch.0, &["checkout", "-q", "-b", "work"]);
        scratch
    }

    #[test]
    fn a_swap_of_files_over_the_ceiling_fails_the_ratchet() {
        let scratch = file_repository("file-swap");
        write(&scratch.0, "src/old.rs", &lines(5));
        write(&scratch.0, "src/new.rs", &lines(20));
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: swap"]);
        let (outcome, out, _) = run_in(&scratch.0, &["--tree"]);
        assert_eq!(outcome.unwrap(), 1, "{out}");
        assert!(out.contains("files newly over 10 lines"), "{out}");
        assert!(out.contains("  src/new.rs 20 lines\n"), "{out}");
        assert!(!out.contains("src/old.rs"), "{out}");
    }

    #[test]
    fn growth_of_a_file_already_over_the_ceiling_passes_the_ratchet() {
        let scratch = file_repository("file-grow");
        write(&scratch.0, "src/old.rs", &lines(200));
        git(&scratch.0, &["commit", "-q", "-am", "chore: grow"]);
        let (outcome, out, _) = run_in(&scratch.0, &["--tree"]);
        assert_eq!((outcome.unwrap(), out.as_str()), (0, ""));
    }

    #[test]
    fn a_drop_of_a_file_below_the_ceiling_passes_the_ratchet() {
        let scratch = file_repository("file-drop");
        write(&scratch.0, "src/old.rs", &lines(5));
        git(&scratch.0, &["commit", "-q", "-am", "chore: drop"]);
        let (outcome, out, _) = run_in(&scratch.0, &["--tree"]);
        assert_eq!((outcome.unwrap(), out.as_str()), (0, ""));
    }

    #[test]
    fn ratchet_passes_when_the_count_holds_and_the_inline_tests_are_cut() {
        let scratch = Scratch::new("hold");
        repository(&scratch.0, "[size]\nceiling = 10\n");
        git(&scratch.0, &["branch", "-q", "main"]);
        write(
            &scratch.0,
            "src/small.rs",
            &format!("{}#[cfg(test)]\nmod tests {{\n{}}}\n", lines(5), lines(50)),
        );
        git(&scratch.0, &["commit", "-q", "-am", "chore: tests"]);
        let (outcome, out, err) = run_in(&scratch.0, &[]);
        assert_eq!(
            (outcome.unwrap(), out, err),
            (0, String::new(), String::new())
        );
    }

    #[test]
    fn missing_base_ref_skips_the_ratchet_with_one_stderr_line() {
        let scratch = Scratch::new("nobase");
        repository(&scratch.0, "[size]\nceiling = 1\n");
        let (outcome, out, err) = run_in(&scratch.0, &[]);
        assert_eq!((outcome.unwrap(), out.as_str()), (0, ""));
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(
            err.contains("no merge-base") && err.contains("git remote set-head"),
            "{err}"
        );
    }

    #[test]
    fn shallow_clone_skips_the_ratchet_with_one_stderr_line() {
        let source = Scratch::new("shallow-source");
        repository(&source.0, "[size]\nceiling = 1\n");
        write(&source.0, "src/more.rs", &lines(3));
        git(&source.0, &["add", "-A"]);
        git(&source.0, &["commit", "-q", "-m", "chore: second"]);
        let clone = Scratch::new("shallow-clone");
        let url = format!("file://{}", source.0.display());
        git(&clone.0, &["clone", "-q", "--depth", "1", &url, "."]);
        let (outcome, out, err) = run_in(&clone.0, &["--tree"]);
        assert_eq!((outcome.unwrap(), out.as_str()), (0, ""));
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(
            err.contains("shallow") && err.contains("git fetch --unshallow"),
            "{err}"
        );
    }

    fn git_dated(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .env("GIT_AUTHOR_DATE", "2020-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z")
            .current_dir(dir)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn shallow_clone_of_a_repository_with_a_group(name: &str) -> (Scratch, Scratch) {
        let source = Scratch::new(&format!("{name}-source"));
        repository(&source.0, "[size]\nceiling = 1000\ngroup_lines = 6\n");
        write(&source.0, "src/big/mod.rs", &lines(8));
        git(&source.0, &["add", "-A"]);
        git(&source.0, &["commit", "-q", "-m", "chore: second"]);
        let clone = Scratch::new(&format!("{name}-clone"));
        let url = format!("file://{}", source.0.display());
        git(&clone.0, &["clone", "-q", "--depth", "1", &url, "."]);
        (source, clone)
    }

    #[test]
    fn a_shallow_clone_with_a_qualifying_group_still_prints_it_and_exits_one() {
        let (_source, clone) = shallow_clone_of_a_repository_with_a_group("shallow-group");
        let (outcome, out, err) = run_in(&clone.0, &["--tree"]);
        assert_eq!(outcome.unwrap(), 1);
        assert!(
            out.starts_with("src/big/mod.rs:1 group big 8 lines (limit 6)\n"),
            "{out}"
        );
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(err.contains("shallow"), "{err}");
    }

    #[test]
    fn a_shallow_clone_without_a_group_finding_is_silent_on_stdout_with_one_diagnostic() {
        let source = Scratch::new("shallow-quiet-source");
        repository(&source.0, "[size]\nceiling = 1000\ngroup_lines = 100\n");
        write(&source.0, "src/more.rs", &lines(3));
        git(&source.0, &["add", "-A"]);
        git(&source.0, &["commit", "-q", "-m", "chore: second"]);
        let clone = Scratch::new("shallow-quiet-clone");
        let url = format!("file://{}", source.0.display());
        git(&clone.0, &["clone", "-q", "--depth", "1", &url, "."]);
        let (outcome, out, err) = run_in(&clone.0, &[]);
        assert_eq!((outcome.unwrap(), out.as_str()), (0, ""));
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(err.contains("git fetch --unshallow"), "{err}");
    }

    #[test]
    fn complete_history_without_a_default_base_ref_still_evaluates_staged_growth() {
        let scratch = Scratch::new("no-base-growth");
        git(&scratch.0, &["init", "-q", "-b", "trunk"]);
        write(
            &scratch.0,
            "greenspotter.toml",
            "[size]\nceiling = 10\ngrowth_lines = 20\n",
        );
        write(&scratch.0, "src/small.rs", &lines(12));
        git(&scratch.0, &["add", "-A"]);
        git_dated(&scratch.0, &["commit", "-q", "-m", "chore: first"]);
        write(&scratch.0, "src/small.rs", &lines(40));
        git(&scratch.0, &["add", "-A"]);
        let (outcome, out, err) = run_in(&scratch.0, &["--staged"]);
        assert_eq!(outcome.unwrap(), 1);
        assert!(out.starts_with("src/small.rs:1 growth +28 lines"), "{out}");
        assert!(!err.contains("skipped growth"), "{err}");
        let (outcome, _, err) = run_in(&scratch.0, &["--tree"]);
        assert_eq!(outcome.unwrap(), 0);
        assert!(err.contains("no merge-base"), "{err}");
    }

    #[test]
    fn head_commit_is_absent_only_on_exit_status_one() {
        let exited = |code: i32| Ok(Ended::Exited(std::process::ExitStatus::from_raw(code << 8)));
        assert_eq!(exit_one_means_no(exited(0), "git test"), Ok(true));
        assert_eq!(exit_one_means_no(exited(1), "git test"), Ok(false));
        assert!(matches!(
            exit_one_means_no(exited(128), "git test"),
            Err(Failure::CouldNotRun(_))
        ));
        assert_eq!(
            exit_one_means_no(
                Ok(Ended::PipeHeld(std::process::ExitStatus::from_raw(0))),
                "git test"
            ),
            Err(Failure::CouldNotRun(
                "`git test` exited (exit status: 0), but a process it started still held \
                 its output open"
                    .to_string()
            ))
        );
        assert!(matches!(
            exit_one_means_no(Ok(Ended::TimedOut), "git test"),
            Err(Failure::CouldNotRun(_))
        ));
        assert!(matches!(
            exit_one_means_no(
                Err(process::Failure::Missing("git".to_string())),
                "git test"
            ),
            Err(Failure::CouldNotRun(_))
        ));
    }

    #[test]
    fn a_repository_without_a_commit_has_no_head_commit() {
        let scratch = Scratch::new("unborn");
        git(&scratch.0, &["init", "-q", "-b", "trunk"]);
        assert_eq!(has_head_commit(&scratch.0), Ok(false));
    }

    #[test]
    fn closed_output_keeps_the_status_so_far_for_the_ratchet_and_count() {
        let scratch = Scratch::new("closed");
        repository(&scratch.0, "[size]\nceiling = 10\n");
        git(&scratch.0, &["branch", "-q", "main", "trunk"]);
        git(&scratch.0, &["checkout", "-q", "-b", "work"]);
        write(&scratch.0, "src/big.rs", &lines(20));
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: grow"]);
        let options = parse_options(&[]).unwrap();
        let outcome = execute(
            &options,
            &scratch.0,
            1_800_000_000,
            &mut ClosedPipe,
            &mut Vec::new(),
        );
        assert_eq!(outcome.unwrap(), 1);
    }

    fn shell_lines(count: usize) -> String {
        "echo hi\n".repeat(count)
    }

    /// A repository on `trunk` (also `main`) with one 800-line shell
    /// directory, then branch `work`.
    fn shell_repository(name: &str, config: &str) -> Scratch {
        let scratch = Scratch::new(name);
        repository(&scratch.0, config);
        write(&scratch.0, "ci/run.sh", &shell_lines(800));
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: shell"]);
        git(&scratch.0, &["branch", "-q", "main", "trunk"]);
        git(&scratch.0, &["checkout", "-q", "-b", "work"]);
        scratch
    }

    #[test]
    fn a_huge_shell_file_leaves_the_file_ceiling_count_unchanged() {
        let scratch = Scratch::new("shell-ceiling");
        repository(&scratch.0, "[size]\nceiling = 10\nshell_dir_lines = 5000\n");
        write(&scratch.0, "tools/big.sh", &shell_lines(1500));
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: shell"]);
        let (outcome, out, _) = run_in(&scratch.0, &["count"]);
        assert_eq!(outcome.unwrap(), 0);
        assert!(
            out.starts_with("production files: 1\nover 10: 0\n"),
            "{out}"
        );
        assert!(
            out.contains("shell directories at or over 5000: 0\n"),
            "{out}"
        );
    }

    #[test]
    fn a_shell_directory_over_the_mark_warns_and_a_second_one_fails_the_ratchet() {
        let scratch = shell_repository("shell-rise", "[size]\nshell_dir_lines = 800\n");
        let (outcome, out, err) = run_in(&scratch.0, &["--tree"]);
        assert_eq!((outcome.unwrap(), err.as_str()), (0, ""));
        assert!(
            out.starts_with("warn: shell directory ci: 800 lines (>= 800)\n  "),
            "{out}"
        );
        assert!(
            out.contains("shell_dir_lines in greenspotter.toml"),
            "{out}"
        );
        assert!(out.lines().all(|line| line.chars().count() < 80), "{out}");
        write(&scratch.0, "ops/a.sh", &shell_lines(799));
        write(&scratch.0, "ops/b.bash", &shell_lines(1));
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: second"]);
        let (outcome, out, _) = run_in(&scratch.0, &["--tree"]);
        assert_eq!(outcome.unwrap(), 1);
        assert!(out.contains("newly at or over 800 lines"), "{out}");
        assert!(out.contains("  ops 800 lines\n"), "{out}");
        assert!(!out.contains("  ci 800 lines"), "{out}");
    }

    #[test]
    fn a_swap_of_shell_directories_fails_the_ratchet() {
        let scratch = shell_repository("shell-swap", "[size]\nshell_dir_lines = 800\n");
        write(&scratch.0, "ci/run.sh", &shell_lines(799));
        write(&scratch.0, "ops/a.sh", &shell_lines(800));
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: swap"]);
        let (outcome, out, _) = run_in(&scratch.0, &["--tree"]);
        assert_eq!(outcome.unwrap(), 1);
        assert!(out.contains("newly at or over 800 lines"), "{out}");
        assert!(out.contains("  ops 800 lines\n"), "{out}");
        assert!(!out.contains("  ci "), "{out}");
    }

    #[test]
    fn growth_of_an_over_directory_passes_the_ratchet() {
        let scratch = shell_repository("shell-growth", "[size]\nshell_dir_lines = 800\n");
        write(&scratch.0, "ci/more.sh", &shell_lines(100));
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: grow"]);
        let (outcome, out, _) = run_in(&scratch.0, &["--tree"]);
        assert_eq!(outcome.unwrap(), 0, "{out}");
    }

    #[test]
    fn a_drop_of_an_over_directory_passes_the_ratchet() {
        let scratch = shell_repository("shell-drop", "[size]\nshell_dir_lines = 800\n");
        write(&scratch.0, "ci/run.sh", &shell_lines(10));
        git(&scratch.0, &["commit", "-q", "-am", "chore: drop"]);
        let (outcome, out, _) = run_in(&scratch.0, &["--tree"]);
        assert_eq!(outcome.unwrap(), 0, "{out}");
    }

    #[test]
    fn a_shell_directory_under_the_mark_prints_nothing() {
        let scratch = Scratch::new("shell-under");
        repository(&scratch.0, "[size]\nshell_dir_lines = 800\n");
        write(&scratch.0, "ops/a.sh", &shell_lines(799));
        write(&scratch.0, "ops/blank.sh", "\n  \n\n");
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: shell"]);
        git(&scratch.0, &["branch", "-q", "main", "trunk"]);
        let (outcome, out, err) = run_in(&scratch.0, &["--tree"]);
        assert_eq!(
            (outcome.unwrap(), out, err),
            (0, String::new(), String::new())
        );
    }

    #[test]
    fn staged_prints_nothing_for_shell() {
        let scratch = shell_repository("shell-staged", "[size]\nshell_dir_lines = 10\n");
        write(&scratch.0, "ci/more.sh", &shell_lines(2000));
        git(&scratch.0, &["add", "-A"]);
        let (outcome, out, err) = run_in(&scratch.0, &["--staged"]);
        assert_eq!((outcome.unwrap(), out), (0, String::new()));
        assert!(!err.contains("shell"), "{err}");
    }

    #[test]
    fn excluded_shell_files_never_make_a_directory() {
        let scratch = Scratch::new("shell-excluded");
        repository(&scratch.0, "[size]\nshell_dir_lines = 10\n");
        for path in [
            "tests/a.sh",
            "x/e2e/a.sh",
            "hack/a.sh",
            "completions/a.bash",
            "vendor/a.sh",
            "ops/test-run.sh",
            "ops/run_test.sh",
            "ops/run.test.sh",
        ] {
            write(&scratch.0, path, &shell_lines(20));
        }
        write(
            &scratch.0,
            "ops/gen.sh",
            &format!("# DO NOT EDIT\n{}", shell_lines(20)),
        );
        git(&scratch.0, &["add", "-A"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: shell"]);
        let (_, out, _) = run_in(&scratch.0, &["count"]);
        assert!(
            out.contains("shell directories at or over 10: 0\n"),
            "{out}"
        );
    }

    #[test]
    fn the_summary_names_shell_directories() {
        let scratch = shell_repository("shell-summary", "[size]\nshell_dir_lines = 800\n");
        let args = vec!["summary".to_string()];
        let options = parse_options(&args).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        execute(&options, &scratch.0, 1_800_000_000, &mut out, &mut err).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(
            out.contains("  shell    1 of 800+ lines; largest: ci 800\n"),
            "{out}"
        );
    }

    #[test]
    fn a_shallow_clone_still_warns_on_shell_and_skips_the_ratchet() {
        let source = shell_repository("shell-shallow-source", "[size]\nshell_dir_lines = 800\n");
        let clone = Scratch::new("shell-shallow-clone");
        let url = format!("file://{}", source.0.display());
        git(&clone.0, &["clone", "-q", "--depth", "1", &url, "."]);
        let (outcome, out, err) = run_in(&clone.0, &["--tree"]);
        assert_eq!(outcome.unwrap(), 0);
        assert!(out.starts_with("warn: shell directory ci:"), "{out}");
        assert_eq!(err.lines().count(), 1, "{err}");
    }

    #[test]
    fn double_dash_ends_options() {
        let parse = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
            parse_options(&args)
        };
        assert!(parse(&["count", "--"]).is_ok());
        assert!(matches!(parse(&["--", "--staged"]), Err(Failure::Usage(_))));
        assert!(matches!(parse(&["--", "count"]), Err(Failure::Usage(_))));
        assert_eq!(
            parse(&["--staged"]).unwrap().subcommand,
            Subcommand::Check(Scope::Staged)
        );
    }
}
