---
status: done
branch: prog/follow-ups/f08-learn-tie-shows-shortest-spelling
repos: [greenspotter]
adrs: []
ticket: greenspotter:follow-ups/f08-learn-tie-shows-shortest-spelling
plan-id: p-01M9KTCFTKDZE237AM22GZ6T9T
---
# learn tie shows shortest spelling

## Review panel

👉 **Decide:** none — approve if a tie on count should show the shortest spelling, then the byte-first.
📍 greenspotter · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (all sonnet-5-5); codex: not installed.
**Changed by review:** chars not bytes, named comparator; discriminating tests; picture labels and verification wording fixed.
**Verdicts:** round 2: 4 approve; 1 carried (Verification wording: only shortest and multibyte tests fail on old code); words 215 → 363 (×1.69, test-precision fixes); remove 0, merge 0.

## Picture

```
 tie on count (all x1)          today              after
 "long reviewer note..." x1    shown (byte-1st)
 "rule text" x1                                    shown (shortest)
```

On a tie the shown spelling is now the shortest, not the byte-first.

## Goal

When several spellings of a clause group tie on count, `greenspotter learn` shows the byte-first one, which can be a long reviewer note (relais `typescript-weak-name`, x6). A tie now goes to the shortest spelling, so the shown clause is the rule text; equal lengths still go to the byte-first.

## Non-goals

- No change to the grouping key (`clause_key`), the threshold or the `ruled:` lines.
- No change to how a non-tie is decided: the most frequent spelling still wins.

## Code review

- greenspotter: backend, lang:rust (unix, tui left out: no flag, exit status or line shape changes; only which spelling shows on a tie)

## Phases

- [x] Phase 1 — `most_frequent_spelling` picks the highest count, then the fewest chars (`chars().count()`, not byte length), then byte order, by keeping the reversed scan and `max_by_key` on `(ruled.len(), std::cmp::Reverse(chars))`; its doc comment (`src/learn.rs:307`) says so, and the test `a_tie_shows_the_spelling_first_in_byte_order` is renamed to match; the `--help` text only says "most frequent", so it stays. Unit tests, each failing on the old code except the count case and the equal-length case (a regression guard that passes on both): `("a long note",1)` and `("z",1)` show `z`; equal lengths `b` and `a` show `a` (the old byte-order test is replaced, not kept, and the empty-map `None` assertion stays); `("long spelling",2)` beats `("s",1)`; a multibyte case (`é` against `ab`, both count 1) pins chars over bytes; a report-level check of the `  fine xN:` line for a group shaped like `typescript-weak-name` (byte order puts the quoted spelling first, so it fails on the old code): `src/learn.rs`

## Verification

Each unit test above is input → expected → actual, and the tie tests fail against the old function. `cargo test` and `cargo clippy -- -D warnings` are green. The smoke check on this machine's rulings could not run (see Outcome); the report-level test stands in for it: byte order puts the quoted `"rule text"` first, so it fails on the old rule.

## Implementation review

- implementation-review: round 1 approve-with-changes (report test passed on old code; fixed, Verification reworded); Delta approve-with-changes (one comment wrong; fixed).
- code-review backend: approve. lang:rust: approve; two low notes, deliberate: style only.

## Outcome

Observed before the push: `cargo test` and `cargo clippy --all-targets -- -D warnings` are green, with the five new tests (shortest on a tie, byte-first on equal length, count beats length, chars not bytes, report line for a tied group). The smoke check on this machine's rulings could not run: `learn` skips every row there as written under the old format name (`adr-lint.ruling/1`), so the report-level test stands in for it. No `--help` text mentions the tie rule, so none changed.

<!-- panel: repos=greenspotter reviewers=backend,lang:rust,tui,unix body-sha=430cc9a909a9 -->
