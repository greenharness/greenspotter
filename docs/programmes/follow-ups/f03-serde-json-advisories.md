+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greenspotter"]
+++
# Bump serde_json past the RUSTSEC advisories before the next release

## Question

`audit-rust` reports RUSTSEC-2026-0649, -0650 and -0659 (serde_json, through
greenspotter) on every push since 2026-12-11, and says they will block the
next `v*` tag. Which serde_json version clears all three, and does the bump
change any output greenspotter writes?

## Look at

- `Cargo.toml`, `Cargo.lock` (serde_json), and the advisories' patched
  versions (`cargo audit`).
- The JSON writers: `greenspotter candidates --json`, `ruling-record`,
  `size summary --json`.

## Answer looks like

- serde_json bumped in a merged PR; `cargo audit` lists none of the three.
- `cargo test` passes and the JSON fixtures are unchanged.

## Resolution

gist: serde_json 1.0.157 clears RUSTSEC-2026-0649, -0650 and -0659; no output greenspotter writes changes.

serde_json 1.0.157 is the first release past all three advisories (0649 and
0650 are patched in 1.0.157, 0659 in 1.0.156). `Cargo.lock` moves serde_json
1.0.151 → 1.0.157 and nothing else (its version and checksum lines), and
`Cargo.toml` raises the floor to `"1.0.157"` with the reason beside it, so no
unlocked install or later `cargo update` can resolve a vulnerable version.
`cargo audit` exits 0 and lists none of the three; the yanked serde,
serde_core and serde_derive 1.0.229 warnings it still prints block nothing.
The bump changes no output: release builds before and after the bump print
byte-identical stdout, stderr and exit status for `candidates --json`,
`check --json` and `coverage --json` (each on an input that has findings),
`ruling-record --check` (valid and invalid files), `learn --from` and `size
summary`. The ticket's `size summary --json` does not exist: `size summary`
prints text. `cargo +1.85.0 check --locked` (the MSRV) passes; serde_json
1.0.157 declares rust-version 1.71. Plan:
`docs/plans/2026-12-11-bump-serde-json-past-advisories.md`.
