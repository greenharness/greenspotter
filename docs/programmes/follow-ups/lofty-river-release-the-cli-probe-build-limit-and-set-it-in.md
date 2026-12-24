+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greenspotter", "relais"]
+++
# release the cli-probe build limit and set it in relais

## Question

Filed by the fold of [f10](f10-cli-probe-build-limit.md) (greenspotter#105).
`build_timeout_seconds` is merged but not released, and no repository sets it,
so the loaded-host failure f10 was filed for still happens. Release greenspotter
with the key, set `build_timeout_seconds` in relais's `greenspotter.toml`, and
record one cold-build `cli-probe` run on a loaded host.

## Answer looks like

A published greenspotter version that reads the key, a merged relais change
that sets it, and the measured cold-build time against the limit chosen.

## Handoff

2026-12-23: two of the three parts are done; the loaded measure is not.

- Released: greenspotter v0.24.0 (greenspotter#112, tag on c155ccd), with
  four archives, `SHA256SUMS`, npm and the tap; this host runs 0.24.0.
- relais (fredericrous/relais#1327, merged 2026-12-24, merge commit c4bca0d):
  `build_timeout_seconds = 1800` on its `[[cli.programs]]` entry, and its
  greenspotter pin moved to 0.24.0 (`make lint-tools` requires the
  exact version, so the host upgrade had broken local `make lint`). See
  relais `docs/plans/2026-12-23-cli-probe-build-limit.md`.
- Measured, cold, `cargo` jobs 4: 212 s (load 15.0 → 15.4) and 209 s
  (28.4 → 17.2) at limit 86400; 174 s (23.1 → 15.0) at the committed 1800,
  stderr `limit 1800 s`, margin 1626 s. 3 × 212 = 636 → 1200 → floor 1800.
  After the merge, at relais origin/main: 206 s (25.9 → 13.7), exit 0, stderr
  `limit 1800 s`, margin 1594 s.
- Open: the plan requires a 1-min load of at least 24 at both ends of a
  cold run; none of the four held it. Next: when `sysctl -n vm.loadavg` reads 24 or
  more, run a cold `greenspotter cli-probe` in a new relais worktree at
  origin/main (no `target/`), with `uptime` before and after, and require
  load 24 or more at both ends and exit 0.
  A wall time of 600 s or less closes the ticket. Over 600 s, commit the new
  value in relais (3 × wall, next 600, cap 9000), then repeat the cold,
  loaded run at it before closing.

## Resolution

gist: greenspotter v0.24.0 reads `build_timeout_seconds`; relais sets 1800; a cold build at load 73 → 33 took 248 s.

- Released: greenspotter v0.24.0 (greenspotter#112), every release job
  `success`; this host runs 0.24.0.
- Set: relais `greenspotter.toml` `build_timeout_seconds = 1800`
  (fredericrous/relais#1327, merge commit c4bca0d), pin moved to 0.24.0.
- Measured, loaded (2026-12-24, 12 cores, `cargo` jobs 4): a cold
  `greenspotter cli-probe` in a new relais worktree at origin/main c49978c0f
  (no `target/`) exited 0 in 248 s, 1-min load 73.2 at the start and 33.3 at
  the end (both at least 24), stderr `building target/debug/relais (limit
  1800 s)`, margin 1552 s. At 600 s or less, so the committed 1800 stays, as
  the plan requires; the earlier runs, none at load 24 or more at both
  ends, took 174 to 212 s.
