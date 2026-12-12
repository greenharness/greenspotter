---
status: done
branch: prog/follow-ups/f03-serde-json-advisories
repos: [greenspotter]
adrs: []
ticket: greenspotter:follow-ups/f03-serde-json-advisories
plan-id: p-01M9KFXMAEQ6GM2RSDBDVNY1BM
---
# Bump serde_json past the RUSTSEC advisories

## Review panel

👉 **Decide:** none — approve if serde_json 1.0.157 clears the three advisories with byte-identical output.
📍 greenspotter · 1 phase · 1 release · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** every JSON writer compared before/after; audit exit and IDs checked; MSRV and `--locked` builds added.
**Verdicts:** R1 4 approve-with-changes; R2 2 approve, 2 approve-with-changes; codex approve-with-changes; 7 carried; words 391 → 483 (×1.24); remove 0, merge 0.
📄 Full reviews: [2026-12-11-bump-serde-json-past-advisories.reviews.md](2026-12-11-bump-serde-json-past-advisories.reviews.md)

## Picture

```
Cargo.toml  serde_json = "1"        ->  "1.0.157"   (floor)
Cargo.lock  serde_json 1.0.151      ->  1.0.157     (the only entry moved)
                 |                          |
cargo audit  0649, 0650, 0659 open  ->  none of the three
JSON writers same bytes             ->  same bytes  (cmp before/after)
```

The picture shows the two files that change, what `cargo audit` reports
before and after, and that the JSON the tool writes does not change.

## Goal

`cargo audit` reports RUSTSEC-2026-0649, -0650 (patched in serde_json
1.0.157) and -0659 (patched in 1.0.156) against the locked serde_json
1.0.151, and the release audit blocks the next `v*` tag on them. Lock
serde_json 1.0.157 and raise the manifest's floor to it, so the next release
ships without the three advisories and no lockfile refresh can go back below
the patched version.

## Non-goals

- The yanked serde, serde_core and serde_derive 1.0.229 warnings `cargo audit`
  also prints: they are allowed warnings, not advisories, and block nothing.
  They are filed as a follow-up when a newer serde is not available.
- Any other dependency update: only serde_json moves in `Cargo.lock`.
- A release: the ticket asks for the bump before the next release, not for
  that release.

## Code review

- greenspotter: backend, lang:rust (unix and tui left out: no source line, flag, output or exit status changes; a dependency version bump only)

## Behaviour

No output changes: the commands Verification runs print the same bytes
before and after for the same input; no file under `tests/` changes. The
`Cargo.toml` comment beside serde_json names the floor's reason. `cargo audit` lists none of
RUSTSEC-2026-0649, -0650, -0659.

## Phases

- [x] Phase 1 — lock serde_json 1.0.157 and set its floor: `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md` (the repository has no `changes/`; one `## Unreleased` line naming the three advisories and saying output is unchanged), `docs/programmes/follow-ups/f03-serde-json-advisories.md`

## Decision log

- 2026-12-11 — The floor goes in `Cargo.toml` (`serde_json = "1.0.157"`), not
  only in `Cargo.lock`, because a `cargo install` without `--locked` and any
  future `cargo update` then cannot resolve a vulnerable version.
- 2026-12-11 — The vendored `.adr/packs/decisions.pack` refresh (d3fea90 →
  2348eb8) rides this branch as its own commit, because worktree-task's Start
  refreshes a behind pack on the task branch
  (`guidance.generated-block-rides-the-change`); it changes no greenspotter
  output. At the rebase main already carried a newer refresh (3406b5d, from
  the f05 ticket), so this branch's pack commit was dropped and main's kept.
  On the rebased tree (on aef95e5) `cargo test --locked` again passed 490, 0
  failed, 24 suites, and `cargo audit` again exited 0 with none of the three
  IDs and 3 yanked warnings; the byte comparison is from before the rebase,
  and main's change touches no serde_json code path.
- 2026-12-11 — Verification as run differs from the plan's text: the before
  build is a566998 plus the pack commit (no source change); `check --json`
  ran on scratch files with a finding (`check --json src` prints `[]`);
  `coverage --json` was added on a map with a bogus rule (Codex); a valid
  ruling file was added; `--numstat` prints `- -` because `.gitattributes`
  unsets `diff` on `Cargo.lock`, so `git diff --text` was read instead.

## Verification

- `cargo audit > /tmp/f03-audit.txt`, `$?` read bare → 0, and
  `grep -c 'RUSTSEC-2026-06\(49\|50\|59\)'` on it prints 0; the 3 yanked
  serde warnings still print and are expected → rc 0, count 0, `yanked`
  count 3 (`2>&1` into the file)
- `cargo test` → passes, no file under `tests/` changed → 490 passed, 0
  failed, 24 suites (the pre-commit gate); `git diff --stat origin/main --
  tests/` empty
- release builds of origin/main and of the branch, each writing stdout and
  stderr to `/tmp/f03-before/` and `/tmp/f03-after/`: `candidates --base
  a566998~30 --head a566998 --json`, `check --json src`, `ruling-record
  --check` and `learn --from` on copies of two greenbelay ruling files, `size
  summary` → every pair `cmp` exits 0; a mismatch is shown with `diff`
  → `diff -r` empty, rc 0, over 25 `.out`/`.err`/`.rc` files and the ruling
  copies' sha; `check` and `coverage` rc 1 with one record each, invalid
  ruling files rc 1, the rest rc 0; the two binaries differ
- `git diff --numstat origin/main -- Cargo.lock` → `2 2` (serde_json version
  and checksum; no `[[package]]` added or removed), `cargo build --locked`
  exits 0 → `git diff --text`: 2 removed, 2 added, serde_json version and
  checksum only; `cargo build --release --locked` rc 0
- `cargo +1.85.0 check --locked` (the MSRV; serde_json 1.0.157 declares
  1.71) → rc 0

## Implementation review

- implementation-review (opus): approve-with-changes; 1, 2, 3, 5 fixed in this record; 4 (pack outside Phase 1) moot: pack commit dropped at the rebase, main's 3406b5d kept. 44k, 29 s. Delta on the rebased tree: approve-with-changes, both lows fixed here. 32k, 23 s.
- backend (sonnet): approve-with-changes; 2, 3 fixed in this record; 1 (pack refresh) moot after the rebase. 31k, 15 s. Delta: approve. 31k, 9 s.
- lang:rust (sonnet): approve; 1 (comment wording) deliberate: 1.0.157 is the first release past all three, as the comment says. 35k, 8 s. Delta: approve. 35k, 7 s.

## Outcome

serde_json 1.0.157 is locked with its floor in `Cargo.toml`; `cargo audit`
lists none of the three advisories and the tool's output is byte-identical.
The yanked serde 1.0.229 warnings remain (serde 1.0.230 exists): filed as a
follow-up.

<!-- panel: repos=greenspotter reviewers=backend,lang:rust,tui,unix,codex body-sha=f4596ada9f25 -->
