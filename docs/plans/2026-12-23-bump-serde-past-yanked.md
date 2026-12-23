---
status: done
branch: prog/follow-ups/inland-lake-bump-serde-past-the-yanked-1-0-229
repos: [greenspotter]
adrs: []
ticket: greenspotter:follow-ups/inland-lake-bump-serde-past-the-yanked-1-0-229
plan-id: p-01MAGTRHZZBNQ5DATQ1EYPNDDC
---
# Bump serde past yanked 1.0.229

## Review panel

👉 **Decide:** none — approve if serde 1.0.230 clears the yanked warnings with byte-identical output.
📍 greenspotter · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** audit uses `--deny yanked`; exact version pinned; byte comparison cannot pass empty.
**Verdicts:** R1 1 approve, 3 approve-with-changes; R2 4 approve; codex approve-with-changes; 2 carried; words 344 → 402 (×1.17); remove 0, merge 0.

## Picture

```
 today                                after this plan
 -----                                ---------------
 Cargo.lock: serde* 1.0.229           Cargo.lock: serde* 1.0.230
       |                                    |
 cargo audit --> 3 yanked warnings    cargo audit --> none
       |                                    |
 greenspotter output --- same bytes --> greenspotter output
```

The lockfile moves three entries, so `cargo audit` stops warning and the
tool prints what it printed before.

## Goal

`cargo audit` warns that the locked serde, serde_core and serde_derive
1.0.229 are yanked. Lock 1.0.230 so the warnings go and greenspotter's
output stays byte-identical.

## Non-goals

- Any other dependency update: only the three serde entries move.
- A floor in `Cargo.toml`: cargo already refuses to newly resolve a yanked
  version, and serde is not a direct dependency of this package.
- A release, and a `CHANGELOG.md` line: nothing a user sees changes.

## Code review

- greenspotter: backend, lang:rust (unix and tui left out: no source line, flag, output or exit status changes; a lockfile version bump only)

## Behaviour

`cargo audit` prints no yanked warning. The commands in Verification print the
same bytes with the same exit status before and after. No file under `src/` or
`tests/` changes.

## Phases

- [x] Phase 1 — `cargo update -p serde --precise 1.0.230`, then close the ticket: `Cargo.lock`, `docs/programmes/follow-ups/inland-lake-bump-serde-past-the-yanked-1-0-229.md`

## Decision log

- 2026-12-23 — The vendored `.adr/packs/decisions.pack` refresh was to ride
  this branch as its own commit (dropped at the rebase, see below), because worktree-task's Start refreshes a behind
  pack on the task branch; it changes no greenspotter build input.

## Verification

- `cargo audit --deny yanked` → non-zero before the bump, exit 0 after it, with no `yanked` in its combined output (`2>&1`). → rc 1 with 3 yanked before; rc 0, 0 `yanked` lines after.
- `git diff --text origin/main -- Cargo.lock` → only the version and checksum
  lines of serde, serde_core and serde_derive. → observed: exactly those six
  pairs.
- `cargo test --locked` → passes; `git diff --stat origin/main -- src tests`
  is empty. → 529 passed, 0 failed, 25 suites; diff empty. After the rebase on d725ef7:
  537 passed, 0 failed, 25 suites; audit and MSRV rc 0 again.
- Release builds before and after the bump, run on the same fixed fixtures (not
  the task branch, whose HEAD moves), stdout, stderr and exit status compared
  with `cmp`: `candidates --base <sha> --head <sha> --json`,
  `check --json <file with a finding>`, `coverage --json`,
  `ruling-record --check <records file>`, `learn --from <records file>`,
  `size summary` (in a fixture whose `greenspotter.toml` has a `[size]`
  section, else it prints nothing) → all identical, none a usage or setup
  error, and none empty on both streams where the command normally prints.
  → `diff -r` of the two output trees empty (7 runs: `check` rc 1 with a
  finding, `coverage` rc 1 on a bogus map rule, `ruling-record` rc 0 valid
  and rc 1 malformed, others rc 0; `ruling-record` on valid input is silent
  by design); the two binaries differ. Both built with `--release --locked`,
  the first at 620414e before the bump (Codex's two carried findings).
- `cargo +1.85.0 check --locked` (the MSRV) → exit 0. → rc 0.

## Implementation review

- implementation-review (opus): approve-with-changes; 2 low plan-text findings, both fixed here. 76k, 65 s.
- backend (sonnet): approve, no findings. 45k, 17 s.
- lang:rust (sonnet): approve, no findings. 37k, 16 s.

## Outcome

serde, serde_core and serde_derive 1.0.230 are locked; `cargo audit` prints no
yanked warning and greenspotter's output is byte-identical. Both binaries of
the comparison were built from 620414e, the second with the new lockfile.

## Full reviews (reference)

- backend (sonnet): R1 approve-with-changes, 1 low (add map.md to Phase 1; rejected, a ticket session never edits the map); R2 approve. 25k/46s, 22k/30s.
- lang:rust (sonnet): R1 approve, R2 approve, no findings. 21k/30s, 17k/22s.
- tui (sonnet): R1 approve-with-changes (command arguments; --precise), both applied; R2 approve. 24k/31s, 13k/10s.
- unix (sonnet): R1 approve-with-changes (--deny yanked; [size] fixture), both applied; R2 approve. 20k/28s, 11k/9s.
- codex: approve-with-changes, 2 medium, carried into implementation: build both revisions with `--locked` from a recorded pre-bump commit; compare `ruling-record --check` on malformed JSON too.

<!-- panel: repos=greenspotter reviewers=backend,lang:rust,tui,unix,codex body-sha=467efd3740a1 -->
