//! The growth signal of ADR-0089: a staged production file over the ceiling
//! that grew by `growth_lines` or more since the last commit at or before
//! `growth_days` ago, unless a dated `holds-until:` waiver in the file's
//! leading comments says so.

use std::io::Write;
use std::path::Path;

use greenspotter::config::SizeConfig;

use crate::check::{comment_style, is_comment_line, CommentStyle};
use crate::coverage::Failure;
use crate::process;

use super::classify::{self, Kind};

const SECONDS_PER_DAY: u64 = 86_400;
const WAIVER_MARKER: &str = "holds-until:";
const DATE_LENGTH: usize = "YYYY-MM-DD".len();

/// A calendar date; the derived order is chronological.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Date {
    year: i64,
    month: u32,
    day: u32,
}

impl Date {
    /// The UTC date of a Unix time, by the civil-from-days algorithm.
    pub(super) fn from_unix(seconds: u64) -> Date {
        let days = (seconds / SECONDS_PER_DAY) as i64 + 719_468;
        let era = days.div_euclid(146_097);
        let day_of_era = days.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        } as u32;
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Date { year, month, day }
    }

    fn parse(text: &str) -> Option<Date> {
        let bytes = text.as_bytes();
        let shaped = bytes.len() == DATE_LENGTH
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes
                .iter()
                .enumerate()
                .all(|(at, byte)| at == 4 || at == 7 || byte.is_ascii_digit());
        if !shaped {
            return None;
        }
        let year = text[..4].parse().ok()?;
        let month: u32 = text[5..7].parse().ok()?;
        let day: u32 = text[8..10].parse().ok()?;
        ((1..=12).contains(&month) && (1..=31).contains(&day)).then_some(Date { year, month, day })
    }

    pub(super) fn display(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A `holds-until: <date>` comment with its line (1-based).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Waiver {
    date: Date,
    has_reason: bool,
    line: usize,
}

/// The dated waiver in a comment line; `holds-until:` followed by anything
/// but a date (an id such as `f129`) is not one.
pub(super) fn parse_waiver(line: &str, line_number: usize) -> Option<Waiver> {
    let at = line.find(WAIVER_MARKER)?;
    let rest = line[at + WAIVER_MARKER.len()..].trim_start();
    let date = Date::parse(rest.get(..DATE_LENGTH)?)?;
    let after_date = &rest[DATE_LENGTH..];
    if after_date
        .chars()
        .next()
        .is_some_and(|c| !c.is_whitespace())
    {
        return None;
    }
    let reason = after_date
        .trim_start()
        .strip_prefix('—')
        .or_else(|| after_date.trim_start().strip_prefix('-'))
        .map(|reason| reason.trim().trim_end_matches("*/").trim())
        .unwrap_or("");
    Some(Waiver {
        date,
        has_reason: !reason.is_empty(),
        line: line_number,
    })
}

/// The waivers in the file's leading comment lines, before any code line.
pub(super) fn file_waivers(text: &str, style: CommentStyle) -> Vec<Waiver> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if !is_comment_line(line, style) {
            break;
        }
        found.extend(parse_waiver(line, index + 1));
    }
    found
}

/// What the waivers of a file make of its growth finding.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Standing {
    Waived,
    Expired(Date, usize),
    NoReason(usize),
    Unwaived,
}

pub(super) fn standing(waivers: &[Waiver], today: Date) -> Standing {
    if waivers
        .iter()
        .any(|waiver| waiver.has_reason && waiver.date >= today)
    {
        return Standing::Waived;
    }
    if let Some(waiver) = waivers.iter().rev().find(|waiver| waiver.has_reason) {
        return Standing::Expired(waiver.date, waiver.line);
    }
    match waivers.last() {
        Some(waiver) => Standing::NoReason(waiver.line),
        None => Standing::Unwaived,
    }
}

fn git_failure(cause: process::Failure) -> Failure {
    Failure::CouldNotRun(cause.into_message())
}

fn git_bytes(root: &Path, args: &[&str]) -> Result<Vec<u8>, Failure> {
    process::run_bytes("git", args, root, process::DEADLINE).map_err(git_failure)
}

/// Why growth cannot be measured, with the fix.
enum Skip {
    NoCommit,
    Shallow,
    NoBase(usize),
}

impl Skip {
    fn diagnostic(&self) -> String {
        let (cause, fix) = match self {
            Skip::NoCommit => ("HEAD names no commit".to_string(), "make a first commit"),
            Skip::Shallow => (
                "this is a shallow clone, so history is incomplete".to_string(),
                "git fetch --unshallow",
            ),
            Skip::NoBase(days) => (
                format!("no commit at or before {days} days ago"),
                "wait until the history is that old, or git fetch --unshallow",
            ),
        };
        format!("greenspotter size: skipped growth: {cause}; fix: {fix}")
    }
}

/// The date a current waiver (dated today or later, with a reason) holds the
/// file's finding until: the latest such date.
pub(super) fn waived_until(waivers: &[Waiver], today: Date) -> Option<Date> {
    waivers
        .iter()
        .filter(|waiver| waiver.has_reason && waiver.date >= today)
        .map(|waiver| waiver.date)
        .max()
}

/// The commit growth is measured against, or the one-line diagnostic saying
/// why there is none.
pub(super) fn growth_base(
    root: &Path,
    size: &SizeConfig,
    now: u64,
) -> Result<Result<String, String>, Failure> {
    Ok(base_commit(root, size, now)?.map_err(|skip| skip.diagnostic()))
}

/// The last commit on HEAD's history at or before the start of the window.
fn base_commit(root: &Path, size: &SizeConfig, now: u64) -> Result<Result<String, Skip>, Failure> {
    let head = process::run(
        "git",
        &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"],
        root,
        process::DEADLINE,
    );
    if head.is_err() {
        return Ok(Err(Skip::NoCommit));
    }
    let shallow = git_bytes(root, &["rev-parse", "--is-shallow-repository"])?;
    if String::from_utf8_lossy(&shallow).trim() == "true" {
        return Ok(Err(Skip::Shallow));
    }
    let window = size.growth_days as u64 * SECONDS_PER_DAY;
    let before = format!("--before={}", now.saturating_sub(window));
    let found = git_bytes(root, &["rev-list", "-1", &before, "HEAD"])?;
    let commit = String::from_utf8_lossy(&found).trim().to_string();
    if commit.is_empty() {
        return Ok(Err(Skip::NoBase(size.growth_days)));
    }
    Ok(Ok(commit))
}

/// The bytes of `spec` (`<commit>:<path>`), or none when it names nothing.
pub(super) fn blob_at(root: &Path, spec: &str) -> Result<Option<Vec<u8>>, Failure> {
    let answer = process::run_with_input(
        "git",
        &["cat-file", "--batch"],
        root,
        process::DEADLINE,
        format!("{spec}\n").into_bytes(),
    )
    .map_err(git_failure)?;
    let broken =
        || Failure::CouldNotRun(format!("`git cat-file --batch` answered {spec} unreadably"));
    let end = answer
        .iter()
        .position(|byte| *byte == b'\n')
        .ok_or_else(broken)?;
    let header = std::str::from_utf8(&answer[..end]).map_err(|_| broken())?;
    if header.ends_with(" missing") {
        return Ok(None);
    }
    let size: usize = header
        .rsplit(' ')
        .next()
        .and_then(|size| size.parse().ok())
        .ok_or_else(broken)?;
    let bytes = answer.get(end + 1..end + 1 + size).ok_or_else(broken)?;
    Ok(Some(bytes.to_vec()))
}

/// A staged production file over the ceiling.
struct Staged {
    path: String,
    language: classify::Language,
    text: String,
    lines: usize,
}

fn staged_over_ceiling(root: &Path, ceiling: usize) -> Result<Vec<Staged>, Failure> {
    let listing = git_bytes(
        root,
        &[
            "diff",
            "--cached",
            "--name-only",
            "-z",
            "--diff-filter=ACMR",
        ],
    )?;
    let mut found = Vec::new();
    for raw in listing
        .split(|byte| *byte == 0)
        .filter(|raw| !raw.is_empty())
    {
        let Ok(path) = std::str::from_utf8(raw) else {
            continue;
        };
        let Some(language) = classify::language_of(path) else {
            continue;
        };
        if classify::classify_path(path, language) != Kind::Production {
            continue;
        }
        let blob = git_bytes(root, &["cat-file", "blob", &format!(":0:{path}")])?;
        let text = String::from_utf8_lossy(&blob).into_owned();
        let head: Vec<&str> = text.lines().take(10).collect();
        if classify::classify(path, language, &head) != Kind::Production {
            continue;
        }
        let lines = classify::production_lines(language, &text);
        if lines > ceiling {
            found.push(Staged {
                path: path.to_string(),
                language,
                text,
                lines,
            });
        }
    }
    Ok(found)
}

pub(super) fn hint(path: &str, line: usize) -> String {
    let comment = match comment_style(path) {
        CommentStyle::Hash => "#",
        CommentStyle::Slashes => "//",
    };
    format!("  waive: add `{comment} holds-until: YYYY-MM-DD — <reason>` on line {line}\n")
}

/// Prints the growth findings of the staged files and returns their number.
/// `now` is a Unix time in seconds.
pub(super) fn check(
    size: &SizeConfig,
    root: &Path,
    now: u64,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<usize, Failure> {
    let staged = staged_over_ceiling(root, size.ceiling)?;
    if staged.is_empty() {
        return Ok(0);
    }
    let base = match base_commit(root, size, now)? {
        Ok(base) => base,
        Err(skip) => {
            writeln!(err, "{}", skip.diagnostic()).map_err(|cause| {
                Failure::CouldNotRun(format!("cannot write to stderr: {cause}"))
            })?;
            return Ok(0);
        }
    };
    let today = Date::from_unix(now);
    let mut text = String::new();
    let mut findings = 0;
    for file in &staged {
        let before = match blob_at(root, &format!("{base}:{}", file.path))? {
            Some(bytes) => {
                classify::production_lines(file.language, &String::from_utf8_lossy(&bytes))
            }
            None => 0,
        };
        let growth = file.lines.saturating_sub(before);
        if growth < size.growth_lines {
            continue;
        }
        let waivers = file_waivers(&file.text, comment_style(&file.path));
        let path = &file.path;
        match standing(&waivers, today) {
            Standing::Waived => continue,
            Standing::Unwaived => {
                text.push_str(&format!(
                    "{path}:1 growth +{growth} lines in {} d (limit {})\n",
                    size.growth_days, size.growth_lines
                ));
                text.push_str(&hint(path, 1));
            }
            Standing::Expired(date, line) => {
                text.push_str(&format!(
                    "{path}:{line} waiver expired {}\n",
                    date.display()
                ));
                text.push_str(&hint(path, line));
            }
            Standing::NoReason(line) => {
                text.push_str(&format!("{path}:{line} waiver has no reason\n"));
                text.push_str(&hint(path, line));
            }
        }
        findings += 1;
    }
    out.write_all(text.as_bytes())
        .map_err(|cause| Failure::CouldNotRun(format!("cannot write to stdout: {cause}")))?;
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    /// 2020-01-01T00:00:00Z.
    const BASE_TIME: u64 = 1_577_836_800;
    /// 2020-02-15, 45 days later.
    const NOW: u64 = BASE_TIME + 45 * SECONDS_PER_DAY;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir()
                .join(format!("greenspotter-growth-{name}-{}", std::process::id()));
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

    fn git_at(dir: &Path, date: Option<&str>, args: &[&str]) {
        let mut command = Command::new("git");
        command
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
            .current_dir(dir);
        if let Some(date) = date {
            command
                .env("GIT_AUTHOR_DATE", date)
                .env("GIT_COMMITTER_DATE", date);
        }
        assert!(command.status().unwrap().success(), "git {args:?}");
    }

    fn git(dir: &Path, args: &[&str]) {
        git_at(dir, None, args);
    }

    fn write(dir: &Path, path: &str, text: &str) {
        std::fs::write(dir.join(path), text).unwrap();
    }

    fn lines(count: usize) -> String {
        "let x = 1;\n".repeat(count)
    }

    fn config() -> SizeConfig {
        SizeConfig {
            ceiling: 10,
            growth_lines: 20,
            growth_days: 30,
            function_lines: 100,
            group_lines: 1000,
            package_root: None,
        }
    }

    /// A repository whose only commit, dated 2020-01-01, holds `src.rs` with
    /// 12 lines.
    fn repository(name: &str) -> Scratch {
        let scratch = Scratch::new(name);
        git(&scratch.0, &["init", "-q", "-b", "trunk"]);
        write(&scratch.0, "src.rs", &lines(12));
        git(&scratch.0, &["add", "-A"]);
        git_at(
            &scratch.0,
            Some("2020-01-01T00:00:00Z"),
            &["commit", "-q", "-m", "chore: first"],
        );
        scratch
    }

    fn stage(dir: &Path, path: &str, text: &str) {
        write(dir, path, text);
        git(dir, &["add", path]);
    }

    fn run(dir: &Path) -> (Result<usize, Failure>, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let result = check(&config(), dir, NOW, &mut out, &mut err);
        (
            result,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn growth_over_the_limit_is_a_finding_with_a_hint() {
        let scratch = repository("over");
        stage(&scratch.0, "src.rs", &lines(40));
        let (result, out, err) = run(&scratch.0);
        assert_eq!(result.unwrap(), 1);
        assert_eq!(
            out,
            "src.rs:1 growth +28 lines in 30 d (limit 20)\n  waive: add `// holds-until: YYYY-MM-DD — <reason>` on line 1\n"
        );
        assert_eq!(err, "");
    }

    #[test]
    fn growth_under_the_limit_is_not_a_finding() {
        let scratch = repository("under");
        stage(&scratch.0, "src.rs", &lines(31));
        let (result, out, _) = run(&scratch.0);
        assert_eq!((result.unwrap(), out.as_str()), (0, ""));
    }

    #[test]
    fn future_waiver_suppresses_and_expired_waiver_is_its_own_finding() {
        let scratch = repository("waiver");
        let body = lines(40);
        stage(
            &scratch.0,
            "src.rs",
            &format!("// holds-until: 2099-01-01 — one writer today\n{body}"),
        );
        let (result, out, _) = run(&scratch.0);
        assert_eq!((result.unwrap(), out.as_str()), (0, ""));
        stage(
            &scratch.0,
            "src.rs",
            &format!("// holds-until: 2020-02-01 — one writer today\n{body}"),
        );
        let (result, out, _) = run(&scratch.0);
        assert_eq!(result.unwrap(), 1);
        assert!(
            out.starts_with("src.rs:1 waiver expired 2020-02-01\n  waive: add `// holds-until"),
            "{out}"
        );
    }

    #[test]
    fn dated_marker_without_a_reason_is_a_finding() {
        let scratch = repository("no-reason");
        stage(
            &scratch.0,
            "src.rs",
            &format!("// holds-until: 2099-01-01\n{}", lines(40)),
        );
        let (result, out, _) = run(&scratch.0);
        assert_eq!(result.unwrap(), 1);
        assert!(out.starts_with("src.rs:1 waiver has no reason\n"), "{out}");
    }

    #[test]
    fn marker_with_an_id_is_ignored() {
        let scratch = repository("id");
        stage(
            &scratch.0,
            "src.rs",
            &format!("// holds-until: f129 — a gap\n{}", lines(40)),
        );
        let (result, out, _) = run(&scratch.0);
        assert_eq!(result.unwrap(), 1);
        assert!(out.starts_with("src.rs:1 growth +"), "{out}");
    }

    #[test]
    fn the_hint_pasted_is_a_valid_waiver_with_either_dash() {
        for dash in ["—", "-"] {
            let scratch = repository("hint");
            stage(&scratch.0, "src.rs", &lines(40));
            let (_, out, _) = run(&scratch.0);
            let hint_line = out.lines().nth(1).unwrap();
            let pasted = hint_line
                .split('`')
                .nth(1)
                .unwrap()
                .replace("YYYY-MM-DD", "2099-12-31")
                .replace("<reason>", "because")
                .replace('—', dash);
            stage(&scratch.0, "src.rs", &format!("{pasted}\n{}", lines(40)));
            let (result, out, _) = run(&scratch.0);
            assert_eq!((result.unwrap(), out.as_str()), (0, ""), "dash {dash}");
        }
    }

    #[test]
    fn a_renamed_file_reads_as_born_in_the_window() {
        let scratch = repository("rename");
        git(&scratch.0, &["mv", "src.rs", "moved.rs"]);
        stage(&scratch.0, "moved.rs", &lines(31));
        let (result, out, _) = run(&scratch.0);
        assert_eq!(result.unwrap(), 1);
        assert!(out.starts_with("moved.rs:1 growth +31 lines"), "{out}");
    }

    #[test]
    fn the_staged_blob_is_measured_not_the_working_tree() {
        let scratch = repository("blob");
        stage(&scratch.0, "src.rs", &lines(40));
        write(&scratch.0, "src.rs", &lines(12));
        let (result, out, _) = run(&scratch.0);
        assert_eq!(result.unwrap(), 1);
        assert!(out.starts_with("src.rs:1 growth +28 lines"), "{out}");
        stage(&scratch.0, "src.rs", &lines(12));
        write(&scratch.0, "src.rs", &lines(40));
        let (result, out, _) = run(&scratch.0);
        assert_eq!((result.unwrap(), out.as_str()), (0, ""));
    }

    #[test]
    fn a_shallow_clone_skips_growth_with_one_stderr_line() {
        let source = repository("shallow-source");
        stage(&source.0, "src.rs", &lines(13));
        git(&source.0, &["commit", "-q", "-m", "chore: second"]);
        let clone = Scratch::new("shallow-clone");
        let url = format!("file://{}", source.0.display());
        git(&clone.0, &["clone", "-q", "--depth", "1", &url, "."]);
        stage(&clone.0, "src.rs", &lines(60));
        let (result, out, err) = run(&clone.0);
        assert_eq!((result.unwrap(), out.as_str()), (0, ""));
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(err.contains("git fetch --unshallow"), "{err}");
    }

    #[test]
    fn dates_convert_and_order() {
        assert_eq!(Date::from_unix(BASE_TIME).display(), "2020-01-01");
        assert_eq!(Date::from_unix(NOW).display(), "2020-02-15");
        assert!(Date::parse("2020-13-01").is_none());
        assert!(Date::parse("f129").is_none());
    }
}
