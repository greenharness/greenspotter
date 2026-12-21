---
status: done
branch: prog/follow-ups/f314-greenspotter-shell-ratchet-misses-swap
ticket: decisions:follow-ups/f314-greenspotter-shell-ratchet-misses-swap
repos: [decisions, greenspotter]
adrs: [ADR-0121]
phases: [1, 2]
plan-id: p-01MABDVVGRTVWS6TGZ84H768Q4
---
# The shell directory ratchet keys each directory

## Review panel

none — approve if a path-keyed ratchet is the right shape.
📍 decisions, greenspotter · 2 phases · 2 PRs · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-5).
**Changed by review:** header no longer compares counts; test cases named (swap, drop, growth, new crossing).
**Verdicts:** 4 approve-with-changes; 0 carried.

## Goal

greenspotter's shell ratchet (ADR-0109) compares the count of directories at
or over `shell_dir_lines` with the merge-base's. Moving lines from one such
directory into another, or letting a new one cross the mark while another
drops below, leaves the count unchanged and passes. The ratchet keys each
directory by path instead: a directory at or over the mark at HEAD that was
not at the merge-base fails, whatever happened to the others.

## Non-goals

- The file-ceiling ratchet stays a count (not the ticket's question).
- A directory already over at the merge-base may grow: the ratchet asks about
  new crossings, not growth.
- No rename tracking: a renamed over-mark directory reads as new and is
  answered by the signal's usual three answers.

## Code review
- decisions: none — markdown only
- greenspotter: none — one ~25-line function; backend and lang:rust reviewers ran on the brief file and found no blocker, the hook needs it inline

## Behaviour

- `greenspotter size --tree` exits 1 and prints each shell directory at or
  over the mark at HEAD whose path was not at or over it at the merge-base.
- A swap (ci drops under, ops crosses) exits 1; a plain drop, or growth of an
  already-over directory, exits 0. A directory exactly at the mark in the
  base is not a new crossing.
- The gate is "any HEAD directory absent from the merge-base set"; the header
  reads `shell directories newly at or over N lines (merge-base X): K`, drops
  the two counts, and lists one `  path N lines` line per new directory.
  Streams and exit codes are unchanged (stdout findings, skip on stderr).

## Phases

- [x] Phase 1 — `docs/adr/0121-shell-ratchet-keys-each-directory.md`, `docs/principles/code-size.md`: ADR-0121 replaces ADR-0109 on `code.size-signals`, the clause
  "count ratchet per repository" becoming a ratchet per directory;
  `docs/principles/code-size.md` and HEADS regenerated. (decisions PR)
- [x] Phase 2 — `src/size/mod.rs`, `CHANGELOG.md`: greenspotter `src/size/mod.rs` ratchet by path, tests: swap
  (two-commit fixture, only the new directory printed), drop, growth of an
  already-over directory, a new crossing with none dropping, the merge-base
  paths in a set; `--help`, CHANGELOG (`docs/formats.md` has no shell-ratchet text). (greenspotter PR)

## Decision log

- 2026-12-21 — path-keyed ratchet rather than recording the count as the
  decided shape, because the count lets a new over-800 directory in whenever
  another shrinks, which is the growth the signal exists to stop;
  decided-by: agent (ADR-0080).

## Verification

Phase 2: `cargo test` with a swap test (red on main for the swap and new-crossing cases; drop and growth pin existing behaviour). Phase 1:
`greentopo resolve code.size-signals` answers ADR-0121.

<!-- panel: repos=decisions,greenspotter -->

