+++
type = "task"
mode = "afk"
status = "open"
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
