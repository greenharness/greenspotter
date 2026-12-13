//! `greenspotter size summary`: at most five lines of at most 80 columns
//! (`greenspotter.size-summary/1`, docs/formats.md) on the committed tree. A
//! line whose data cannot be read, or is empty, is left out and the cause of
//! the first goes to stderr.

use std::io::Write;
use std::path::Path;

use greenspotter::config::SizeConfig;

use crate::check::comment_style;
use crate::coverage::Failure;

use super::classify;
use super::growth::{self, Date};
use super::{groups, has_head_commit, merge_base, tree, write_all, Skip, RATCHET};

/// Every summary line is at most this many columns.
const WIDTH: usize = 80;
const HEADER: &str = "size (greenspotter.toml, ADR-0089):";
const FILES_PREFIX: &str = "  files    ";
const GROWING_PREFIX: &str = "  growing  ";
const GROUPS_PREFIX: &str = "  groups   ";
const SHELL_PREFIX: &str = "  shell    ";

/// A list entry: a name that may be cut in the middle, and the rest of it.
struct Item {
    name: String,
    rest: String,
}

/// `name` cut in the middle with `…` to at most `room` characters.
pub(super) fn cut_middle(name: &str, room: usize) -> String {
    let length = name.chars().count();
    if length <= room {
        return name.to_string();
    }
    if room == 0 {
        return String::new();
    }
    let kept = room - 1;
    let front = kept - kept / 2;
    let back = kept / 2;
    let head: String = name.chars().take(front).collect();
    let tail: String = name.chars().skip(length - back).collect();
    format!("{head}…{tail}")
}

/// `items` (at least one) joined by `separator` in at most `budget`
/// columns; a list that does not fit ends `, +N more`, and the first name is
/// cut in the middle when even it alone does not fit.
fn fit_items(items: &[Item], separator: &str, budget: usize) -> String {
    let total = items.len();
    for shown in (1..=total).rev() {
        let mut text = items[..shown]
            .iter()
            .map(|item| format!("{}{}", item.name, item.rest))
            .collect::<Vec<_>>()
            .join(separator);
        if shown < total {
            text.push_str(&format!(", +{} more", total - shown));
        }
        if text.chars().count() <= budget {
            return text;
        }
    }
    let tail = if total > 1 {
        format!(", +{} more", total - 1)
    } else {
        String::new()
    };
    let first = &items[0];
    let room = budget.saturating_sub(first.rest.chars().count() + tail.chars().count());
    format!("{}{}{tail}", cut_middle(&first.name, room), first.rest)
}

fn note(err: &mut impl Write, diagnostic: &str) -> Result<(), Failure> {
    writeln!(err, "{diagnostic}")
        .map_err(|cause| Failure::CouldNotRun(format!("cannot write to stderr: {cause}")))
}

fn sized_items(entries: &[(String, usize)]) -> Vec<Item> {
    entries
        .iter()
        .map(|(name, lines)| Item {
            name: name.clone(),
            rest: format!(" {lines}"),
        })
        .collect()
}

fn files_line(
    size: &SizeConfig,
    over: &[(String, usize)],
    before: Option<usize>,
) -> Option<String> {
    if over.is_empty() {
        return None;
    }
    let base = before.map_or(String::new(), |count| format!(" (merge-base {count})"));
    let lead = format!(
        "{FILES_PREFIX}{} over {}{base}; largest: ",
        over.len(),
        size.ceiling
    );
    let budget = WIDTH.saturating_sub(lead.chars().count());
    Some(format!(
        "{lead}{}",
        fit_items(&sized_items(over), ", ", budget)
    ))
}

fn growing_line(
    size: &SizeConfig,
    root: &Path,
    now: u64,
    over: &[(String, usize)],
    err: &mut impl Write,
) -> Result<Option<String>, Failure> {
    if over.is_empty() {
        return Ok(None);
    }
    let base = match growth::growth_base(root, size, now)? {
        Ok(base) => base,
        Err(diagnostic) => {
            note(err, &diagnostic)?;
            return Ok(None);
        }
    };
    let today = Date::from_unix(now);
    let mut items = Vec::new();
    for (path, lines) in over {
        let Some(language) = classify::language_of(path) else {
            continue;
        };
        let before = match growth::blob_at(root, &format!("{base}:{path}"))? {
            Some(bytes) => classify::production_lines(language, &String::from_utf8_lossy(&bytes)),
            None => 0,
        };
        let grown = lines.saturating_sub(before);
        if grown < size.growth_lines {
            continue;
        }
        let until = match growth::blob_at(root, &format!("HEAD:{path}"))? {
            Some(bytes) => growth::waived_until(
                &growth::file_waivers(&String::from_utf8_lossy(&bytes), comment_style(path)),
                today,
            ),
            None => None,
        };
        let holds = until.map_or("none".to_string(), |date| date.display());
        items.push(Item {
            name: path.clone(),
            rest: format!(
                " {lines} lines, +{grown} in {} d (holds-until: {holds})",
                size.growth_days
            ),
        });
    }
    if items.is_empty() {
        return Ok(None);
    }
    let budget = WIDTH.saturating_sub(GROWING_PREFIX.chars().count());
    Ok(Some(format!(
        "{GROWING_PREFIX}{}",
        fit_items(&items, "; ", budget)
    )))
}

fn groups_line(
    size: &SizeConfig,
    root: &Path,
    err: &mut impl Write,
) -> Result<Option<String>, Failure> {
    let (measured, over) = groups::over_limit(size, root)?;
    if measured == 0 && size.package_root.is_none() {
        note(
            err,
            "greenspotter size: skipped the groups: no package_root is set and the default `src/` holds no source; fix: set `package_root` in [size]",
        )?;
        return Ok(None);
    }
    if over.is_empty() {
        return Ok(None);
    }
    let lead = format!(
        "{GROUPS_PREFIX}{} of {}+ lines; largest: ",
        over.len(),
        size.group_lines
    );
    let budget = WIDTH.saturating_sub(lead.chars().count());
    Ok(Some(format!(
        "{lead}{}",
        fit_items(&sized_items(&over), ", ", budget)
    )))
}

fn shell_line(size: &SizeConfig, dirs: &[(String, usize)]) -> Option<String> {
    if dirs.is_empty() {
        return None;
    }
    let lead = format!(
        "{SHELL_PREFIX}{} of {}+ lines; largest: ",
        dirs.len(),
        size.shell_dir_lines
    );
    let budget = WIDTH.saturating_sub(lead.chars().count());
    Some(format!(
        "{lead}{}",
        fit_items(&sized_items(dirs), ", ", budget)
    ))
}

/// Prints the summary of the committed tree; exit 0 whatever it found.
pub(super) fn run(
    size: &SizeConfig,
    root: &Path,
    now: u64,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<usize, Failure> {
    let mut lines = vec![HEADER.to_string()];
    if has_head_commit(root)? {
        let head = tree::census(root, "HEAD", size)?;
        if let Some(line) = tree::not_utf8_note(head.not_utf8) {
            note(err, &line)?;
        }
        let before = match merge_base(root)? {
            Ok(base) => Some(tree::census(root, &base, size)?.over_ceiling.len()),
            Err(skip) => {
                note(err, &skip.diagnostic(RATCHET))?;
                None
            }
        };
        lines.extend(files_line(size, &head.over_ceiling, before));
        lines.extend(growing_line(size, root, now, &head.over_ceiling, err)?);
        lines.extend(groups_line(size, root, err)?);
        lines.extend(shell_line(size, &head.shell_dirs));
    } else {
        note(err, &Skip::NoCommit.diagnostic(RATCHET))?;
    }
    let mut text = lines.join("\n");
    text.push('\n');
    write_all(out, &text)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::super::{execute, parse_options};
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    /// 2020-01-01T00:00:00Z.
    const BASE_TIME: u64 = 1_577_836_800;
    /// 2020-02-15, 45 days later.
    const NOW: u64 = BASE_TIME + 45 * 86_400;
    const CONFIG: &str = "[size]\nceiling = 10\ngrowth_lines = 20\ngrowth_days = 30\ngroup_lines = 30\npackage_root = \"src\"\n";

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!(
                "greenspotter-summary-{name}-{}",
                std::process::id()
            ));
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
        let target = dir.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, text).unwrap();
    }

    fn lines_of(count: usize) -> String {
        "let x = 1;\n".repeat(count)
    }

    /// A repository whose first commit (2020-01-01, branch `main` and
    /// `trunk`) holds `src/old.rs` with 12 lines.
    fn repository(name: &str, config: &str) -> Scratch {
        let scratch = Scratch::new(name);
        git(&scratch.0, &["init", "-q", "-b", "trunk"]);
        write(&scratch.0, "greenspotter.toml", config);
        write(&scratch.0, "src/old.rs", &lines_of(12));
        git(&scratch.0, &["add", "-A"]);
        git_at(
            &scratch.0,
            Some("2020-01-01T00:00:00Z"),
            &["commit", "-q", "-m", "chore: first"],
        );
        git(&scratch.0, &["branch", "-q", "main"]);
        scratch
    }

    fn commit(dir: &Path) {
        git(dir, &["add", "-A"]);
        git(dir, &["commit", "-q", "-m", "chore: more"]);
    }

    fn summarize(dir: &Path) -> (Result<usize, Failure>, String, String) {
        let options = parse_options(&["summary".to_string()]).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let outcome = execute(&options, dir, NOW, &mut out, &mut err);
        (
            outcome,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn assert_fits(out: &str) {
        assert!(out.lines().count() <= 5, "{out}");
        for line in out.lines() {
            assert!(line.chars().count() <= 80, "too wide: {line}");
        }
    }

    #[test]
    fn no_size_section_prints_nothing_and_exits_zero() {
        let scratch = Scratch::new("none");
        write(
            &scratch.0,
            "greenspotter.toml",
            "[architecture]\ncycles = true\n",
        );
        let (outcome, out, err) = summarize(&scratch.0);
        assert_eq!(
            (outcome.unwrap(), out, err),
            (0, String::new(), String::new())
        );
    }

    #[test]
    fn invalid_size_section_prints_nothing_on_stdout() {
        let scratch = Scratch::new("invalid");
        write(&scratch.0, "greenspotter.toml", "[size]\nceiling = 0\n");
        let (outcome, out, _) = summarize(&scratch.0);
        assert!(
            matches!(outcome, Err(Failure::CouldNotRun(_))),
            "{outcome:?}"
        );
        assert_eq!(out, "");
    }

    #[test]
    fn the_four_lines_with_a_growing_file() {
        let scratch = repository("four", CONFIG);
        git(&scratch.0, &["checkout", "-q", "-b", "work"]);
        write(&scratch.0, "src/grown.rs", &lines_of(40));
        write(&scratch.0, "src/second.rs", &lines_of(35));
        commit(&scratch.0);
        let (outcome, out, err) = summarize(&scratch.0);
        assert_eq!(outcome.unwrap(), 0);
        assert_eq!(err, "");
        assert_fits(&out);
        let shown: Vec<&str> = out.lines().collect();
        assert_eq!(shown.len(), 4, "{out}");
        assert_eq!(shown[0], "size (greenspotter.toml, ADR-0089):");
        assert_eq!(
            shown[1],
            "  files    3 over 10 (merge-base 1); largest: src/grown.rs 40, +2 more"
        );
        assert_eq!(
            shown[2],
            "  growing  src/grown.rs 40 lines, +40 in 30 d (holds-until: none), +1 more"
        );
        assert_eq!(
            shown[3],
            "  groups   2 of 30+ lines; largest: grown 40, second 35"
        );
    }

    #[test]
    fn a_waived_file_shows_its_date() {
        let scratch = repository("date", CONFIG);
        git(&scratch.0, &["checkout", "-q", "-b", "work"]);
        write(
            &scratch.0,
            "src/waived.rs",
            &format!("// holds-until: 2099-01-01 — one writer\n{}", lines_of(30)),
        );
        commit(&scratch.0);
        let (_, out, _) = summarize(&scratch.0);
        assert!(
            out.contains(
                "  growing  src/waived.rs 31 lines, +31 in 30 d (holds-until: 2099-01-01)\n"
            ),
            "{out}"
        );
    }

    #[test]
    fn empty_parts_are_left_out_not_printed_as_zero() {
        let scratch = repository(
            "empty",
            "[size]\nceiling = 10\ngrowth_lines = 200\ngroup_lines = 1000\npackage_root = \"src\"\n",
        );
        let (outcome, out, err) = summarize(&scratch.0);
        assert_eq!(outcome.unwrap(), 0);
        assert_eq!(err, "");
        assert_eq!(
            out,
            "size (greenspotter.toml, ADR-0089):\n  files    1 over 10 (merge-base 1); largest: src/old.rs 12\n"
        );
    }

    #[test]
    fn a_shallow_clone_leaves_out_growth_and_the_merge_base() {
        let source = repository("shallow-source", CONFIG);
        write(&source.0, "src/grown.rs", &lines_of(40));
        commit(&source.0);
        let clone = Scratch::new("shallow-clone");
        let url = format!("file://{}", source.0.display());
        git(&clone.0, &["clone", "-q", "--depth", "1", &url, "."]);
        let (outcome, out, err) = summarize(&clone.0);
        assert_eq!(outcome.unwrap(), 0);
        assert!(err.contains("shallow"), "{err}");
        assert_fits(&out);
        assert!(!out.contains("merge-base"), "{out}");
        assert!(!out.contains("growing"), "{out}");
        assert!(out.contains("  files    2 over 10; largest: "), "{out}");
    }

    #[test]
    fn long_paths_and_many_entries_stay_within_80_columns() {
        let scratch = repository("wide", CONFIG);
        git(&scratch.0, &["checkout", "-q", "-b", "work"]);
        let directory = "deeply/nested/directory/with/a/very/long/path/that/goes/on/and/on/and/on";
        for index in 0..30 {
            write(
                &scratch.0,
                &format!("src/{directory}/module_with_a_long_name_{index:02}.rs"),
                &lines_of(40 + index),
            );
        }
        commit(&scratch.0);
        let (outcome, out, _) = summarize(&scratch.0);
        assert_eq!(outcome.unwrap(), 0);
        assert_fits(&out);
        let shown: Vec<&str> = out.lines().collect();
        assert!(shown[1].contains('…') && shown[1].contains(", +"), "{out}");
        assert!(shown[2].starts_with("  growing  "), "{out}");
        assert!(
            shown[2].ends_with(" more") && shown[2].contains('…'),
            "{out}"
        );
    }

    #[test]
    fn cut_middle_keeps_both_ends_within_the_room() {
        assert_eq!(cut_middle("abcdef", 6), "abcdef");
        assert_eq!(cut_middle("abcdefgh", 5), "ab…gh");
        assert_eq!(cut_middle("äbcdefgh", 4), "äb…h");
        assert_eq!(cut_middle("abc", 0), "");
    }

    #[test]
    fn a_list_that_does_not_fit_ends_with_the_number_left_out() {
        let items: Vec<Item> = ["alpha", "beta", "gamma"]
            .iter()
            .map(|name| Item {
                name: name.to_string(),
                rest: " 10".to_string(),
            })
            .collect();
        assert_eq!(fit_items(&items, ", ", 100), "alpha 10, beta 10, gamma 10");
        assert_eq!(fit_items(&items, ", ", 20), "alpha 10, +2 more");
    }
}
