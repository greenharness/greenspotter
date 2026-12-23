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
