//! The function-length signal of ADR-0089: a function with more non-blank
//! lines than `function_lines` is a finding unless a dated `holds-until:`
//! waiver sits above it. Functions are found by ast-grep (t01's rules) over
//! files written, byte for byte, to a temporary directory from the git
//! index (`--staged`) or from a committed tree (`count --tree`).

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use greenspotter::config::SizeConfig;

use crate::check::FILES_PER_RUN;
use crate::coverage::Failure;
use crate::process;

use super::classify::{self, Kind, Language};
use super::growth::{self, Date, Standing};
use super::tree::{self, Candidate, Source};

const AST_GREP_VERSION: &str = include_str!("../../AST_GREP_VERSION");
const RULE_HEADER: &str = "id: f\nseverity: hint\nmessage: f\n";
const RUST_RULE: &str = "language: rust\nrule:\n  kind: function_item\n";
const GO_RULE: &str = "language: go\nrule:\n  any:\n    - kind: function_declaration\n    - kind: method_declaration\n";
const PYTHON_RULE: &str = "language: python\nrule:\n  kind: function_definition\n";
const TYPESCRIPT_GRAMMAR: &str = "typescript";
const TSX_GRAMMAR: &str = "tsx";

fn typescript_rule(grammar: &str) -> String {
    format!(
        "language: {grammar}\nrule:\n  any:\n    - kind: function_declaration\n    - kind: method_definition\n    - kind: arrow_function\n      inside:\n        kind: variable_declarator\n"
    )
}

fn git_failure(cause: process::Failure) -> Failure {
    Failure::CouldNotRun(cause.into_message())
}

/// Whether the ast-grep program can be run: `Ok(false)` when it does not
/// exist; a wrong version, a timeout or any other failure is cannot-run.
fn probe(program: &str, root: &Path) -> Result<bool, Failure> {
    let expected = format!("ast-grep {}", AST_GREP_VERSION.trim());
    match process::run(program, &["--version"], root, process::DEADLINE) {
        Ok(printed) if printed.trim() == expected => Ok(true),
        Ok(printed) => Err(Failure::CouldNotRun(format!(
            "`{program} --version` printed `{}`, expected `{expected}`; install ast-grep {} with `brew install ast-grep`",
            printed.trim(),
            AST_GREP_VERSION.trim()
        ))),
        Err(process::Failure::Missing(_)) => Ok(false),
        Err(other) => Err(Failure::CouldNotRun(other.into_message())),
    }
}

fn missing_diagnostic(skipped: &str) -> String {
    format!(
        "greenspotter size: {skipped}: ast-grep is not installed; fix: install ast-grep {} with `brew install ast-grep`",
        AST_GREP_VERSION.trim()
    )
}

fn write_line(err: &mut impl Write, line: &str) -> Result<(), Failure> {
    writeln!(err, "{line}")
        .map_err(|cause| Failure::CouldNotRun(format!("cannot write to stderr: {cause}")))
}

/// A temporary directory removed when dropped.
struct TempTree(PathBuf);

static TEMP_TREES: AtomicUsize = AtomicUsize::new(0);

impl TempTree {
    fn create() -> Result<TempTree, Failure> {
        let directory = std::env::temp_dir().join(format!(
            "greenspotter-size-functions-{}-{}",
            std::process::id(),
            TEMP_TREES.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&directory).map_err(|cause| {
            Failure::CouldNotRun(format!("cannot create {}: {cause}", directory.display()))
        })?;
        Ok(TempTree(directory))
    }
}

impl Drop for TempTree {
    fn drop(&mut self) {
        // Best-effort cleanup of a temporary directory.
        std::fs::remove_dir_all(&self.0).unwrap_or(());
    }
}

/// A function ast-grep found, measured.
#[derive(Debug, PartialEq, Eq)]
struct Function {
    source: usize,
    /// 1-based line the function starts on.
    start: usize,
    /// Non-blank lines from the start line to the end line.
    length: usize,
}

fn rules_for(path: &str, language: Language) -> Option<String> {
    let rule = |body: &str| format!("{RULE_HEADER}{body}");
    match language {
        Language::Rust => Some(rule(RUST_RULE)),
        Language::Go => Some(rule(GO_RULE)),
        Language::Python => Some(rule(PYTHON_RULE)),
        Language::TypeScript if path.ends_with(".tsx") => Some(rule(&typescript_rule(TSX_GRAMMAR))),
        Language::TypeScript if path.ends_with(".ts") => {
            Some(rule(&typescript_rule(TYPESCRIPT_GRAMMAR)))
        }
        Language::TypeScript => None,
    }
}

/// The `(start, end)` lines, 0-based, of each match in `ast-grep`'s
/// `--json=stream` output.
fn parse_ranges(printed: &str) -> Result<Vec<(String, usize, usize)>, Failure> {
    let broken = |what: &str| Failure::CouldNotRun(format!("ast-grep printed JSON without {what}"));
    let mut found = Vec::new();
    for line in printed.lines().filter(|line| !line.trim().is_empty()) {
        let document: serde_json::Value = serde_json::from_str(line)
            .map_err(|cause| Failure::CouldNotRun(format!("ast-grep printed no JSON: {cause}")))?;
        let file = document
            .get("file")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| broken("`file`"))?;
        let line_of = |edge: &str| {
            document
                .get("range")
                .and_then(|range| range.get(edge))
                .and_then(|edge| edge.get("line"))
                .and_then(serde_json::Value::as_u64)
                .map(|line| line as usize)
        };
        let start = line_of("start").ok_or_else(|| broken("`range.start.line`"))?;
        let end = line_of("end").ok_or_else(|| broken("`range.end.line`"))?;
        found.push((crate::check::normalize_path(file), start, end));
    }
    Ok(found)
}

/// Writes the sources under their relative paths and measures their
/// functions with ast-grep.
fn measure(program: &str, sources: &[Source]) -> Result<Vec<Function>, Failure> {
    let tree = TempTree::create()?;
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (index, source) in sources.iter().enumerate() {
        let Some(rule) = rules_for(&source.path, source.language) else {
            continue;
        };
        let target = tree.0.join(&source.path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|cause| {
                Failure::CouldNotRun(format!("cannot create {}: {cause}", parent.display()))
            })?;
        }
        std::fs::write(&target, &source.bytes).map_err(|cause| {
            Failure::CouldNotRun(format!("cannot write {}: {cause}", target.display()))
        })?;
        match groups.iter_mut().find(|(known, _)| *known == rule) {
            Some((_, members)) => members.push(index),
            None => groups.push((rule, vec![index])),
        }
    }
    let by_path: std::collections::BTreeMap<&str, usize> = sources
        .iter()
        .enumerate()
        .map(|(index, source)| (source.path.as_str(), index))
        .collect();
    let mut functions = Vec::new();
    for (rule, members) in &groups {
        for chunk in members.chunks(FILES_PER_RUN) {
            let mut args = vec![
                "scan",
                "--inline-rules",
                rule.as_str(),
                "--json=stream",
                "--",
            ];
            args.extend(chunk.iter().map(|index| sources[*index].path.as_str()));
            let printed =
                process::run(program, &args, &tree.0, process::DEADLINE).map_err(git_failure)?;
            for (file, start, end) in parse_ranges(&printed)? {
                let Some(index) = by_path.get(file.as_str()).copied() else {
                    return Err(Failure::CouldNotRun(format!(
                        "ast-grep reported a file it was not given: {file}"
                    )));
                };
                if let Some(function) = measured(&sources[index], index, start, end) {
                    functions.push(function);
                }
            }
        }
    }
    functions.sort_by(|left, right| {
        sources[left.source]
            .path
            .cmp(&sources[right.source].path)
            .then(left.start.cmp(&right.start))
    });
    Ok(functions)
}

fn measured(source: &Source, index: usize, start: usize, end: usize) -> Option<Function> {
    let text = String::from_utf8_lossy(&source.bytes);
    let lines: Vec<&str> = text.lines().collect();
    if source.language == Language::Rust && start >= classify::rust_cut(&lines) {
        return None;
    }
    let length = lines
        .get(start..=end.min(lines.len().saturating_sub(1)))
        .unwrap_or(&[])
        .iter()
        .filter(|line| !line.trim().is_empty())
        .count();
    Some(Function {
        source: index,
        start: start + 1,
        length,
    })
}

/// The staged production files, from the index, never the working tree.
fn staged_sources(root: &Path) -> Result<Vec<Source>, Failure> {
    let listing = process::run_bytes(
        "git",
        &[
            "diff",
            "--cached",
            "--name-only",
            "-z",
            "--diff-filter=ACMR",
        ],
        root,
        process::DEADLINE,
    )
    .map_err(git_failure)?;
    let selected: BTreeSet<String> = listing
        .split(|byte| *byte == 0)
        .filter_map(|raw| std::str::from_utf8(raw).ok())
        .filter(|path| counted(path).is_some())
        .map(str::to_string)
        .collect();
    if selected.is_empty() {
        return Ok(Vec::new());
    }
    let entries = process::run_bytes(
        "git",
        &["ls-files", "--stage", "-z"],
        root,
        process::DEADLINE,
    )
    .map_err(git_failure)?;
    let mut candidates = Vec::new();
    for record in entries.split(|byte| *byte == 0) {
        let Some(tab) = record.iter().position(|byte| *byte == b'\t') else {
            continue;
        };
        let (Ok(meta), Ok(path)) = (
            std::str::from_utf8(&record[..tab]),
            std::str::from_utf8(&record[tab + 1..]),
        ) else {
            continue;
        };
        let mut fields = meta.split(' ');
        let (Some(mode), Some(object), Some(stage)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let Some(language) = counted(path) else {
            continue;
        };
        if stage != "0" {
            return Err(Failure::CouldNotRun(format!(
                "{path} is unmerged (stage {stage}); resolve the merge first"
            )));
        }
        if selected.contains(path) && (mode == "100644" || mode == "100755") {
            candidates.push(Candidate {
                path: path.to_string(),
                language,
                object: object.to_string(),
            });
        }
    }
    tree::sources_of(root, candidates)
}

/// The language of a path that the size signals count: source of a counted
/// language that its path does not exclude.
fn counted(path: &str) -> Option<Language> {
    let language = classify::language_of(path)?;
    (classify::classify_path(path, language) == Kind::Production).then_some(language)
}

/// The first line above a function that is not an attribute, a decorator or
/// a doc comment, as a 0-based index; none when nothing else is above it.
fn waiver_index(lines: &[&str], start: usize) -> Option<usize> {
    let mut index = start.checked_sub(1)?;
    loop {
        let line = lines.get(index)?.trim_start();
        if line.starts_with("#[") || line.starts_with('@') || line.starts_with("///") {
            index = index.checked_sub(1)?;
            continue;
        }
        if line.ends_with("*/") {
            let opener = (0..=index)
                .rev()
                .find(|candidate| lines[*candidate].trim_start().starts_with("/*"));
            if let Some(opener) = opener {
                if lines[opener].trim_start().starts_with("/**") {
                    index = opener.checked_sub(1)?;
                    continue;
                }
            }
        }
        return Some(index);
    }
}

fn describe(
    sources: &[Source],
    function: &Function,
    limit: usize,
    today: Date,
    text: &mut String,
) -> bool {
    let source = &sources[function.source];
    let path = &source.path;
    let decoded = String::from_utf8_lossy(&source.bytes);
    let lines: Vec<&str> = decoded.lines().collect();
    let above = waiver_index(&lines, function.start - 1);
    let line = above.map_or(1, |index| index + 1);
    let waiver = above.and_then(|index| growth::parse_waiver(lines[index], index + 1));
    let standing = match waiver {
        Some(waiver) => growth::standing(&[waiver], today),
        None => Standing::Unwaived,
    };
    match standing {
        Standing::Waived => return false,
        Standing::Unwaived => text.push_str(&format!(
            "{path}:{} function {} lines (limit {limit})\n",
            function.start, function.length
        )),
        Standing::Expired(date, _) => text.push_str(&format!(
            "{path}:{line} waiver expired {}\n",
            date.display()
        )),
        Standing::NoReason(_) => text.push_str(&format!("{path}:{line} waiver has no reason\n")),
    }
    text.push_str(&growth::hint(path, line));
    true
}

/// Prints the function-length findings of the staged files and returns
/// their number. A missing ast-grep skips with one line on `err`.
pub(super) fn check_staged(
    size: &SizeConfig,
    root: &Path,
    program: &str,
    now: u64,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<usize, Failure> {
    let sources = staged_sources(root)?;
    if sources.is_empty() {
        return Ok(0);
    }
    if !probe(program, root)? {
        write_line(err, &missing_diagnostic("skipped function length"))?;
        return Ok(0);
    }
    let today = Date::from_unix(now);
    let mut text = String::new();
    let mut findings = 0;
    for function in measure(program, &sources)? {
        if function.length > size.function_lines
            && describe(&sources, &function, size.function_lines, today, &mut text)
        {
            findings += 1;
        }
    }
    out.write_all(text.as_bytes())
        .map_err(|cause| Failure::CouldNotRun(format!("cannot write to stdout: {cause}")))?;
    Ok(findings)
}

/// The number of functions longer than `function_lines` in the production
/// files of `revision`; none, with one line on `err`, when ast-grep is
/// missing.
pub(super) fn count_tree(
    size: &SizeConfig,
    root: &Path,
    program: &str,
    revision: &str,
    err: &mut impl Write,
) -> Result<Option<usize>, Failure> {
    let sources = tree::production_sources(root, revision)?;
    if sources.is_empty() {
        return Ok(Some(0));
    }
    if !probe(program, root)? {
        write_line(
            err,
            &missing_diagnostic("omitted the function-length count"),
        )?;
        return Ok(None);
    }
    let over = measure(program, &sources)?
        .iter()
        .filter(|function| function.length > size.function_lines)
        .count();
    Ok(Some(over))
}
