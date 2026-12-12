---
status: done
branch: prog/follow-ups/f07-learn-counts-misread-rulings
repos: [greenspotter]
adrs: []
ticket: greenspotter:follow-ups/f07-learn-counts-misread-rulings
plan-id: p-01M9KRRXDH6363Q2Q6KTTYT0Z5
---
# learn sets aside misread rulings

## Review panel

👉 **Decide:** none — approve if `learn` setting aside self-contradicting records, with a stderr note, is enough.
📍 greenspotter · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (all sonnet-5-5); codex: not installed.
**Changed by review:** note moved to stderr; filter after dedupe; `no` rule narrowed to `no.`/`no;`/`no:` + `fine`.
**Verdicts:** round 2: backend approve; 3 approve-with-changes applied; 1 carried; words 395 → 620 (×1.57, review fixes); remove 0, merge 0.

## Picture

```
 ruling record --> misread? --yes--> set aside (counted in one line)
                      |no
                      v
                 tally as before
```

The picture shows a record being checked first and either set aside or tallied.

## Goal

`greenspotter learn` counts a ruling by its `ruling` field. Over the f05
window (`--since 2026-11-13`, 3459 rulings on this machine) 29 `violation`
records carry a clause that says fine ("none. fine: ..."), and 19 `fine`
records say "unruled. The rule body could not be read" (no clause was
quoted). The 29 `violation` ones were all written by greenbelay; of the 19
`fine` ones greenpiste wrote 11, greenbelay 7 and amont-agent 1. `learn` does
not write them. After this change `learn` sets those records aside, counts
them nowhere and says how many it set aside.

## Non-goals

- No change to the record format, `ruling-record --check`, or any writer. The
  writers are greenbelay, greenpiste and amont-agent (the `tool` field); a
  follow-up for them goes to the inbox.
- No fuzzy reading of clauses: only the openings named below.
- No listing of the set-aside records and no per-tool breakdown: the note
  gives counts only.

## Code review

- greenspotter: backend, lang:rust, unix, tui

## Behaviour

A ruling is *misread* when its clause, trimmed and lowercased, matches one of:

- the ruling is `violation` (any non-`fine` value) and the clause is the word
  `none` followed by `.`, `;`, `,`, `:` or its end, or the word `no`
  followed by `.`, `;` or `:` and then `fine` (so "none of the callers",
  "no one" and "No, the retry loop never backs off" are kept);
- the ruling is `fine` and the clause opens with the word `unruled` or the
  words `i did not read`, with a word boundary after (`unruledness` is kept).

A missing or non-string `clause` is never misread.

The filter runs on the records that remain after the last-record-per-(review,
candidate) dedupe, so a misread latest record hides an earlier valid one for
the same key: that key counts nowhere. Set-aside rulings are dropped before
every tally (violation and fine counts, clause groups, the retire-candidate
totals).

When at least one was set aside, one line goes to stderr, like the skipped-rows
note, always with both counts:
`greenspotter learn: set aside <v> violation and <f> fine ruling(s) whose clause contradicts the verdict`.
Stdout and the exit status are unchanged, and `USAGE` documents the note. With
none set aside nothing is added.

## Phases

- [x] Phase 1 — `misread` in `src/learn.rs`, tests in `src/learn.rs` and `tests/learn.rs`, `USAGE`, the `clause` note in `docs/formats.md`, `CHANGELOG.md` (no `changes/` directory here).

## Decision log

- 2026-12-12 — Fixed in `learn`, not at the writer: the writer is another
  repository's tool; a defensive reader is needed for the records already
  written either way.
- 2026-12-12 — Observed on the real window: the 19 `unruled` fine records are
  old-format rows (`adr-lint.ruling/1`) that `learn` already skips, so the
  fine rule sets aside 0 there; it stays as a guard for the current format.
  The 29 violations counted before include 8 old-format ones: `learn` sees 21.

## Verification

- Phase 1 (manual smoke check, machine-dependent; the fixture tests are the gate): `greenspotter learn --since 2026-11-13 --from <each file in ~/.claude/greenbelay/rulings>`
  before and after → observed: 2312 rulings of format `greenspotter.ruling/1`, violation 68 → 47, stderr note says 21 and 0, matching an independent script count; stdout carries no such line (see Observed).
- Phase 1: `cargo test` → a table of openings (`none`, `None.`, `no. fine`, `no, ...`, `no one`, `none of the callers`, `unruled.`, `unruledness`, `I did not read it`) is dropped or kept as stated; a missing clause is kept; a latest misread record hides an earlier valid one; a fixture where every record is set aside prints only the stderr note and exits 0; no record set aside leaves output byte-identical.

## Observed

- f05 window through `learn` (format `greenspotter.ruling/1` only): 2312 rulings, violation 68 → 47, 21 set aside (rust-weak-name 6, rust-panic 3, typescript-weak-name 3, rust-mut-param 3, python-print 2, one each go-global, go-print, manifest-entry, rust-sleep); stderr note says 21 and 0; independent script count 21 and 0.
- `cargo test --test learn --bin greenspotter`: pass (table of openings, superseded pair, all-set-aside, clean run silent).

## Implementation review

- implementation-review (opus): round 1 approve-with-changes (flag arg split, wrong figures in Verification and CHANGELOG, phase text), all fixed; Delta approve. `unruled_x` boundary and the `I did not read it` example wording: deliberate.
- backend (sonnet): approve-with-changes; holds-until comment, test rows and the supersede sentence added; Delta approve.
- lang:rust (sonnet): approve-with-changes; `partition`, `SetAside` and `note()` applied; Delta approve; unused `Default` derive deliberate.
- unix (sonnet): approve; lows deliberate (`_` counts as a word boundary). tui (sonnet): approve-with-changes; Delta approve; 100-column stderr note deliberate, like the skipped-rows note.

- After the rebase onto newer main (CHANGELOG conflict only), all five seats re-ran on the new tree: implementation-review, unix approve; backend, lang:rust, tui approve-with-changes with lows and one medium. `deliberate:` backend medium (a `none` opening without `fine` is also set aside): the 4 window violations opening `none` without `none. fine` all say fine in substance (`none.`, `none; this one is fine`, `none. Line 91 prints ...`), so the broad opening matches the real records; the stderr count shows any over-match. Lows (80-column note, `Verdict` enum, extra test rows, second `holds-until` marker): deliberate, kept to leave the reviewed tree alone.

## Full reviews (reference)

- backend: round 1 approve-with-changes (writers named wrong, `no` over-match, missing clause); round 2 approve, one low carried (name the note's full text in Verification).
- lang:rust: approve-with-changes (filter after dedupe, matcher spec, `!fine` is violation).
- tui, unix: approve-with-changes (note to stderr, USAGE, exit status).

<!-- panel: repos=greenspotter adds= reviewers=backend,lang:rust,tui,unix body-sha=18a87b7ac7d7 -->
