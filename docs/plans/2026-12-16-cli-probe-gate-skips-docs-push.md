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
- greenspotter: backend, unix

## Phases
1. Change the row in `greengate.pack` and the repo's `greengate.conf`; add a CHANGELOG line.
2. Verify the rows read the same glob; run the pre-push gates.
