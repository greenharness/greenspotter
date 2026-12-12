//! `greenspotter learn` through the real binary, over fixture files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

struct Row<'a> {
    review: &'a str,
    candidate: &'a str,
    pattern_id: &'a str,
    rule: &'a str,
    ruling: &'a str,
    clause: &'a str,
    at: &'a str,
}

impl<'a> Row<'a> {
    fn new(review: &'a str, ruling: &'a str) -> Self {
        Row {
            review,
            candidate: ID,
            pattern_id: "r/p",
            rule: "r",
            ruling,
            clause: "c",
            at: "2026-10-26T12:00:00Z",
        }
    }

    fn line(&self) -> String {
        serde_json::json!({
            "format": "greenspotter.ruling/1", "review": self.review, "tool": "relais",
            "repo": "greenspotter", "tree": ID, "candidate": self.candidate,
            "rule": self.rule, "pattern_id": self.pattern_id, "pattern": "p",
            "ruling": self.ruling, "clause": self.clause, "at": self.at,
        })
        .to_string()
    }
}

fn candidate(index: usize) -> String {
    format!("{index:064x}")
}

fn fixture(name: &str, lines: &[String]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("greenspotter-learn-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join(name);
    std::fs::write(&path, lines.join("\n") + "\n").expect("write");
    path
}

fn learn(args: &[&str], files: &[&Path]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_greenspotter"));
    command.arg("learn").args(args);
    if !files.is_empty() {
        command.arg("--from").args(files);
    }
    command.output().expect("greenspotter runs")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn the_last_record_of_a_key_wins_in_a_file() {
    let file = fixture(
        "a.jsonl",
        &[
            Row::new("rv", "violation").line(),
            Row::new("rv", "fine").line(),
        ],
    );
    let out = learn(&[], &[&file]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout(&out), "r/p: violation 0, fine 1\n");
}

#[test]
fn the_second_file_wins_across_files() {
    let first = fixture("b1.jsonl", &[Row::new("rv", "fine").line()]);
    let second = fixture("b2.jsonl", &[Row::new("rv", "violation").line()]);
    let out = learn(&[], &[&first, &second]);
    assert_eq!(stdout(&out), "r/p: violation 1, fine 0\n");
    let reversed = learn(&[], &[&second, &first]);
    assert_eq!(stdout(&reversed), "r/p: violation 0, fine 1\n");
}

#[test]
fn since_drops_earlier_records() {
    let mut early = Row::new("early", "violation");
    early.at = "2026-10-24T23:59:59Z";
    let mut late = Row::new("late", "fine");
    late.at = "2026-10-25T00:00:00Z";
    let file = fixture("c.jsonl", &[early.line(), late.line()]);
    let out = learn(&["--since", "2026-10-25"], &[&file]);
    assert_eq!(stdout(&out), "r/p: violation 0, fine 1\n");
    let all = learn(&[], &[&file]);
    assert_eq!(stdout(&all), "r/p: violation 1, fine 1\n");
}

fn fines_with_clauses(name: &str, clauses: &[&str]) -> PathBuf {
    let lines: Vec<String> = clauses
        .iter()
        .enumerate()
        .map(|(n, clause)| {
            let id = candidate(n);
            let mut row = Row::new("rv", "fine");
            row.candidate = &id;
            row.clause = clause;
            row.line()
        })
        .collect();
    fixture(name, &lines)
}

/// The plan's behaviour 7 case: six `fine` rulings sharing one clause make
/// one proposal, followed by the six ruled lines to draw a fixture from.
#[test]
fn six_fines_sharing_a_clause_make_one_proposal_naming_the_ruled_lines() {
    let file = fines_with_clauses("d6.jsonl", &["same"; 6]);
    let out = learn(&[], &[&file]);
    let ruled: String = (0..6)
        .map(|index| format!("  ruled: tree {ID} candidate {}\n", candidate(index)))
        .collect();
    assert_eq!(
        stdout(&out),
        format!(
            "r/p: violation 0, fine 6\n  fine x6: same\nproposal: narrow r/p or clarify r body\n{ruled}"
        )
    );
    assert_eq!(stdout(&out).matches("proposal:").count(), 1);
}

#[test]
fn five_fines_sharing_a_clause_are_enough_and_four_are_not() {
    let file = fines_with_clauses("d5.jsonl", &["same"; 5]);
    assert!(stdout(&learn(&[], &[&file])).contains("proposal: narrow r/p or clarify r body\n"));
    let four = fines_with_clauses("d4.jsonl", &["same"; 4]);
    assert_eq!(stdout(&learn(&[], &[&four])), "r/p: violation 0, fine 4\n");
}

#[test]
fn five_different_clauses_make_no_proposal() {
    let file = fines_with_clauses("e.jsonl", &["a", "b", "c", "d", "e"]);
    assert_eq!(stdout(&learn(&[], &[&file])), "r/p: violation 0, fine 5\n");
}

/// The f04 case: one clause quoted with and without a period, a closing
/// quote and a note, across two files, is one group of their summed count,
/// shown as its most frequent spelling.
#[test]
fn spellings_of_one_clause_fold_into_one_group_shown_as_the_most_frequent() {
    let bare = "\"short names only in a tiny scope\"";
    let period_inside = "\"short names only in a tiny scope.\"";
    let period_after = "\"short names only in a tiny scope\".";
    let noted = "\"short names only in a tiny scope\" (`t *testing.T`)";
    let first: Vec<&str> = [[bare; 3].as_slice(), &[period_inside; 2]].concat();
    let second_clauses: Vec<&str> = [[period_after; 2].as_slice(), &[noted, "other"]].concat();
    let first_file = fines_with_clauses("fold1.jsonl", &first);
    let second_lines: Vec<String> = second_clauses
        .iter()
        .enumerate()
        .map(|(index, clause)| {
            let id = candidate(100 + index);
            let mut row = Row::new("rv2", "fine");
            row.candidate = &id;
            row.clause = clause;
            row.line()
        })
        .collect();
    let second_file = fixture("fold2.jsonl", &second_lines);
    let out = stdout(&learn(&[], &[&first_file, &second_file]));
    let fine_lines: Vec<&str> = out.lines().filter(|line| line.contains("fine x")).collect();
    assert_eq!(fine_lines, [format!("  fine x8: {bare}")], "{out}");
    assert_eq!(out.matches("proposal:").count(), 1, "{out}");
    let ruled: String = (0..5)
        .chain(100..103)
        .map(|index| format!("  ruled: tree {ID} candidate {}\n", candidate(index)))
        .collect();
    assert!(out.ends_with(&ruled), "{out}");
    assert!(out.starts_with("r/p: violation 0, fine 9\n"), "{out}");
}

#[test]
fn four_and_one_spellings_below_the_threshold_alone_reach_it_together() {
    let file = fines_with_clauses(
        "fold5.jsonl",
        &["same.", "same.", "same", "same", "\"same\""],
    );
    assert!(stdout(&learn(&[], &[&file])).contains("  fine x5: same\n"));
}

fn rulings_of_a_rule(name: &str, fine: usize, total: usize) -> PathBuf {
    let lines: Vec<String> = (0..total)
        .map(|n| {
            let id = candidate(n);
            let mut row = Row::new("rv", if n < fine { "fine" } else { "violation" });
            row.candidate = &id;
            row.clause = &id;
            row.line()
        })
        .collect();
    fixture(name, &lines)
}

#[test]
fn a_rule_over_ninety_percent_fine_is_a_retire_candidate() {
    let file = rulings_of_a_rule("f46.jsonl", 46, 50);
    let out = stdout(&learn(&[], &[&file]));
    assert!(
        out.lines()
            .any(|line| line == "retire candidate: r (46 of 50 rulings fine, 92%)"),
        "{out}"
    );
    let edge = rulings_of_a_rule("f45.jsonl", 45, 50);
    assert!(!stdout(&learn(&[], &[&edge])).contains("retire candidate"));
}

#[test]
fn a_malformed_line_exits_3_naming_file_and_line_with_no_report() {
    let bad_format = Row::new("rv", "fine")
        .line()
        .replace("ruling/1", "ruling/9");
    for (name, bad) in [
        ("g-blank.jsonl", String::new()),
        ("g-format.jsonl", bad_format),
    ] {
        let file = fixture(name, &[Row::new("rv", "fine").line(), bad]);
        let out = learn(&[], &[&file]);
        assert_eq!(out.status.code(), Some(3), "{name}");
        assert_eq!(stdout(&out), "", "{name}");
        let message = String::from_utf8_lossy(&out.stderr);
        assert!(
            message.contains(name) && message.contains("line 2:"),
            "{message}"
        );
    }
}

#[test]
fn missing_from_is_usage_and_a_missing_file_is_3() {
    let out = learn(&[], &[]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(stdout(&out), "");
    assert_eq!(learn(&["--bogus"], &[]).status.code(), Some(2));
    let file = fixture("h.jsonl", &[Row::new("rv", "fine").line()]);
    assert_eq!(
        learn(&["--since", "yesterday"], &[&file]).status.code(),
        Some(2)
    );
    let absent = file.with_file_name("does-not-exist.jsonl");
    assert_eq!(learn(&[], &[&absent]).status.code(), Some(3));
}

#[test]
fn learn_writes_nothing() {
    let file = fixture("i.jsonl", &[Row::new("rv", "fine").line()]);
    let before = std::fs::read(&file).expect("read");
    learn(&[], &[&file]);
    assert_eq!(std::fs::read(&file).expect("read"), before);
}

/// The old format name, in two pieces so the rename sed leaves it alone.
fn old_row(review: &str) -> String {
    Row::new(review, "violation")
        .line()
        .replace("greenspotter.ruling/1", concat!("adr", "-lint.ruling/1"))
}

#[test]
fn a_ledger_of_old_and_new_rows_learns_from_the_new_ones_and_counts_the_old() {
    let file = fixture(
        "mixed.jsonl",
        &[
            old_row("old-1"),
            old_row("old-2"),
            Row::new("rv", "fine").line(),
        ],
    );
    let out = learn(&[], &[&file]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(stdout(&out), "r/p: violation 0, fine 1\n");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.contains("skipped 2 row(s)"), "{stderr}");
}

#[test]
fn producer_shaped_records_of_both_tools_are_read_and_old_rows_are_refused_by_check() {
    let both = fixture(
        "tools.jsonl",
        &[
            Row::new("a", "fine")
                .line()
                .replace("\"relais\"", "\"greenbelay\""),
            Row::new("b", "violation").line(),
        ],
    );
    let out = learn(&[], &[&both]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let checked = Command::new(env!("CARGO_BIN_EXE_greenspotter"))
        .args(["ruling-record", "--check"])
        .arg(&both)
        .output()
        .expect("greenspotter runs");
    assert_eq!(checked.status.code(), Some(0), "{checked:?}");
    let old = fixture("old.jsonl", &[old_row("x")]);
    let refused = Command::new(env!("CARGO_BIN_EXE_greenspotter"))
        .args(["ruling-record", "--check"])
        .arg(&old)
        .output()
        .expect("greenspotter runs");
    assert_ne!(refused.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(stderr.contains("line 1: unknown format token"), "{stderr}");
}

#[test]
fn a_bad_row_after_old_rows_is_reported_at_its_line_in_the_file() {
    let file = fixture(
        "badline.jsonl",
        &[old_row("old-1"), "{not json".to_string()],
    );
    let out = learn(&[], &[&file]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("line 2:"), "{stderr}");
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn misread_rulings_are_set_aside_and_counted_on_stderr() {
    let mut none_fine = Row::new("a", "violation");
    none_fine.clause = "none. fine: \"x\"";
    let mut unruled = Row::new("b", "fine");
    unruled.clause = "unruled. The rule body could not be read";
    let mut real = Row::new("c", "violation");
    real.clause = "No, the retry loop never backs off";
    let mut quoted = Row::new("d", "fine");
    quoted.clause = "\"a rule clause\"";
    let file = fixture(
        "misread.jsonl",
        &[none_fine.line(), unruled.line(), real.line(), quoted.line()],
    );
    let out = learn(&[], &[&file]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout(&out), "r/p: violation 1, fine 1\n");
    assert_eq!(
        stderr(&out),
        "greenspotter learn: set aside 1 violation and 1 fine ruling(s) whose clause contradicts the verdict\n"
    );
}

#[test]
fn a_misread_latest_record_hides_an_earlier_valid_one() {
    let valid = Row::new("rv", "fine");
    let mut misread = Row::new("rv", "violation");
    misread.clause = "none. fine";
    let file = fixture("superseded.jsonl", &[valid.line(), misread.line()]);
    let out = learn(&[], &[&file]);
    assert_eq!(stdout(&out), "");
    assert_eq!(out.status.code(), Some(0));
    assert!(stderr(&out).contains("set aside 1 violation and 0 fine"));
}

#[test]
fn nothing_is_said_when_nothing_is_set_aside() {
    let file = fixture("clean.jsonl", &[Row::new("rv", "fine").line()]);
    let out = learn(&[], &[&file]);
    assert_eq!(stdout(&out), "r/p: violation 0, fine 1\n");
    assert_eq!(stderr(&out), "");
}
