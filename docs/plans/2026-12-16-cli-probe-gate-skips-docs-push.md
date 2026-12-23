---
status: done
branch: prog/follow-ups/f09-cli-probe-gate-runs-on-docs-push
repos: [greenspotter]
ticket: greenspotter:follow-ups/f09-cli-probe-gate-runs-on-docs-push
---
# The cli-probe gate skips docs-only pushes

## Goal

The pre-push row `greenspotter-cli-probe` has no file glob before `+`, so it
runs on every push (a docs-only push built a debug binary and passed the 600 s
`BUILD_DEADLINE`). Select it on the globs of the programs a probe could build,
as `greenspotter-size-tree` does. The timeout stays.

## Code review
- greenspotter: none — a one-line pack glob and a changelog line, no code

## Phases
1. Change the row in `greengate.pack` and add a CHANGELOG line. This repository's
   own `greengate.conf` row is left to the person: a commit that changes it is
   refused until `greengate trust` accepts it.
2. Verify: `greengate.pack` line 4 selects the same glob as the `greenspotter-size-tree`
   row (checked by reading both), and the scratch-repository check below.

## Verification
- Input: `grep cli-probe greengate.pack`. Expected: glob equal to size-tree's.
  Actual: `*.rs,*.ts,*.tsx,*.go,*.py,greenspotter.toml+greenspotter.toml`, equal.
- `greengate.conf:17` keeps the old selector until the person trusts a change.
- Scratch repository holding both selectors as `echo` rows (greengate 6.24.0,
  2026-12-23, rebased branch). A push of `docs/a.md` only: the old row ran, the
  new one did not. A push of `a.rs`: the new row ran.
- Same setup, a push of `greenspotter.toml` only: the new row ran. A push of
  `Cargo.toml` only: it did not, as the ticket's glob prescribes.

## Implementation review
- implementation-review (opus), round 1: approve-with-changes; 2 low wording
  findings, both fixed; 80k, 34 s.
- deliberate: a manifest-only push skips the probe, though a dependency bump
  can change the command line; the ticket fixes the glob.
