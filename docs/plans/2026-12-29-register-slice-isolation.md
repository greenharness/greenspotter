---
status: done
branch: prog/vertical-slices/blond-candy-register-slice-isolation-in-greenspotter-rules-m
repos: [greenspotter]
adrs: [decisions:ADR-0125]
ticket: decisions:vertical-slices/blond-candy-register-slice-isolation-in-greenspotter-rules-m
plan-id: p-01MB1KMFJPKBC391DMJMRH5VBD
---
# Register slice isolation in the rules map

## Review panel
📍 greenspotter · 2 phases · 1 release · 529 words · next: Phase 1. Panel: backend, lang:rust, lang:typescript, tui, unix (sonnet-5-6), codex: approve-with-changes.
**Verdicts:** 3 approve-with-changes, 2 approve; 3 carried; words 402 → 529 (×1.32).
👉 **Decide:** none; approve if the older-pack exit 3 is acceptable.
**Changed by review:** missing-statement test, error remedy, publish checks.
📄 Full reviews: [sidecar](2026-12-29-register-slice-isolation.reviews.md)

## Goal
Goal served, copied from the programme map, G2: "greenspotter can express and check slice isolation in a repository's contract."
greentopo now holds `architecture.slice-isolation` (ADR-0125). `greenspotter coverage` checks the rule has its mechanism, and a slice finding prints greentopo's statement instead of greenspotter's stand-in. Released as the next minor version.

## Picture
```
before:  finding -> statement: greentopo, else SLICE_RULE_STATEMENT
after:   finding -> statement: greentopo only (none: exit 3, as any rule)
```

The picture shows the fallback going away: a slice finding takes its statement from greentopo like every other rule.

## Non-goals
- No change to what the slice check detects, to its detail lines or to the contract format.
- No consumer repository is changed: duro-app adopts slices in its own tickets.

## Code review
- greenspotter: backend, lang:rust, unix, tui (lang:typescript left out: only package.json version fields)

## Behaviour
- `greenspotter check` prints greentopo's statement for a slice finding.
- A repository that declares `[[architecture.slices]]` but whose corpus lacks the rule (a decisions pack older than ADR-0125) gets exit 3 when it has a slice finding. That run prints no findings at all, those of other rules included. stderr names the rule and the remedy: `greentopo has no statement for rule` ends with `refresh the repository's rule packs with greentopo add`. The CHANGELOG says so.
- `greenspotter coverage` is green in this repository with the refreshed pack.

## Phases
- [x] Phase 1: refresh the vendored pack in `.adr/packs/decisions.pack` (`greentopo add`); add the `architecture.slice-isolation` entry (exact mechanism and what it misses) to `map/rules.toml`; drop `SLICE_RULE_STATEMENT` and its `holds-until` fallback in `src/check.rs`, and end the missing-statement error with its remedy; in `tests/check_contract_typescript.rs` give the fake greentopo a statement for the rule and assert a finding prints it, and add a test whose fake lacks it: exit 3, empty stdout, stderr naming the rule and the remedy (it fails while the fallback is in place); replace the stand-in sentence in `docs/formats.md` with what now happens (no statement: no findings printed, exit 3).
- [x] Phase 2: the next minor version (the sibling ticket steep-guava releases in the same repository; whoever lands second takes the next number; identical bumps merge without conflict, so after rebasing and before the merge, the tags on origin and the version on `origin/main` must both be lower than this one) in `Cargo.toml`, `Cargo.lock`, `npm/eslint-config/package.json`, `npm/eslint-config/package-lock.json`; entry in `CHANGELOG.md`. After the merge, tag the merge commit and check the published release.

## Decision log
- 2026-12-29: the remedy reads `refresh the rule pack with: greentopo add <source>` and says where `<source>` and the rule state are read, not the wording quoted under Behaviour (review).
- 2026-12-29: minor version, not patch, because a repository with a slices contract and an older pack now exits 3 on a finding.

## Verification
- Phase 1, `CI=1 cargo test` with ast-grep 0.51.0 (the pinned version) -> passes, the missing-statement test included (`check` and `layers explain`).
- Phase 1, `greenspotter coverage` from the branch -> before the map entry, exit 1 `exact class has no mechanism in the map`; after, exit 0.
- Phase 1, `check` on a scratch sliced repository, real greentopo, refreshed pack -> exit 1, prints the pack's statement.
- Phase 1, same repository with the pack of commit `009dcdbc` -> exit 3, stderr names the rule and the remedy; after the named `greentopo add` with the pack's source, exit 1.
- Phase 2, before the push: the built binary prints `greenspotter 0.26.0`; newest tag `v0.25.0` and `origin/main` at 0.25.0. The release run and published packages are checked after the merge, on the tag.

## Implementation review
- implementation-review: approve-with-changes, then Delta the same, 3 plan-only findings fixed here (95k+22k, 35s+19s).
- backend: approve-with-changes, both fixed, Delta approve (71k+15k). lang:rust: approve (49k).
- unix: approve-with-changes, help text fixed, Delta approve (64k+15k).
- tui: approve-with-changes, both fixed, Delta approve (61k+14k).

<!-- panel: repos=greenspotter adds= reviewers=backend,lang:rust,lang:typescript,tui,unix body-sha=8f2b377f7e2e -->
