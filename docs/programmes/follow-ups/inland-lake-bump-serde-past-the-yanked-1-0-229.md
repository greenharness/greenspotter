+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greenspotter"]
+++
# Bump serde past the yanked 1.0.229

## Question

Filed 2026-12-23 from the greenspotter greenharness inbox (line dated
2026-12-11, session 7132b347): `cargo audit` warns that serde, serde_core and
serde_derive 1.0.229 are yanked, and serde 1.0.230 is out. `cargo update -p
serde` should move them; check the output is unchanged (a non-goal noted in
[f03](f03-serde-json-advisories.md)).

## Look at

- `Cargo.lock`: the serde, serde_core and serde_derive entries at 1.0.229.
- The `cargo audit` output that carries the yanked warning.
- f03's Non-goals, which named this.

## Answer looks like

`Cargo.lock` pins serde, serde_core and serde_derive at 1.0.230 or later, the
yanked warning is gone, and greenspotter's own output is byte-identical to
before the bump.

## Done when

`cargo audit` prints no yanked warning for serde, and the tests that pin
greenspotter's output pass unchanged.

## Resolution

gist: serde, serde_core and serde_derive 1.0.230 clear the yanked warnings; no output greenspotter writes changes.

`cargo update -p serde --precise 1.0.230` moved the three entries in
`Cargo.lock` (version and checksum lines only). `cargo audit --deny yanked`
exited 1 with the three warnings before and 0 with none after. Release builds
before and after print byte-identical stdout, stderr and exit status for
`candidates --json`, `check --json`, `coverage --json`, `ruling-record --check`
(valid and malformed input), `learn --from` and `size summary`. `cargo test
--locked` passed 529, 0 failed, with no file under `tests/` changed, and `cargo
+1.85.0 check --locked` passed. Plan:
`docs/plans/2026-12-23-bump-serde-past-yanked.md`.
