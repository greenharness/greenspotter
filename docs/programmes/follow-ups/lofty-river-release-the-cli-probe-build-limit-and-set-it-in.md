+++
type = "task"
mode = "afk"
status = "open"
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
- relais: `build_timeout_seconds = 1800` on its `[[cli.programs]]` entry,
  and its greenspotter pin moved to 0.24.0 (`make lint-tools` requires the
  exact version, so the host upgrade had broken local `make lint`). See
  relais `docs/plans/2026-12-23-cli-probe-build-limit.md`.
- Measured, cold, `cargo` jobs 4: 212 s (load 15.0 → 15.4) and 209 s
  (28.4 → 17.2) at limit 86400; 174 s (23.1 → 15.0) at the committed 1800,
  stderr `limit 1800 s`, margin 1626 s. 3 × 212 = 636 → 1200 → floor 1800.
- Open: the plan requires a 1-min load of at least 24 at both ends of a
  cold run; none held it. Next: when `sysctl -n vm.loadavg` reads 24 or
  more, run a cold `greenspotter cli-probe` in a new relais worktree at
  origin/main (no `target/`), with `uptime` before and after; at both ends
  24 or more and exit 0 within 1800 s closes the ticket. Over 600 s of wall
  time recomputes the value (3 × wall, next 600, cap 9000) in relais.
