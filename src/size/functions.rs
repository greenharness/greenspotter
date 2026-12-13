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
use super::{write_all, write_line};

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

fn run_failure(cause: process::Failure) -> Failure {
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

/// The directory under the git directory that holds the temporary trees of
/// staged blobs; a run interrupted before its cleanup leaves a tree there,
/// removed at the start of the next run.
const SCRATCH_DIRECTORY: &str = "greenspotter-size";

/// A temporary directory removed when dropped.
struct TempTree(PathBuf);

static TEMP_TREES: AtomicUsize = AtomicUsize::new(0);

impl TempTree {
    fn create(root: &Path) -> Result<TempTree, Failure> {
        let git_directory = process::run(
            "git",
            &["rev-parse", "--absolute-git-dir"],
            root,
            process::DEADLINE,
        )
        .map_err(run_failure)?;
        let scratch = PathBuf::from(git_directory.trim_end_matches('\n')).join(SCRATCH_DIRECTORY);
        // holds-until: two size runs at once in one repository — a lock beside the directory after
        match std::fs::remove_dir_all(&scratch) {
            Ok(()) => {}
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {}
            Err(cause) => {
                return Err(Failure::CouldNotRun(format!(
                    "cannot remove {}: {cause}",
                    scratch.display()
                )))
            }
        }
        let directory = scratch.join(format!(
            "{}-{}",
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
        std::fs::remove_dir_all(&self.0).unwrap_or(()); // best-effort cleanup; the next run removes a leftover
        if let Some(scratch) = self.0.parent() {
            std::fs::remove_dir(scratch).unwrap_or(()); // stays when another tree is still there
        }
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
                .and_then(|line| usize::try_from(line).ok())
        };
        let start = line_of("start").ok_or_else(|| broken("`range.start.line`"))?;
        let end = line_of("end").ok_or_else(|| broken("`range.end.line`"))?;
        found.push((crate::check::normalize_path(file), start, end));
    }
    Ok(found)
}

/// Writes the sources under their relative paths and measures their
/// functions with ast-grep.
fn measure(root: &Path, program: &str, sources: &[Source]) -> Result<Vec<Function>, Failure> {
    let tree = TempTree::create(root)?;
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
                process::run(program, &args, &tree.0, process::DEADLINE).map_err(run_failure)?;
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
fn staged_sources(root: &Path, err: &mut impl Write) -> Result<Vec<Source>, Failure> {
    let listing = process::run_bytes(
        "git",
        &[
            "diff",
            "--cached",
            "--name-only",
            "-z",
            "--diff-filter=ACMRU",
        ],
        root,
        process::DEADLINE,
    )
    .map_err(run_failure)?;
    let selected: BTreeSet<String> = tree::utf8_paths(&listing, err)?
        .into_iter()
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
    .map_err(run_failure)?;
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
        if !selected.contains(path) {
            continue;
        }
        if stage != "0" {
            return Err(Failure::CouldNotRun(format!(
                "{path} is unmerged (stage {stage}); resolve the merge first"
            )));
        }
        if mode == "100644" || mode == "100755" {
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

/// The finding text of a function over the limit, or none when a current
/// waiver holds it.
fn describe(sources: &[Source], function: &Function, limit: usize, today: Date) -> Option<String> {
    let source = &sources[function.source];
    let path = &source.path;
    let decoded = String::from_utf8_lossy(&source.bytes);
    let lines: Vec<&str> = decoded.lines().collect();
    let above = waiver_index(&lines, function.start - 1);
    let waiver_line = above.map_or(1, |index| index + 1);
    let waiver = above.and_then(|index| growth::parse_waiver(lines[index], index + 1));
    let standing = match waiver {
        Some(waiver) => growth::standing(&[waiver], today),
        None => Standing::Unwaived,
    };
    let (head, hint_line) = match standing {
        Standing::Waived => return None,
        Standing::Unwaived => (
            format!(
                "{path}:{} function {} lines (limit {limit})\n",
                function.start, function.length
            ),
            // The comment goes directly above the attributes, decorators and
            // docs: the line after the one waiver_index found.
            above.map_or(1, |index| index + 2),
        ),
        Standing::Expired(date, _) => (
            format!("{path}:{waiver_line} waiver expired {}\n", date.display()),
            waiver_line,
        ),
        Standing::NoReason(_) => (
            format!("{path}:{waiver_line} waiver has no reason\n"),
            waiver_line,
        ),
    };
    Some(format!("{head}{}", growth::hint(path, hint_line)))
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
    let sources = staged_sources(root, err)?;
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
    for function in measure(root, program, &sources)? {
        if function.length <= size.function_lines {
            continue;
        }
        if let Some(finding) = describe(&sources, &function, size.function_lines, today) {
            text.push_str(&finding);
            findings += 1;
        }
    }
    write_all(out, &text)?;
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
    let over = measure(root, program, &sources)?
        .iter()
        .filter(|function| function.length > size.function_lines)
        .count();
    Ok(Some(over))
}

#[cfg(test)]
mod tests {
    use super::super::{execute_with, parse_options, ClosedPipe};
    use super::*;
    use std::process::Command;

    const NOW: u64 = 1_800_000_000;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!(
                "greenspotter-functions-{name}-{}",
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

    fn ast_grep_runs() -> bool {
        let runs = Command::new("ast-grep")
            .arg("--version")
            .output()
            .is_ok_and(|printed| printed.status.success());
        if !runs {
            eprintln!("skipped: `ast-grep --version` cannot run on this machine");
        }
        runs
    }

    fn git_command(dir: &Path, args: &[&str]) -> Command {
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
            .env("GIT_AUTHOR_DATE", "2020-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z")
            .current_dir(dir);
        command
    }

    fn git(dir: &Path, args: &[&str]) {
        let status = git_command(dir, args).status().unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn write(dir: &Path, path: &str, text: &str) {
        let target = dir.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, text).unwrap();
    }

    fn stage(dir: &Path, path: &str, text: &str) {
        write(dir, path, text);
        git(dir, &["add", path]);
    }

    fn repository(name: &str) -> Scratch {
        let scratch = Scratch::new(name);
        git(&scratch.0, &["init", "-q", "-b", "trunk"]);
        scratch
    }

    fn size(function_lines: usize) -> SizeConfig {
        SizeConfig {
            ceiling: 1000,
            growth_lines: 200,
            growth_days: 30,
            function_lines,
            group_lines: 1000,
            shell_dir_lines: 800,
            package_root: None,
        }
    }

    fn check_with(
        dir: &Path,
        function_lines: usize,
        program: &str,
    ) -> (Result<usize, Failure>, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let outcome = check_staged(&size(function_lines), dir, program, NOW, &mut out, &mut err);
        (
            outcome,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn check(dir: &Path, function_lines: usize) -> (Result<usize, Failure>, String) {
        let (outcome, out, err) = check_with(dir, function_lines, "ast-grep");
        assert_eq!(err, "");
        (outcome, out)
    }

    fn headings(out: &str) -> Vec<&str> {
        out.lines().filter(|line| !line.starts_with("  ")).collect()
    }

    fn body(count: usize) -> String {
        "    one();\n".repeat(count)
    }

    #[test]
    fn declarations_methods_and_assigned_arrows_are_counted_but_a_wrapped_arrow_is_not() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = repository("kinds");
        let text = format!(
            "function declared() {{\n{b}}}\nclass Holder {{\n  method() {{\n{b}  }}\n}}\nconst arrow = () => {{\n{b}}};\nconst wrapped = memo(() => {{\n{b}}});\n",
            b = body(3)
        );
        stage(&scratch.0, "src/a.ts", &text);
        let (outcome, out) = check(&scratch.0, 3);
        assert_eq!(outcome.unwrap(), 3);
        assert_eq!(
            headings(&out),
            [
                "src/a.ts:1 function 5 lines (limit 3)",
                "src/a.ts:7 function 5 lines (limit 3)",
                "src/a.ts:13 function 5 lines (limit 3)",
            ]
        );
    }

    #[test]
    fn a_tsx_file_with_jsx_parses() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = repository("tsx");
        stage(
            &scratch.0,
            "src/view.tsx",
            "export function View() {\n  return (\n    <div>\n      <span>a</span>\n    </div>\n  );\n}\n",
        );
        let (outcome, out) = check(&scratch.0, 3);
        assert_eq!(outcome.unwrap(), 1);
        assert_eq!(
            headings(&out),
            ["src/view.tsx:1 function 7 lines (limit 3)"]
        );
    }

    #[test]
    fn a_rust_function_after_the_inline_test_module_is_skipped() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = repository("rust-tests");
        let text = format!(
            "fn long() {{\n{b}}}\n#[cfg(test)]\nmod tests {{\n    fn helper() {{\n{b}    }}\n}}\n",
            b = body(5)
        );
        stage(&scratch.0, "src/engine.rs", &text);
        let (outcome, out) = check(&scratch.0, 3);
        assert_eq!(outcome.unwrap(), 1);
        assert_eq!(
            headings(&out),
            ["src/engine.rs:1 function 7 lines (limit 3)"]
        );
    }

    #[test]
    fn a_function_at_exactly_the_limit_is_not_a_finding_and_one_over_is() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = repository("limit");
        let text = format!(
            "fn at_limit() {{\n{}}}\n\nfn over() {{\n{}}}\n",
            body(3),
            body(4)
        );
        stage(&scratch.0, "src/engine.rs", &text);
        let (outcome, out) = check(&scratch.0, 5);
        assert_eq!(outcome.unwrap(), 1);
        assert_eq!(
            headings(&out),
            ["src/engine.rs:7 function 6 lines (limit 5)"]
        );
        assert!(out.contains("  waive: add `// holds-until:"), "{out}");
    }

    #[test]
    fn a_future_waiver_above_a_decorator_or_an_export_const_suppresses_the_finding() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = repository("waived");
        stage(
            &scratch.0,
            "src/a.py",
            "# holds-until: 2099-01-01 — wrapped\n@decorator\ndef kept():\n    one()\n    two()\n    three()\n\n\ndef other():\n    one()\n    two()\n    three()\n",
        );
        stage(
            &scratch.0,
            "src/a.ts",
            &format!(
                "// holds-until: 2099-01-01 — wrapped\nexport const kept = () => {{\n{b}}};\n\nexport const other = () => {{\n{b}}};\n",
                b = body(3)
            ),
        );
        let (outcome, out) = check(&scratch.0, 3);
        assert_eq!(outcome.unwrap(), 2);
        assert_eq!(
            headings(&out),
            [
                "src/a.py:9 function 4 lines (limit 3)",
                "src/a.ts:8 function 5 lines (limit 3)",
            ]
        );
    }

    #[test]
    fn an_expired_waiver_names_its_own_line() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = repository("expired");
        stage(
            &scratch.0,
            "src/engine.rs",
            &format!(
                "// holds-until: 2020-01-01 — old\n#[inline]\nfn big() {{\n{}}}\n",
                body(3)
            ),
        );
        let (outcome, out) = check(&scratch.0, 3);
        assert_eq!(outcome.unwrap(), 1);
        assert_eq!(
            headings(&out),
            ["src/engine.rs:1 waiver expired 2020-01-01"]
        );
        assert!(out.contains("on line 1\n"), "{out}");
    }

    #[test]
    fn pasting_the_hint_as_written_suppresses_the_finding() {
        if !ast_grep_runs() {
            return;
        }
        let big = format!("fn big() {{\n{}}}\n", body(3));
        let cases = [
            (format!("fn small() {{}}\n#[inline]\n{big}"), 2),
            (format!("fn small() {{}}\n\n/// docs\n#[inline]\n{big}"), 3),
            (format!("#[inline]\n{big}"), 1),
            (big.clone(), 1),
        ];
        for (index, (text, expected_line)) in cases.iter().enumerate() {
            let scratch = repository(&format!("hint-{index}"));
            stage(&scratch.0, "src/engine.rs", text);
            let (outcome, out) = check(&scratch.0, 3);
            assert_eq!(outcome.unwrap(), 1, "{text}");
            let hint = out.lines().nth(1).unwrap();
            let line: usize = hint
                .rsplit("on line ")
                .next()
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            assert_eq!(line, *expected_line, "{hint}");
            let comment = hint
                .split('`')
                .nth(1)
                .unwrap()
                .replace("YYYY-MM-DD", "2099-12-31")
                .replace("<reason>", "because");
            let mut pasted: Vec<&str> = text.lines().collect();
            pasted.insert(line - 1, &comment);
            stage(
                &scratch.0,
                "src/engine.rs",
                &format!("{}\n", pasted.join("\n")),
            );
            let (outcome, out) = check(&scratch.0, 3);
            assert_eq!((outcome.unwrap(), out.as_str()), (0, ""), "{pasted:?}");
        }
    }

    #[test]
    fn the_staged_blob_is_measured_when_the_working_tree_differs() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = repository("blob");
        let long = format!("fn big() {{\n{}}}\n", body(5));
        stage(&scratch.0, "src/engine.rs", &long);
        write(&scratch.0, "src/engine.rs", "fn big() {}\n");
        let (outcome, out) = check(&scratch.0, 3);
        assert_eq!(outcome.unwrap(), 1);
        assert_eq!(
            headings(&out),
            ["src/engine.rs:1 function 7 lines (limit 3)"]
        );
        stage(&scratch.0, "src/engine.rs", "fn big() {}\n");
        write(&scratch.0, "src/engine.rs", &long);
        let (outcome, out) = check(&scratch.0, 3);
        assert_eq!((outcome.unwrap(), out.as_str()), (0, ""));
    }

    #[test]
    fn a_smudge_filter_does_not_change_the_measured_bytes() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = repository("smudge");
        git(
            &scratch.0,
            &["config", "filter.double.smudge", "awk '{print; print}'"],
        );
        write(&scratch.0, ".gitattributes", "*.rs filter=double\n");
        git(&scratch.0, &["add", ".gitattributes"]);
        write(
            &scratch.0,
            "greenspotter.toml",
            "[size]\nfunction_lines = 5\n",
        );
        stage(
            &scratch.0,
            "src/engine.rs",
            &format!("fn at_limit() {{\n{}}}\n", body(3)),
        );
        let (outcome, out) = check(&scratch.0, 5);
        assert_eq!((outcome.unwrap(), out.as_str()), (0, ""));
        git(&scratch.0, &["add", "greenspotter.toml"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: first"]);
        let mut err = Vec::new();
        assert_eq!(
            count_tree(&size(5), &scratch.0, "ast-grep", "HEAD", &mut err).unwrap(),
            Some(0)
        );
        assert!(err.is_empty());
    }

    fn conflicting_merge(scratch: &Scratch, paths: &[&str]) {
        for path in paths {
            stage(&scratch.0, path, "a\n");
        }
        git(&scratch.0, &["commit", "-q", "-m", "chore: first"]);
        git(&scratch.0, &["checkout", "-q", "-b", "other"]);
        for path in paths {
            stage(&scratch.0, path, "b\n");
        }
        git(&scratch.0, &["commit", "-q", "-m", "chore: other"]);
        git(&scratch.0, &["checkout", "-q", "trunk"]);
        for path in paths {
            stage(&scratch.0, path, "c\n");
        }
        git(&scratch.0, &["commit", "-q", "-m", "chore: trunk"]);
        let merged = git_command(&scratch.0, &["merge", "other"])
            .output()
            .unwrap();
        assert!(!merged.status.success());
    }

    #[test]
    fn an_unmerged_entry_of_a_selected_staged_path_cannot_run() {
        let scratch = repository("unmerged");
        conflicting_merge(&scratch, &["src/engine.rs", "notes.txt"]);
        let (outcome, _, _) = check_with(&scratch.0, 3, "ast-grep");
        match outcome {
            Err(Failure::CouldNotRun(cause)) => {
                assert!(cause.contains("src/engine.rs is unmerged"), "{cause}")
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_unmerged_entry_of_a_path_that_is_not_selected_is_ignored() {
        let scratch = repository("unmerged-other");
        conflicting_merge(&scratch, &["notes.txt"]);
        let (outcome, out, err) = check_with(&scratch.0, 3, "ast-grep");
        assert_eq!((outcome.unwrap(), out.as_str(), err.as_str()), (0, "", ""));
    }

    fn engine_with_a_long_function(name: &str) -> Scratch {
        let scratch = repository(name);
        stage(
            &scratch.0,
            "src/engine.rs",
            &format!("fn big() {{\n{}}}\n", body(5)),
        );
        scratch
    }

    #[test]
    fn a_missing_ast_grep_skips_function_length_with_one_stderr_line() {
        let scratch = engine_with_a_long_function("missing");
        let (outcome, out, err) = check_with(&scratch.0, 3, "greenspotter-no-such-ast-grep");
        assert_eq!((outcome.unwrap(), out.as_str()), (0, ""));
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(err.contains("ast-grep is not installed"), "{err}");
    }

    #[test]
    fn a_missing_ast_grep_does_not_hide_a_growth_finding_in_the_same_run() {
        let scratch = repository("missing-growth");
        write(
            &scratch.0,
            "greenspotter.toml",
            "[size]\nceiling = 10\ngrowth_lines = 20\nfunction_lines = 3\n",
        );
        stage(&scratch.0, "src/engine.rs", &"fn x() {}\n".repeat(12));
        git(&scratch.0, &["add", "greenspotter.toml"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: first"]);
        stage(
            &scratch.0,
            "src/engine.rs",
            &format!("fn big() {{\n{}}}\n", body(38)),
        );
        let options = parse_options(&["--staged".to_string()]).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let outcome = execute_with(
            &options,
            &scratch.0,
            "greenspotter-no-such-ast-grep",
            NOW,
            &mut out,
            &mut err,
        );
        assert_eq!(outcome.unwrap(), 1);
        let (out, err) = (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        );
        assert!(out.starts_with("src/engine.rs:1 growth +"), "{out}");
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(err.contains("ast-grep is not installed"), "{err}");
    }

    #[test]
    fn a_wrong_version_ast_grep_cannot_run() {
        let scratch = engine_with_a_long_function("wrong-version");
        let stubs = Scratch::new("wrong-version-stub");
        let stub = stubs.0.join("ast-grep");
        std::fs::write(&stub, "#!/bin/sh\necho 'ast-grep 0.0.1'\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let (outcome, _, _) = check_with(&scratch.0, 3, stub.to_str().unwrap());
        match outcome {
            Err(Failure::CouldNotRun(cause)) => assert!(cause.contains("0.0.1"), "{cause}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn count_tree_prints_the_functions_over_the_limit() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = repository("count");
        write(&scratch.0, "greenspotter.toml", "[size]\n");
        stage(
            &scratch.0,
            "src/engine.rs",
            &format!("fn big() {{\n{}}}\n", body(100)),
        );
        git(&scratch.0, &["add", "greenspotter.toml"]);
        git(&scratch.0, &["commit", "-q", "-m", "chore: first"]);
        let options = parse_options(&["count".to_string(), "--tree".to_string()]).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let outcome = execute_with(&options, &scratch.0, "ast-grep", NOW, &mut out, &mut err);
        assert_eq!(outcome.unwrap(), 0);
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains("functions over 100: 1\n"), "{out}");
    }

    #[test]
    fn a_leftover_tree_from_an_interrupted_run_is_removed_by_the_next_run() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = engine_with_a_long_function("leftover");
        let leftover = scratch
            .0
            .join(".git")
            .join(SCRATCH_DIRECTORY)
            .join("4242-0");
        std::fs::create_dir_all(&leftover).unwrap();
        std::fs::write(leftover.join("old.rs"), "fn old() {}\n").unwrap();
        let (outcome, _) = check(&scratch.0, 3);
        assert_eq!(outcome.unwrap(), 1);
        assert!(!leftover.exists());
    }

    #[test]
    fn closed_output_keeps_the_findings_count_not_a_failure() {
        if !ast_grep_runs() {
            return;
        }
        let scratch = engine_with_a_long_function("closed");
        let outcome = check_staged(
            &size(3),
            &scratch.0,
            "ast-grep",
            NOW,
            &mut ClosedPipe,
            &mut Vec::new(),
        );
        assert_eq!(outcome.unwrap(), 1);
    }
}
