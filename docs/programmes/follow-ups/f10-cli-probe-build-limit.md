+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greenspotter"]
+++
# `cli-probe` has a fixed 10-minute build limit, not configurable

## Question

Filed by the fold of relais fleet-orchestrator t62 (relais PR #1283), and
earlier from relais's f157 (a draft that never landed). The probe builds the
binary under test with `cargo build --bin relais` and kills that build at a
fixed 600 s `BUILD_DEADLINE` (`src/cli_probe.rs`). On a loaded host a cold
debug build (a fresh worktree has an empty `target/`) can exceed it: during
t62 on 2026-12-23, with a load of about 500, the local
`greenspotter-cli-probe` gate never passed because its build hit the limit.
Should the build limit be configurable, and should the probe reuse an
existing `target/debug` binary when one is current, rather than always
building?

## Look at

- `src/cli_probe.rs`: `BUILD_DEADLINE`, the build command, and where the kill
  is reported.
- `tests/cli_probe.rs`: what the tests pin about the deadline.
- relais's `f157` Resolution (`docs/programmes/follow-ups/f157-*.md` in
  relais): the measured 4 min 14 s on a warm-ish checkout.
- [f09](f09-cli-probe-gate-runs-on-docs-push.md): the separate question of
  which pushes run the gate at all. Not this ticket.

## Answer looks like

Either a change that makes the build limit configurable (a key the caller can
set, with the default kept at 600 s) or lets the probe reuse a current
`target/debug` binary, with tests for the new key or reuse path; or a written
reason to keep the fixed limit, citing the measured build time.

## Resolution

gist: the build limit is now the per-program `build_timeout_seconds` key, default 600 s.

The key is configurable per `[[cli.programs]]` entry (1 to 86400) and the 600 s
default is kept. Reusing a `target/debug` binary was rejected: `build` is any
argv, so greenspotter cannot tell whether a binary is current, and `cargo build`
already reuses a current `target/`. f157 in relais measured 4 min 14 s on a
warm-ish checkout.
