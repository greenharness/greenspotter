---
status: active
plan-id: p-01M8K4Z0GM5C59842SNAMZ7Y6N
branch: prog/code-size-signals/t09-size
repos: [greenspotter]
adrs: [ADR-0089]
---
# Build the size check in greenspotter (t09)

## Review panel

👉 **Decide:** whether `feat/conventions-presets` lands before this branch (both edit `main.rs` and `config.rs`); the plan assumes whichever lands second rebases.
📍 greenspotter · 6 phases · 1 release · next: Phase 1 (config, classifier, ratchet). Panel: backend, lang:rust, lang:typescript, architect, po, tui, unix (all opus), codex.
Rounds: 1 whole panel; 2 delta plus Codex, whose three high findings were applied and backend re-run twice; medium and low carried into implementation.
📄 Full reviews: [2026-11-29-size-check-in-greenspotter.reviews.md](2026-11-29-size-check-in-greenspotter.reviews.md)

## Context

Programme `code-size-signals` decided the four size signals (t01 to t07) and recorded them as ADR-0089 and rule `code.size-signals` (`Checked by: judge`). The map files t09 as the greenspotter core: every other build (the greenbelay summary t10, the four pilots t11 to t14, the re-count t15) waits on it, and the pilots cannot start on an unreleased binary. This plan builds the check, the summary, the pack rows and the release. The result is warn-only and silent in any repository without a `[size]` section.

Done means: the check reproduces the programme's own numbers on the pilot repositories (below), not only its own tests.

## Decisions

- **Warn, never deny.** Findings exit like `check` (0 none, 1 findings, 2 usage, 3 cannot run); the pack rows are `warn`, so a finding never blocks.
- **Function length by ast-grep, in all four languages.** One implementation, one unit. A native linter does not read greenspotter's `holds-until:` marker, so a waiver above a function only works if greenspotter measures it. This follows t06. ADR-0089 and t05 Q2 say "native length measure", which contradicts t06; this plan follows t06, and the ADR wording is a follow-up for `decisions`.
- **Cognitive complexity is a non-goal.** It is a native-tool row each repository adds to its own `greengate.conf` (t06 2b). t13 and t14 own it. The t09 ticket text said otherwise; the ticket is corrected in the closing commit.
- **Waiver grammar.** A size waiver is a `holds-until:` comment of the form `holds-until: YYYY-MM-DD — <reason>` (ADR-0089; a dated marker without a reason is a finding), on the line directly above the mark. For a file mark, the file's first lines. For a function mark, the first line above the function that is not an attribute (`#[…]`), decorator (`@…`) or doc comment (`///`, `/** */`). The reader reuses `check.rs` `comment_style` and `is_comment_line`; it does not reuse `parse_waiver`, which belongs to `greenspotter: allow`. Other `holds-until:` forms (`holds-until: f129 — …`, the `change.a-deferral-names-its-ceiling` limit form) are neither waivers nor expired findings. A waiver past its date is a finding on the next run. Each finding line is `path:line kind N lines (limit L)`, then `  waive: add \`<comment> holds-until: YYYY-MM-DD — <reason>\` on line K`. The reader accepts `—` or `-` after the date, so the hint pasted word for word, or typed with an ASCII hyphen, is a valid waiver (a fixture test).
- **Classifier ported from `t01-measure.py`.** Production / test / stories / generated / vendored, with the same rules: the generated header regex over the first 10 lines (t01's, for parity; `src/generated.rs` reads 15 lines and classifies some files differently, and each such file is listed in Phase 1's Verification), the vendored directories, the per-language test patterns, the Rust cut at the first `#[cfg(test)]` that guards a `mod`, and non-blank lines only. The t01 script is the reference; the Rust port lives in `src/size/classify.rs`, with a table test for each t01 rule (Go precedence at t01:41, the 3-line Rust cut lookahead at t01:57). `functions.rs` reuses `check::ast_grep_program` and `FILES_PER_RUN`; it does not reuse `check::check_version`, which maps a missing binary and a wrong version alike to `CouldNotRun` (check.rs:499-511). It runs `--version` through `process::run`: `process::Failure::Missing` skips function length with one stderr diagnostic; a wrong version or a timeout is a cannot-run, exit 3 (a fixture test for each).
- **Base revision without a checkout.** The ratchet reads the merge-base tree through `git ls-tree -r -l -z` and `git cat-file --batch` fed only the classified production blobs through `process::run_with_input` (headers parsed as bytes), with the same classifier; its run time on relais is recorded against `process::DEADLINE` (30 s). Growth at pre-commit reads the staged blob (`git show :<path>`), and the 30-day base is the last commit at or before `now − 30 d` (`git rev-list -1 --before`), so a rename reads as born-in-window (unlike t01's `--follow`: an accepted false warning on a renamed large file).
- **Missing history degrades per signal.** Check `git rev-parse --is-shallow-repository` before historical queries (`rev-list --before` on a shallow clone silently returns the graft boundary); shallow history skips growth and the ratchet. With complete HEAD history, no merge-base or none of `candidates`' `DEFAULT_BASE_REFS` (origin/HEAD, origin/main, main) skips only the ratchet; growth remains available. Emit one stderr diagnostic naming the skipped signals, cause and applicable remedy (`git fetch --unshallow`, `git remote set-head origin -a`). A missing `ast-grep` skips only function length with one stderr diagnostic. Independent signals continue. Skips themselves produce neither findings nor exit 3; the check exits 1 if any available signal produces findings, otherwise 0, while genuine execution failures keep exit 3. The summary keeps its 0/3 contract and omits unavailable metrics without representing them as zero.
- **Silent without config.** No `[size]` section means exit 0 with no output, before any git call other than `git rev-parse --show-toplevel` (falling back to the current directory as `cli_probe::repository_root` does, so a bare or non-git directory also exits 0 silently). The pack row runs in every consumer of greenspotter's pack, so this is the first check in the code.
- **Own module.** `src/size/` (`mod.rs` for the command, `classify.rs`, `growth.rs`, `functions.rs`, `groups.rs`, `summary.rs`). `check.rs` is 1362 lines and is not touched beyond the shared helpers.
- **Config.** A `[size]` section in `greenspotter.toml`: `ceiling = 1000`, `growth_lines = 200`, `growth_days = 30`, `function_lines = 100`, `group_lines = 300`, `package_root` per repository (`src` for relais, the app's source root for sre-agent). Read through `config.rs` next to `[architecture]`; the section is validated like the contract, and an invalid one exits 3.
- **Summary.** `greenspotter size summary`: at most 4 lines, 80 columns (a long path is cut in the middle with `…`; a list ends `, +N more`, as in layers-summary/1), `greenspotter.size-summary/1` in `docs/formats.md` beside `layers-summary/1`. Nothing when there is no `[size]`. Colour follows `check.rs`'s NO_COLOR / TTY / TERM=dumb test and `--no-color`; `summary` never prints colour.
- **Overlap.** The worktree `greenspotter-wt-conventions` (`feat/conventions-presets`) changes `src/main.rs` and `src/config.rs` (about 93 changed lines). Phase 1 adds one `size` arm to `main.rs` and one `[size]` reader to `config.rs`; the rebase onto `feat/conventions-presets` is the expected conflict, and whichever lands second rebases. The person decides if the conventions branch should land first.
- **Command grammar.** `greenspotter size [--staged|--tree] [-C <dir>] [--no-color]` checks (exit 0 none, 1 findings, 2 usage, 3 cannot run); `size count [--tree]` prints counts, exit 0/2/3; `size summary` exits 0/3 like `layers summary`. A `USAGE` const with an `exit status:` block, as in `src/layers.rs:16-39`.
- **Not in this plan.** Promotion of any mark from warn to deny (t15). The greenbelay summary (t10). Pilot configuration (t11 to t14).

## Phases

Each phase is one bounded relais run (objective, write scope, acceptance command).

### Phase 1 — **Config, classifier, ratchet.** Files: `src/config.rs`, `src/size/mod.rs`, `src/size/classify.rs`, `src/main.rs`, `src/candidates.rs` (`DEFAULT_BASE_REFS` to `pub(crate)` only), `src/cli_probe.rs` (`repository_root` to `pub(crate)` only). `[size]` in `config.rs`, the classifier, the count at HEAD and at the merge-base, the file-over-ceiling ratchet. Acceptance: `greenspotter size count --tree` in the relais checkout reports the same count as `t01-measure.py`'s `over 1000` for relais, both run on the same `origin/main` SHA in the same session (t05 Q5 measured 35 at an older SHA; record the SHA beside the number).
### Phase 2 — **Growth on staged files.** Files: `src/size/growth.rs`, `src/size/mod.rs`, `src/check.rs` (shared helpers only). The 30-day base, `growth_lines` on files over the ceiling, the waiver reader. Acceptance: fixture tests (growth, waiver with a future date, expired waiver, rename reads as born, `holds-until: f129 — …` ignored); on the relais checkout with one staged edit, the summary line matches `path N lines, +M in 30 d (holds-until: none)`.
### Phase 3 — **Function length.** Files: `src/size/functions.rs`, `src/size/mod.rs`, `src/check.rs` (`FILES_PER_RUN` to `pub(crate)` only). ast-grep rules for the four languages (t01's `KINDS`/`ts_rule`), with waivers above a function. At pre-commit, select changed paths using NUL-delimited index diffs, omit deletions, and resolve their stage-0 regular-file entries with `git ls-files --stage -z`. Read those object IDs through unfiltered `git cat-file --batch` and write the exact bytes under their relative paths in the temporary directory for ast-grep. Reject unmerged selected entries as cannot-run. Fixture tests compare the materialized bytes and function counts with the index when the working tree differs and when a configured smudge filter would alter checkout content. TypeScript files are `.ts` (grammar `typescript`) and `.tsx` (grammar `tsx`) only, as in t01; `.mts`/`.cts` from `check::SOURCE_EXTENSIONS` are out of the size count. Fixture tests: function_declaration, method_definition, `const f = () =>` counted; `const C = memo(() => …)` not counted (t01 parity); a `.tsx` file with JSX parses; a waiver above a decorator and above an `export const` line applies. Acceptance: the count of functions over 100 on relais equals `t01-measure.py`'s `Functions … over 100`, and sre-agent, duro-app, and the two Go operators match `t01-measure.py` re-run on the same SHA. Each count is compared per language, since t01 counts one language per run.
### Phase 4 — **Package groups and the package signal.** Files: `src/size/groups.rs`, `src/size/mod.rs`. Groups are top-level modules under `package_root`, the t04 grouping rule, with t04's own line rule (Rust `//` lines dropped, `lib`/`main`/`test_support` skipped, its `#[cfg(test)] mod` regex), not the t01 classifier. Acceptance: the group counts in relais and sre-agent equal `t04-measure.py` re-run on the same SHA in the same session (34 and 21 at t04's revision, context only). A mismatch means the unit is wrong, and the phase stops.
### Phase 5 — **Summary, format doc, pack rows, cli-probe.** Files: `src/size/summary.rs`, `docs/formats.md`, `greengate.pack`, `src/cli_probe.rs`, `src/main.rs`. `size summary`, `docs/formats.md` for `greenspotter.size-summary/1`, the two pack rows (pre-commit `size` on staged files for growth and function length; pre-push `size --tree` for the ratchet and groups), and the `cli-probe` entry. Acceptance: a fixture with no `[size]` prints nothing and exits 0; with a `[size]`, the summary is at most 4 lines and 80 columns (a test); `greenspotter`'s own gate passes.
### Phase 6 — **Release.** Files: `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`. Update the root package version consistently in the manifest and lockfile. `tag-release`: greenspotter 0.22.0, CHANGELOG entry naming the four signals, the config section and the summary format. Acceptance: before tagging, `cargo build --release --locked --bin greenspotter` succeeds on the proposed release commit; the tag-triggered build then publishes and the artifact reports `0.22.0`. t11 to t14 start only after this.

## Non-goals

- Cognitive complexity (a native-tool row each repository adds itself; t13, t14).
- Promotion of any mark from warn to deny (t15).
- The greenbelay summary (t10) and pilot configuration (t11 to t14).

## Code review

- greenspotter: lang:rust, unix (tui left out: no output change beyond the summary line)

## Critical files

- `src/size/` (new), `src/config.rs` (`[size]`), `src/main.rs` (the `size` arm, `size` in usage and `cli-probe`), `src/layers.rs` (the pattern for exit statuses and the summary), `src/check.rs` (`comment_style`, `is_comment_line`, `process::run`), `src/generated.rs` (the generated-header rule), `greengate.pack` (pack rows), `docs/formats.md` (the summary format), `CHANGELOG.md`.
- Reference scripts in `decisions`: `docs/programmes/code-size-signals/t01-measure.py`, `t04-measure.py`.

## Follow-ups for decisions (not this plan)

- ADR-0089's "the language's native length measure" wording should say ast-grep, per t06.

## Verification

- Each phase's fixture tests, named in its acceptance, fail before the phase and pass after; `greengate land` runs the pre-push gate on the exact tree.
- The number checks in each phase above (the file, function and group counts, each against its script re-run on the same SHA; 35, 34 and 21 are context only) are run on the pilot checkouts in `/Users/fredericrous/Developer/Perso/` at `origin/main`, and the outputs are attached to the phase's Verification row.
- The silent-without-config check runs in a repository with no `[size]`: no output, exit 0.
- Degradation fixtures: a genuinely shallow clone with no package findings makes `size --tree` exit 0, stdout empty, with exactly one stderr diagnostic; adding a qualifying package group preserves its finding and exits 1. Missing ast-grep with a growth finding still exits 1. Complete HEAD history without a default base ref still evaluates staged growth.

<!-- panel: repos=greenspotter adds=lang:rust,contract reviewers=backend,lang:rust,lang:typescript,architect,po,tui,unix,codex body-sha=d670cef2ccd0 -->

## Outcome

Phases 1 to 5 are implemented on `prog/code-size-signals/t09-size`, one relais run each (all `accepted`; Phase 1 first stopped on `disk_low` and was recovered with a `verify` run of the kept candidate). Phase 6 (release 0.22.0) follows in its own PR after this merges, as 0.21.0 did (CHANGELOG, `Cargo.toml`, `Cargo.lock` and `npm/eslint-config`; the plan's Phase 6 file list missed the npm package).

Observed before the push (greenspotter debug build; t01/t04 re-run on the same SHA in the same session; greenspotter counts the four languages together, so t01's per-language runs are summed):

| Check | Input | Expected (t01/t04) | Actual |
|---|---|---|---|
| P1 files, relais `a14d2c2b6` | `size count --tree` | rust 229 + ts 26 + py 9 = 264 production; over 1000: 35 + 2 + 0 = 37 | 264; 37 |
| P3 functions over 100 | `size count --tree` | relais 99 + 3 + 1 = 103; sre-agent `785d2f093` 20; duro-app `12050e407` 39; homelab-preview-operator `d94f87f92` 7; duro-operator `2b28d95ac` 1 | 103; 20; 39; 7; 1 |
| P4 groups over 300 | `size count --tree` | relais 34, sre-agent 21 | 34; 21 |
| P2 staged growth, relais | 250 production lines added to the top of `holdout.rs`, staged | finding; none under a future waiver; `waiver expired` under a past one | `holdout.rs:1 growth +411 lines in 30 d (limit 200)` exit 1; silent exit 0; `waiver expired 2020-01-01` exit 1 |
| P5 summary | `size summary` on relais, sre-agent | at most 4 lines, 80 columns | 4 lines, widest 80 characters |
| P5 `cli-probe` | `greenspotter cli-probe` | exit 0 | 5 PASS |
| Run time, relais, debug build | `size --tree`, `size --staged` (one file), `size summary` | pre-commit p95 under 2 s | 0.99 s, 0.36 s, 2.6 s |

Carried review items: the finding formats for growth and expired waivers, the Phase 2 acceptance on the finding line, BrokenPipe and the temporary directory's cleanup were put in the run contracts. The day-14 waived-or-wrong share is for t11 to t14.

Implementation review (F4b): three rounds on the committed tree. Round 1 found the Phase 3 fixtures missing (a relais run had been accepted on bare string criteria that no check exercised; the fix run declared them as `model_added` test evidence), the function-waiver hint on the wrong line and style findings; rounds 2 and 3 resolved them and the findings the fixes introduced (`merge_base` read every git failure as an absent ref; `listed` printed from a calculation). Final tree `22760bd3`: implementation-review approve, lang:rust approve, unix approve-with-changes (low only).

Carried, not fixed (low): `merge_base` runs `git merge-base` twice, once for its exit status and once for its output; `Census::not_utf8`'s comment calls a count "paths"; `groups::measure` and `production_sources` drop the non-UTF-8 count with no comment saying the HEAD census reports it, and under `size --tree` with no merge-base nothing reports it; `ConfigError::Size` still wraps a formatted `String`; concurrent runs in one checkout share the scratch directory under `<git-dir>/greenspotter-size/` (a `holds-until` waiver in the code names a lock as the ceiling).

## Decision log

- 2026-11-29: t01's per-language scripts are compared by their sum, because `size` counts rust, go, ts and py in one run (Phase 1's acceptance said one language).
- 2026-11-29: a package group's waiver sits in the group's entry file (`<g>/mod.rs`, `<g>.rs`, `__init__.py`, `index.ts`, the first Go file), since a directory has no comment line.
- 2026-11-29: the two Go pilots are homelab-preview-operator and duro-operator.
