//! `greenspotter learn`: reports what reviewers' `fine` rulings say about each
//! pattern (ADR-0044 phase 3). It reads ruling records and writes nothing.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use crate::coverage::Failure;
use crate::ruling;

pub(crate) const USAGE: &str = "\
usage: greenspotter learn [--since <YYYY-MM-DD>] --from <file>...

Reads files of `greenspotter.ruling/1` records (docs/formats.md) and reports,
per pattern id, how many rulings were `violation` and how many `fine`, and the
`fine` clauses that recur. It involves no model and never writes anything: a
proposal is printed, not applied.

Records are keyed by (review, candidate); the last record for a key wins, in
file order and then in the order the files are given. `--since` drops records
whose `at` is earlier than that UTC date.

output, on stdout:
  <pattern_id>: violation <n>, fine <n>
    fine x<count>: <clause>            a clause recurring at least 5 times;
                                       spellings that differ only in
                                       surrounding quotes, a period inside
                                       or after them, or a trailing note
                                       are counted together, shown as the
                                       most frequent
  proposal: narrow <pattern_id> or clarify <rule> body
                                       a clause recurring at least 5 times
    ruled: tree <tree> candidate <id>  each ruling behind that clause, in
                                       (tree, candidate) order: the ruled
                                       lines to draw a fixture from
  retire candidate: <rule> (<fine> of <total> rulings fine, <percent>%)
                                       a rule with at least 50 rulings of
                                       which more than 90% are `fine`

flags:
  --from <file>...   ruling-record files (repeatable; every following
                     non-flag word is one more file)
  --since <date>     only records at or after this date (also --since=<date>)
  -h, --help         this text

A ruling whose clause contradicts its verdict is set aside and left out of every
count: a `violation` whose clause opens `none` or `no. fine`, a `fine`
whose clause opens `unruled` or `I did not read`. When any was set aside, one
line on stderr says how many of each.

exit status:
  0  the report was printed
  2  usage error
  3  a file cannot be read or holds an invalid record (nothing is printed)
";

const RECURRING_CLAUSE_COUNT: usize = 5;
const RETIRE_MIN_RULINGS: usize = 50;
const RETIRE_FINE_PERCENT_ABOVE: usize = 90;
const DATE_LENGTH: usize = 10;

struct Options {
    since: Option<String>,
    files: Vec<String>,
}

struct Ruling {
    tree: String,
    candidate: String,
    rule: String,
    pattern_id: String,
    fine: bool,
    clause: String,
}

pub(crate) fn run(args: &[String]) -> Result<String, Failure> {
    let options = parse_options(args)?;
    let mut texts = Vec::new();
    for path in &options.files {
        let (text, skipped) = ruling::read_skipping_old(path)?
            .map_err(|problem| Failure::CouldNotRun(format!("{path}: {problem}")))?;
        if skipped > 0 {
            eprintln!("greenspotter learn: {path}: skipped {skipped} row(s) written under the old format name, kept as history");
        }
        texts.push(text);
    }
    let (rulings, set_aside) = split_misread(latest_rulings(&texts, options.since.as_deref()));
    if let Some(note) = set_aside.note() {
        eprintln!("{note}");
    }
    Ok(report(&rulings))
}

/// How many rulings were set aside because the clause contradicts the verdict.
#[derive(Default)]
struct SetAside {
    violation: usize,
    fine: usize,
}

impl SetAside {
    fn note(&self) -> Option<String> {
        (self.violation + self.fine > 0).then(|| {
            format!(
                "greenspotter learn: set aside {} violation and {} fine ruling(s) whose clause contradicts the verdict",
                self.violation, self.fine
            )
        })
    }
}

/// The rulings that count, and what was set aside.
fn split_misread(rulings: Vec<Ruling>) -> (Vec<Ruling>, SetAside) {
    let (aside, kept): (Vec<Ruling>, Vec<Ruling>) =
        rulings.into_iter().partition(Ruling::is_misread);
    let fine = aside.iter().filter(|ruling| ruling.fine).count();
    let set_aside = SetAside {
        violation: aside.len() - fine,
        fine,
    };
    (kept, set_aside)
}

/// What follows `word` at the start of `text` when it is a whole word: the
/// end, or a character that is not alphanumeric.
fn after_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(word)?;
    match rest.chars().next() {
        Some(next) if next.is_alphanumeric() => None,
        _ => Some(rest),
    }
}

/// A `violation` whose clause says there is none (`none.`, `no; fine: ...`).
/// holds-until: the writers (greenbelay, greenpiste, amont-agent) keep these
/// openings; a new phrasing means this list is revisited.
fn violation_clause_says_fine(clause: &str) -> bool {
    let clause = clause.trim().to_lowercase();
    if let Some(rest) = after_word(&clause, "none") {
        return rest.is_empty() || rest.starts_with(['.', ';', ',', ':']);
    }
    after_word(&clause, "no")
        .and_then(|rest| rest.strip_prefix(['.', ';', ':']))
        .is_some_and(|rest| after_word(rest.trim_start(), "fine").is_some())
}

/// A `fine` whose clause says no rule was read (`unruled`, `I did not read`).
fn fine_clause_says_unruled(clause: &str) -> bool {
    let clause = clause.trim().to_lowercase();
    after_word(&clause, "unruled").is_some() || after_word(&clause, "i did not read").is_some()
}

impl Ruling {
    fn is_misread(&self) -> bool {
        if self.fine {
            fine_clause_says_unruled(&self.clause)
        } else {
            violation_clause_says_fine(&self.clause)
        }
    }
}

fn parse_options(args: &[String]) -> Result<Options, Failure> {
    let mut since = None;
    let mut files = Vec::new();
    let mut reading_files = false;
    let mut remaining = args.iter();
    while let Some(arg) = remaining.next() {
        let (flag, attached) = match arg.split_once('=') {
            Some((flag, attached_text)) if flag.starts_with("--") => (flag, Some(attached_text)),
            _ => (arg.as_str(), None),
        };
        match flag {
            "--since" => {
                let given = attached
                    .map(str::to_string)
                    .or_else(|| remaining.next().cloned())
                    .ok_or_else(|| Failure::Usage("`--since` needs a date".to_string()))?;
                if !is_date(&given) {
                    return Err(Failure::Usage(format!(
                        "`--since` is `{given}`, want a date as YYYY-MM-DD"
                    )));
                }
                since = Some(given);
                reading_files = false;
            }
            "--from" => {
                reading_files = true;
                if let Some(file) = attached {
                    files.push(file.to_string());
                }
            }
            _ if arg.starts_with('-') => {
                return Err(Failure::Usage(format!("unknown flag `{arg}`")))
            }
            _ if reading_files => files.push(arg.clone()),
            _ => return Err(Failure::Usage(format!("unexpected argument `{arg}`"))),
        }
    }
    if files.iter().any(String::is_empty) {
        return Err(Failure::Usage("`--from` needs a file".to_string()));
    }
    if files.is_empty() {
        return Err(Failure::Usage("`--from <file>...` is required".to_string()));
    }
    Ok(Options { since, files })
}

fn is_date(text: &str) -> bool {
    let shape = b"0000-00-00";
    let fits_shape = text.len() == DATE_LENGTH
        && text.bytes().zip(shape).all(|(found, want)| {
            if *want == b'0' {
                found.is_ascii_digit()
            } else {
                found == *want
            }
        });
    if !fits_shape {
        return false;
    }
    let number = |range: std::ops::Range<usize>| text[range].parse::<u32>().unwrap_or(u32::MAX);
    (1..=12).contains(&number(5..7)) && (1..=31).contains(&number(8..10))
}

/// The last record per (review, candidate), over texts already checked by
/// `ruling::read_checked`, in the order given; records before `since` are
/// dropped first.
fn latest_rulings(texts: &[String], since: Option<&str>) -> Vec<Ruling> {
    let mut by_key: BTreeMap<(String, String), Ruling> = BTreeMap::new();
    for line in texts.iter().flat_map(|text| text.lines()) {
        let Ok(serde_json::Value::Object(record)) = serde_json::from_str(line) else {
            continue;
        };
        let text_of = |field: &str| {
            record
                .get(field)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let at = text_of("at");
        if since.is_some_and(|date| at.get(..DATE_LENGTH).is_none_or(|day| day < date)) {
            continue;
        }
        by_key.insert(
            (text_of("review"), text_of("candidate")),
            Ruling {
                tree: text_of("tree"),
                candidate: text_of("candidate"),
                rule: text_of("rule"),
                pattern_id: text_of("pattern_id"),
                fine: text_of("ruling") == "fine",
                clause: text_of("clause"),
            },
        );
    }
    by_key.into_values().collect()
}

/// The (tree, candidate) of the rulings behind one spelling of a clause: the
/// ruled lines a narrower pattern's fixture is drawn from.
type Ruled = Vec<(String, String)>;

/// The spellings of one clause, each with the rulings that quoted it.
type Spellings = BTreeMap<String, Ruled>;

#[derive(Default)]
struct PatternTally {
    rule: String,
    violations: usize,
    fine: usize,
    /// Each `fine` clause by its key (`clause_key`), then by the spelling
    /// quoted, with the rulings that quoted that spelling.
    fine_clauses: BTreeMap<String, Spellings>,
}

/// One clause group: the spelling to show and every ruling behind the group.
struct ClauseGroup<'a> {
    shown: &'a str,
    ruled: Vec<&'a (String, String)>,
}

/// The key a `fine` clause is grouped by, so that one rule clause quoted with
/// or without a trailing period, its closing quote or a reviewer's note
/// counts once. A clause that opens with `"` keys as the quoted span, the
/// rest being the reviewer's note; any other clause drops trailing
/// parenthesised notes and punctuation. An empty key falls back to the
/// trimmed clause.
fn clause_key(clause: &str) -> String {
    let trimmed = clause.trim();
    let key = match quoted_span(trimmed) {
        Some(span) => trim_trailing_punctuation(span),
        None => strip_trailing_notes(trimmed),
    };
    if key.is_empty() {
        trimmed.to_string()
    } else {
        key.to_string()
    }
}

/// The text inside a leading `"…"` span, or `None` when the text does not
/// open with `"` or the span never closes. Inside the span a `"` after a
/// space or `(` and before a non-space opens an inner quote; any other `"`
/// closes the innermost one.
fn quoted_span(text: &str) -> Option<&str> {
    let inner = text.strip_prefix('"')?;
    let mut depth = 1usize;
    let mut previous = '"';
    let mut chars = inner.char_indices().peekable();
    while let Some((offset, current)) = chars.next() {
        if current == '"' {
            let next = chars.peek().map(|(_, following)| *following);
            let opens = (previous.is_whitespace() || previous == '(')
                && next.is_some_and(|following| !following.is_whitespace());
            if opens {
                depth += 1;
            } else {
                depth -= 1;
                if depth == 0 {
                    return Some(&inner[..offset]);
                }
            }
        }
        previous = current;
    }
    None
}

fn trim_trailing_punctuation(text: &str) -> &str {
    text.trim_end_matches(|found: char| found.is_whitespace() || ".,;:".contains(found))
}

/// Drops, until nothing changes, a balanced trailing `(…)` with text before
/// it, then trailing punctuation and spaces.
fn strip_trailing_notes(text: &str) -> &str {
    let mut rest = trim_trailing_punctuation(text);
    while let Some(before) = before_trailing_parenthesis(rest) {
        rest = trim_trailing_punctuation(before);
    }
    rest
}

/// The text before a balanced `(…)` that ends `text`, when some remains.
fn before_trailing_parenthesis(text: &str) -> Option<&str> {
    if !text.ends_with(')') {
        return None;
    }
    let mut depth = 0usize;
    for (offset, current) in text.char_indices().rev() {
        match current {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    let before = text[..offset].trim_end();
                    return (!before.is_empty()).then_some(before);
                }
            }
            _ => {}
        }
    }
    None
}

/// Each clause group of a tally with at least `RECURRING_CLAUSE_COUNT`
/// rulings, in key order.
fn recurring_groups(fine_clauses: &BTreeMap<String, Spellings>) -> Vec<ClauseGroup<'_>> {
    fine_clauses
        .values()
        .filter_map(|spellings| {
            let mut ruled: Vec<_> = spellings.values().flatten().collect();
            if ruled.len() < RECURRING_CLAUSE_COUNT {
                return None;
            }
            ruled.sort();
            Some(ClauseGroup {
                shown: most_frequent_spelling(spellings)?,
                ruled,
            })
        })
        .collect()
}

/// The spelling quoted most often; a tie goes to the one with the fewest
/// chars (the rule text rather than a long reviewer note), then to the one
/// that sorts first. `max_by_key` keeps the last maximum, so the reversed scan
/// keeps the first of what still ties.
/// `None` only for a clause with no spelling, which no tally holds.
fn most_frequent_spelling(spellings: &Spellings) -> Option<&str> {
    spellings
        .iter()
        .rev()
        .max_by_key(|(spelling, ruled)| (ruled.len(), Reverse(spelling.chars().count())))
        .map(|(spelling, _)| spelling.as_str())
}

fn report(rulings: &[Ruling]) -> String {
    let mut patterns: BTreeMap<&str, PatternTally> = BTreeMap::new();
    let mut rules: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for ruling in rulings {
        let tally = patterns.entry(&ruling.pattern_id).or_default();
        tally.rule.clone_from(&ruling.rule);
        let rule_tally = rules.entry(&ruling.rule).or_default();
        rule_tally.0 += 1;
        if ruling.fine {
            tally.fine += 1;
            rule_tally.1 += 1;
            tally
                .fine_clauses
                .entry(clause_key(&ruling.clause))
                .or_default()
                .entry(ruling.clause.clone())
                .or_default()
                .push((ruling.tree.clone(), ruling.candidate.clone()));
        } else {
            tally.violations += 1;
        }
    }
    let mut lines = Vec::new();
    for (pattern_id, tally) in &patterns {
        lines.push(format!(
            "{pattern_id}: violation {}, fine {}",
            tally.violations, tally.fine
        ));
        let recurring = recurring_groups(&tally.fine_clauses);
        for group in &recurring {
            lines.push(format!("  fine x{}: {}", group.ruled.len(), group.shown));
        }
        if !recurring.is_empty() {
            lines.push(format!(
                "proposal: narrow {pattern_id} or clarify {} body",
                tally.rule
            ));
            for (tree, candidate) in recurring
                .iter()
                .flat_map(|group| group.ruled.iter().copied())
            {
                lines.push(format!("  ruled: tree {tree} candidate {candidate}"));
            }
        }
    }
    for (rule, (total, fine)) in &rules {
        if *total >= RETIRE_MIN_RULINGS && fine * 100 > RETIRE_FINE_PERCENT_ABOVE * total {
            lines.push(format!(
                "retire candidate: {rule} ({fine} of {total} rulings fine, {}%)",
                fine * 100 / total
            ));
        }
    }
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn violation_openings_that_say_fine() {
        for (clause, misread) in [
            ("none", true),
            ("None. fine: \"x\"", true),
            ("none; fine", true),
            ("none, fine", true),
            ("no. fine: x", true),
            ("No; fine: x", true),
            ("no: fine", true),
            ("no, the retry loop never backs off", false),
            ("No. Callers ignore the error", false),
            ("no one checks the result", false),
            ("none of the callers check it", false),
            ("none-ish", false),
            ("nonexistent handler", false),
            ("", false),
        ] {
            assert_eq!(violation_clause_says_fine(clause), misread, "{clause}");
        }
    }

    #[test]
    fn fine_openings_that_say_unruled() {
        for (clause, misread) in [
            ("unruled. The rule body could not be read", true),
            ("Unruled", true),
            ("I did not read the rule", true),
            ("unruledness", false),
            ("none. fine", false),
            ("\"a clause\"", false),
        ] {
            assert_eq!(fine_clause_says_unruled(clause), misread, "{clause}");
        }
    }

    const SHORT_NAME: &str =
        "A very short name such as `i` is acceptable only in a tiny, conventional scope";

    #[test]
    fn a_quoted_clause_and_its_punctuated_and_noted_spellings_share_one_key() {
        for spelling in [
            format!("\"{SHORT_NAME}\""),
            format!("\"{SHORT_NAME}.\""),
            format!("\"{SHORT_NAME}\"."),
            format!("\"{SHORT_NAME}\" (`t *testing.T`)"),
            format!("\"{SHORT_NAME}.\" (`t *testing.T`)"),
            format!("\"{SHORT_NAME}\"; two-line file handle."),
            format!("\"{SHORT_NAME}\" — `t *testing.T`"),
            format!("  {SHORT_NAME}.  "),
        ] {
            assert_eq!(clause_key(&spelling), SHORT_NAME, "{spelling}");
        }
    }

    #[test]
    fn different_clauses_keep_different_keys() {
        assert_ne!(
            clause_key("\"acceptable only in a tiny, conventional scope\""),
            clause_key(&format!("\"{SHORT_NAME}\""))
        );
        assert_ne!(clause_key("a ... b"), clause_key("a … b"));
    }

    #[test]
    fn a_parenthesis_inside_the_quotes_is_rule_text() {
        let clause = "\"a closure over a collection (`xs.iter().map(|p| ...)`) is this exception\"";
        assert_eq!(
            clause_key(clause),
            "a closure over a collection (`xs.iter().map(|p| ...)`) is this exception"
        );
    }

    #[test]
    fn an_inner_quote_does_not_close_the_span() {
        assert_eq!(clause_key("\"a \"b\" c\" (note)"), "a \"b\" c");
        assert_eq!(
            clause_key("\"prompts, \"done\" messages, log lines — go to stderr\" (at :297)"),
            "prompts, \"done\" messages, log lines — go to stderr"
        );
    }

    #[test]
    fn an_unclosed_quote_falls_back_to_trailing_notes() {
        assert_eq!(clause_key("\"never closed (note)."), "\"never closed");
    }

    #[test]
    fn nested_notes_drop_whole_and_an_unbalanced_one_stays() {
        assert_eq!(clause_key("a (b (c))"), "a");
        assert_eq!(clause_key("a (b"), "a (b");
        assert_eq!(clause_key("a (b) (c)."), "a");
    }

    #[test]
    fn a_multibyte_note_is_dropped_without_a_byte_slice_panic() {
        assert_eq!(clause_key("\"é…\" — «note» (ü)"), "é…");
        assert_eq!(clause_key("ü… (é)"), "ü…");
    }

    #[test]
    fn an_empty_key_falls_back_to_the_trimmed_clause() {
        assert_eq!(clause_key(" (only a note) "), "(only a note)");
        assert_eq!(clause_key("\"\"."), "\"\".");
        assert_eq!(clause_key("."), ".");
        assert_eq!(clause_key(""), "");
    }

    fn spellings(counted: &[(&str, usize)]) -> Spellings {
        counted
            .iter()
            .map(|(spelling, count)| {
                (
                    (*spelling).to_string(),
                    vec![(String::new(), String::new()); *count],
                )
            })
            .collect()
    }

    #[test]
    fn a_tie_shows_the_shortest_spelling() {
        let tied = spellings(&[("a long note", 1), ("z", 1)]);
        assert_eq!(most_frequent_spelling(&tied), Some("z"));
        assert_eq!(most_frequent_spelling(&Spellings::new()), None);
    }

    #[test]
    fn equal_length_spellings_show_the_first_in_byte_order() {
        let tied = spellings(&[("b", 2), ("a", 2), ("c", 1)]);
        assert_eq!(most_frequent_spelling(&tied), Some("a"));
    }

    #[test]
    fn a_higher_count_beats_a_shorter_spelling() {
        let counted = spellings(&[("long spelling", 2), ("s", 1)]);
        assert_eq!(most_frequent_spelling(&counted), Some("long spelling"));
    }

    #[test]
    fn length_counts_chars_not_bytes() {
        // Both are 2 bytes: bytes would tie and pick "ab"; chars pick "é".
        let tied = spellings(&[("ab", 1), ("é", 1)]);
        assert_eq!(most_frequent_spelling(&tied), Some("é"));
    }

    #[test]
    fn a_report_shows_the_rule_text_of_a_tied_group() {
        // Byte order puts `"rule text"` first (a prefix of the note, and `"` < `r`),
        // so the old choice showed the quoted spelling; the shortest is the bare text.
        let note = "\"rule text\" (a long reviewer note about this one)";
        let rulings: Vec<Ruling> = [
            note,
            "\"rule text\"",
            "rule text",
            "rule text.",
            "rule text (n)",
        ]
        .iter()
        .enumerate()
        .map(|(n, clause)| Ruling {
            tree: format!("t{n}"),
            candidate: format!("c{n}"),
            rule: "r".to_string(),
            pattern_id: "r/p".to_string(),
            fine: true,
            clause: (*clause).to_string(),
        })
        .collect();
        let out = report(&rulings);
        assert!(out.contains("fine x5: rule text\n"), "{out}");
    }
}
