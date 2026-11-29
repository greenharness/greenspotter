//! `greenspotter size`: the code-size signals of ADR-0089, read from the
//! `[size]` section of `greenspotter.toml`. A repository without the section
//! gets no output and exit 0. This phase has the file-over-ceiling count
//! ratchet and `count`; growth, function length, package groups and the
//! summary follow.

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
use crate::process;

pub(crate) const USAGE: &str = "\
usage: greenspotter size [--staged|--tree] [-C <dir>] [--no-color]
       greenspotter size count [--tree] [-C <dir>] [--no-color]
       greenspotter size summary [-C <dir>] [--no-color]

Checks the size signals of the `[size]` section of greenspotter.toml
(ADR-0089). Warn-only: a repository without the section prints nothing.

  (none)  the ratchet: the number of production files over the ceiling must
          not rise above the merge-base's; `--tree` is the default
  --staged  growth: a staged production file over the ceiling that grew by
          `growth_lines` or more since the last commit `growth_days` ago
          (index content, not the working tree). A path absent then counts
          as 0. A `holds-until: YYYY-MM-DD — <reason>` comment in the file's
          leading comment lines waives it until that date. It also finds
          each staged function longer than `function_lines` non-blank lines
          (ast-grep); a `holds-until:` comment on the first line above it
          that is not an attribute, decorator or doc comment waives it
  count   prints the production files and the files over the ceiling at HEAD
          and, when there is a merge-base, there, then the functions over
          `function_lines` at HEAD (omitted, with one line on stderr, when
          ast-grep is not installed)
  summary at most four lines of at most 80 columns on the committed tree
          (`greenspotter.size-summary/1`, docs/formats.md): the files over
          the ceiling, the growing ones, the package groups; a part that
          cannot be read or is empty is left out; nothing without `[size]`

flags:
  --staged      the staged signals
  --tree        the committed tree (the default)
  -C <dir>      work in the repository containing <dir> (default .)
  --no-color    no colour (nothing here is coloured yet)
  -h, --help    this text

exit status:
  0  no findings, or no `[size]` section
  1  the ratchet found the count risen, or growth found a file
  2  usage error
  3  could not run (greenspotter.toml unreadable or its `[size]` invalid,
     git failing, the -C directory cannot be entered, an unmerged staged
     file, ast-grep of the wrong version or timing out)

A shallow clone, or a repository with no merge-base, no base ref or no commit
old enough, skips the ratchet or growth with one line on stderr naming the cause and the fix; it is not an
error.
";

#[derive(Debug, PartialEq, Eq)]
enum Subcommand {
    Check,
    Count,
    Summary,
}

#[derive(Debug, PartialEq, Eq)]
struct Options {
    subcommand: Subcommand,
    staged: bool,
    directory: Option<String>,
}

fn parse_options(args: &[String]) -> Result<Options, Failure> {
    let (subcommand, flags) = match args.first().map(String::as_str) {
        Some("count") => (Subcommand::Count, &args[1..]),
        Some("summary") => (Subcommand::Summary, &args[1..]),
        _ => (Subcommand::Check, args),
    };
    let mut options = Options {
        subcommand,
        staged: false,
        directory: None,
    };
    let mut tree = false;
    let mut remaining = flags.iter();
    while let Some(arg) = remaining.next() {
        if arg == "--staged" {
            options.staged = true;
        } else if arg == "--tree" {
            tree = true;
        } else if arg == "--no-color" {
            // Nothing is coloured yet; the flag is part of the grammar.
        } else if arg == "-C" {
            let directory = remaining
                .next()
                .ok_or_else(|| Failure::Usage("`-C` needs a directory".to_string()))?;
            options.directory = Some(directory.clone());
        } else if let Some(attached) = arg.strip_prefix("-C") {
            options.directory = Some(attached.to_string());
        } else if arg.starts_with('-') {
            return Err(Failure::Usage(format!("unknown flag `{arg}`")));
        } else {
            return Err(Failure::Usage(format!(
                "unknown subcommand or operand `{arg}` (count, summary)"
            )));
        }
    }
    if options.staged && tree {
        return Err(Failure::Usage(
            "`--staged` and `--tree` exclude each other".to_string(),
        ));
    }
    if options.staged && options.subcommand == Subcommand::Count {
        return Err(Failure::Usage("`count` takes no `--staged`".to_string()));
    }
    if options.subcommand == Subcommand::Summary && (options.staged || tree) {
        return Err(Failure::Usage(
            "`summary` always reads the committed tree and takes no `--staged` or `--tree`"
                .to_string(),
        ));
    }
    Ok(options)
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

fn write_all(out: &mut impl Write, text: &str) -> Result<(), Failure> {
    match out.write_all(text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(cause) if cause.kind() == ErrorKind::BrokenPipe => Ok(()),
        Err(cause) => Err(Failure::CouldNotRun(format!(
            "cannot write to stdout: {cause}"
        ))),
    }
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
    if options.staged {
        let growing = growth::check(&size, root, now_unix, out, err)?;
        let long = functions::check_staged(&size, root, ast_grep, now_unix, out, err)?;
        return Ok(growing + long);
    }
    match options.subcommand {
        Subcommand::Check => {
            let ratcheted = ratchet(&size, root, out, err)?;
            let grouped = if has_head_commit(root) {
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

/// Why the history-based signals cannot be read, with the fix.
#[derive(Debug, PartialEq, Eq)]
enum Skip {
    NoCommit,
    Shallow,
    NoBase,
}

impl Skip {
    fn diagnostic(&self) -> String {
        let (cause, fix) = match self {
            Skip::NoCommit => ("HEAD names no commit", "make a first commit"),
            Skip::Shallow => (
                "this is a shallow clone, so history is incomplete",
                "git fetch --unshallow",
            ),
            Skip::NoBase => (
                "no merge-base with origin/HEAD, origin/main or main",
                "git remote set-head origin -a, or fetch the base branch",
            ),
        };
        format!("greenspotter size: skipped the file-over-ceiling ratchet: {cause}; fix: {fix}")
    }
}

fn git_output(root: &Path, args: &[&str]) -> Result<String, process::Failure> {
    process::run("git", args, root, process::DEADLINE)
}

fn has_head_commit(root: &Path) -> bool {
    git_output(root, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]).is_ok()
}

/// The merge-base of HEAD and the first base ref that exists, or why there
/// is none.
fn merge_base(root: &Path) -> Result<Result<String, Skip>, Failure> {
    if !has_head_commit(root) {
        return Ok(Err(Skip::NoCommit));
    }
    let shallow = git_output(root, &["rev-parse", "--is-shallow-repository"])
        .map_err(|cause| Failure::CouldNotRun(cause.into_message()))?;
    if shallow.trim() == "true" {
        return Ok(Err(Skip::Shallow));
    }
    for base_ref in DEFAULT_BASE_REFS {
        let commit = format!("{base_ref}^{{commit}}");
        if git_output(root, &["rev-parse", "--verify", "--quiet", &commit]).is_err() {
            continue;
        }
        if let Ok(base) = git_output(root, &["merge-base", "HEAD", base_ref]) {
            let base = base.trim();
            if !base.is_empty() {
                return Ok(Ok(base.to_string()));
            }
        }
    }
    Ok(Err(Skip::NoBase))
}

fn short(commit: &str) -> &str {
    &commit[..commit.len().min(12)]
}

fn ratchet(
    size: &SizeConfig,
    root: &Path,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<usize, Failure> {
    let base = match merge_base(root)? {
        Ok(base) => base,
        Err(skip) => return skipped(&skip, err),
    };
    let head = tree::census(root, "HEAD", size.ceiling)?;
    let before = tree::census(root, &base, size.ceiling)?;
    if head.over_ceiling.len() <= before.over_ceiling.len() {
        return Ok(0);
    }
    let mut text = format!(
        "files over {} lines: {} at HEAD, {} at the merge-base ({}): the count rose\n",
        size.ceiling,
        head.over_ceiling.len(),
        before.over_ceiling.len(),
        short(&base)
    );
    for (path, lines) in &head.over_ceiling {
        text.push_str(&format!("  {path} {lines} lines\n"));
    }
    write_all(out, &text)?;
    Ok(1)
}

fn skipped(skip: &Skip, err: &mut impl Write) -> Result<usize, Failure> {
    writeln!(err, "{}", skip.diagnostic())
        .map_err(|cause| Failure::CouldNotRun(format!("cannot write to stderr: {cause}")))?;
    Ok(0)
}

fn count(
    size: &SizeConfig,
    root: &Path,
    ast_grep: &str,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<usize, Failure> {
    if !has_head_commit(root) {
        return skipped(&Skip::NoCommit, err);
    }
    let head = tree::census(root, "HEAD", size.ceiling)?;
    let mut text = format!(
        "production files: {}\nover {}: {}\n",
        head.production_files,
        size.ceiling,
        head.over_ceiling.len()
    );
    match merge_base(root)? {
        Ok(base) => {
            let before = tree::census(root, &base, size.ceiling)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir()
                .join(format!("greenspotter-size-{name}-{}", std::process::id()));
            // A leftover of an earlier run may or may not exist.
            std::fs::remove_dir_all(&dir).unwrap_or(());
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            // Best-effort cleanup of a temporary directory.
            std::fs::remove_dir_all(&self.0).unwrap_or(());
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
        let result = execute(&options, dir, 1_800_000_000, &mut out, &mut err);
        (
            result,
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
            let (result, out, err) = run_in(&scratch.0, args);
            assert_eq!(
                (result.unwrap(), out, err),
                (0, String::new(), String::new())
            );
        }
    }

    #[test]
    fn invalid_size_section_could_not_run() {
        let scratch = Scratch::new("invalid");
        write(&scratch.0, "greenspotter.toml", "[size]\nceiling = 0\n");
        let (result, out, _) = run_in(&scratch.0, &[]);
        match result {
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
        let (result, out, err) = run_in(&scratch.0, &["--tree"]);
        assert_eq!(result.unwrap(), 1);
        assert!(out.contains("1 at HEAD, 0 at the merge-base"), "{out}");
        assert!(out.contains("src/big.rs 20 lines"), "{out}");
        assert!(!out.contains("big_test.go"), "{out}");
        assert_eq!(err, "");
        let (result, out, _) = run_in(&scratch.0, &["count"]);
        assert_eq!(result.unwrap(), 0);
        assert!(
            out.starts_with("production files: 2\nover 10: 1\n"),
            "{out}"
        );
        assert!(out.contains("over 10: 0"), "{out}");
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
        let (result, out, err) = run_in(&scratch.0, &[]);
        assert_eq!(
            (result.unwrap(), out, err),
            (0, String::new(), String::new())
        );
    }

    #[test]
    fn missing_base_ref_skips_the_ratchet_with_one_stderr_line() {
        let scratch = Scratch::new("nobase");
        repository(&scratch.0, "[size]\nceiling = 1\n");
        let (result, out, err) = run_in(&scratch.0, &[]);
        assert_eq!((result.unwrap(), out.as_str()), (0, ""));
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
        let (result, out, err) = run_in(&clone.0, &["--tree"]);
        assert_eq!((result.unwrap(), out.as_str()), (0, ""));
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(
            err.contains("shallow") && err.contains("git fetch --unshallow"),
            "{err}"
        );
    }
}
