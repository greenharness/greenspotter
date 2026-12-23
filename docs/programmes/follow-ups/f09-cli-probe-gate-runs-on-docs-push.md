+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greenspotter"]
+++
# The cli-probe gate runs on every push, docs-only ones too

## Question

Filed from relais follow-ups f160. The pack line
`pre-push greenspotter-cli-probe +greenspotter.toml warn heavy greenspotter cli-probe`
has no file glob before the `+`, so greengate selects it on every push to a
repository that holds a `greenspotter.toml`. In relais a docs-only push (PR
#942) built `target/debug/relais` and ran past the 600 s `BUILD_DEADLINE` of
`src/cli_probe.rs` on a loaded machine, so the gate reported failed. Should
the gate select only pushes that touch code, as `greenspotter-size-tree` does
(`*.rs,*.ts,*.tsx,*.go,*.py,greenspotter.toml+greenspotter.toml`)?

## Look at

- `greengate.pack` line 4, and `greengate.conf` of every consumer's vendored copy.
- `BUILD_DEADLINE` in `src/cli_probe.rs`.

## Answer looks like

- The pack line selects `*.rs,*.ts,*.tsx,*.go,*.py,greenspotter.toml+greenspotter.toml`
  (the globs of the programs a probe could build), so a docs-only push skips
  the gate; consumers pick it up on their next pack update.
- Not the timeout: a longer bound only hides a debug build that does not
  belong on a docs push.

## Resolution

gist: the `greenspotter-cli-probe` pack row selects `*.rs,*.ts,*.tsx,*.go,*.py,greenspotter.toml+greenspotter.toml`, so a docs-only push skips it; the default 600 s build limit is unchanged.

`greengate.pack` line 4 now carries the globs of the programs a probe could build, as `greenspotter-size-tree` does; consumers pick it up on their next pack update. This repository's own `greengate.conf` line 17 holds the same row with the old selector: changing it needs `greengate trust` (the commit gate refuses an untrusted conf change), which only the person gives, so it is left for a pack update (`greengate add`) that they then trust.
