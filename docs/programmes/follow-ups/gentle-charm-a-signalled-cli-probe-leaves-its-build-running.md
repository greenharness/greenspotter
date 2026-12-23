+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greenspotter"]
+++
# a signalled cli-probe leaves its build running

## Question

Filed by the fold of [f10](f10-cli-probe-build-limit.md) (greenspotter#105),
from its Unix review; predates that change and was not reproduced. Signalling
only the `greenspotter` process (not its process group) probably leaves the
`cli-probe` build running with nothing enforcing its limit.

## Answer looks like

A reproduction, then either the build is stopped with `greenspotter` (with a
test) or a written reason to leave it.

## Resolution

gist: confirmed; greenspotter is left as is, because the caller that hits it sends SIGKILL, which only the caller can widen to the group.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/gentle-charm-a-signalled-cli-probe-leaves-its-build-running.md.

Reproduced on 2026-12-23 (macOS, debug build of d725ef7), with a `sleep 60`
build and `build_timeout_seconds = 5`, looking 7 s after the signal:

| Signal | to the `greenspotter` pid | to its process group |
| --- | --- | --- |
| SIGTERM, SIGINT, SIGHUP, SIGKILL | build still running | build stopped |

The single-pid case happens in the gate. Run with greengate 6.24.0 in a
scratch repository, `greengate.timeout` 5 and a `sleep 90` build: the check was
reported "killed at the ceiling" and the build was still running afterwards,
reparented to pid 1. In greengate 3923286a6, `wait_within`
(`crates/greengate-runtime/src/hooks/common.rs`) calls `child.kill()`, which
sends SIGKILL to the check's own process alone. A terminal's Ctrl-C reaches the
whole group, so it stops the build.

Why greenspotter is left as is:

- SIGKILL cannot be handled, so a signal handler would not help the case above.
  It would also need `unsafe` code, which this crate forbids, or a new
  dependency.
- A helper process that notices `greenspotter` dying could kill the direct
  child only, leaving cargo's own children running.
- A process group of its own for the build would take it out of the group the
  terminal signals.
- The caller can stop all of it: greengate killing the check's process group
  stops the build and its children, for every check and not only this one.

The cost accepted until greengate does that: after its limit, a `cli-probe`
build keeps running until it ends or somebody stops it.
[`docs/formats.md`](../../formats.md) says to signal the group.
