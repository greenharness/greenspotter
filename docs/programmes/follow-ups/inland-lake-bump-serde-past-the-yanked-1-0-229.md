+++
type = "task"
mode = "afk"
status = "open"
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
