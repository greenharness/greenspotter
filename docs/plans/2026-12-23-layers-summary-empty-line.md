---
status: done
branch: prog/follow-ups/ashen-fabric-layers-summary-prints-an-empty-layers-line
repos: [greenspotter]
adrs: []
ticket: relais:follow-ups/ashen-fabric-layers-summary-prints-an-empty-layers-line
plan-id: p-01MAHVYSGSPM21D2ZHN0W2D0GR
---
# Layers summary without layers

## Review panel
👉 **Decide:** none — approve if omitting the line beats printing "no layers".
📍 greenspotter · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** verification rows, named test assertions, format doc describes lines by label.
**Verdicts:** 4 approve after round 2; 0 carried; words 263 → 372 (×1.41, fixes to unverifiable statements); ⚠ codex: usage limit, not relaunched.
📄 Full reviews: [sidecar](2026-12-23-layers-summary-empty-line.reviews.md)

## Picture

```
 contract with only_in and cycles, no [[architecture.layers]]

 today                               after this plan
 architecture (...):                 architecture (...):
   layers              <-- empty       only in  rusqlite: src/db/**
   only in  rusqlite: src/db/**        detail   greenspotter layers ...
   detail   greenspotter layers ...
```

The session-start rule showed an empty `layers` line; no longer.

## Goal
`greenspotter layers summary` prints no empty `layers` line when the contract declares no layers.
`layers explain` likewise prints no `layers, inner first` heading with nothing under it.

## Non-goals
No change to output for a contract with layers, to exit statuses, or to the contract format.
The `greenspotter.layers-summary/1` token stays: the output is a subset of the same lines.

## Code review
- greenspotter: backend, lang:rust (unix, tui left out: one line omitted, no flag, exit or layout change)

## Behaviour
- `summary`, no layers: line 2 (`layers`) is omitted, as line 3 already is without `only_in`.
  With neither layers nor `only_in` (cycles only), the header and the `detail` line remain.
- `explain`, no layers: the `layers, inner first` heading is omitted.
- With layers: byte-identical to today.

## Phases
- [x] Phase 1: omit both when `contract.layers` is empty in `src/layers.rs`; add tests to
  `tests/layers.rs` (exact `summary` stdout for no layers with `only_in`, and for cycles only;
  `explain` without layers lacks `layers, inner first`; `explain_prints_every_layer_and_only_in_entry`
  also asserts that heading); in `docs/formats.md`, describe the `summary` lines by label, not position
  (`layers` omitted with no layers, `only in` omitted with no `only_in`, `detail` always last); release note in `CHANGELOG.md`.

## Verification
| check | expected | observed |
|---|---|---|
| `cargo test --test layers` | passes, new tests included | exit 0 on the fix tree |
| built binary, `layers summary` on an `only_in` + `cycles` contract | exactly 3 lines: header, `only in`, `detail` | `only_in` rusqlite `src/db/**` + cycles: those 3 lines, exit 0 (base printed an empty `layers` line) |
| built binary, `layers summary` on a cycles-only contract | exactly 2 lines: header, `detail` | those 2 lines, exit 0 (base printed an empty `layers` line) |
| built binary, `layers explain` on an `only_in` + `cycles` contract | no `layers, inner first` line; the `only in` block follows the header | header, `only in (greenspotter.toml:1)` block, `cycles   on`; no heading |
| built binary, `summary` and `explain` on a contract with layers, diffed against the `origin/main` build | no difference | one layer `core` + `only_in`, against base 6556b5a: both outputs identical |
| `cargo clippy --all-targets -- -D warnings` | clean | exit 0 on the fix tree |

## Implementation review
- implementation-review: approve-with-changes (stale comment, empty results, open phase), fixed; delta approve; rebase delta (release note moved) approve. 131k, 57 s.
- backend: approve, no findings. 50k, 31 s.
- lang:rust: approve; deliberate: single-line `NO_LAYERS` literal, style only. 44k, 14 s.

<!-- panel: repos=greenspotter reviewers=backend,lang:rust,tui,unix body-sha=7cdebacc898a -->
