---
canonical: decisions:docs/plans/2026-12-26-rust-repos-take-mode-job.md
phases: [3]
ticket: decisions:rnd-ci-rollout/t03-migrate-rust-github
canonical-plan-id: p-01MAQVYP50MFZB444WCP9MMQDE
status: active
---
# The Rust repositories take the mode job (greenspotter)

Part of [The Rust repositories take the mode job](https://github.com/fredericrous/decisions/blob/main/docs/plans/2026-12-26-rust-repos-take-mode-job.md).

## Code review

- greenspotter: platform (the rest left out: a workflow and one make variable)

The branch also refreshes the vendored decisions pack, behind when it started: a
refresh rides the change at hand, never a sweep of its own.

## Implementation review

- implementation-review: approve-with-changes twice; every finding fixed (one target list for CI and `make check`, the broken-test evidence, the plan's command). 114k tokens, 74 s.
- platform: approve, no finding. 65k tokens, 36 s.
