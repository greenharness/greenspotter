---
status: done
branch: prog/follow-ups/lofty-river-release-the-cli-probe-build-limit-and-set-it-in
repos: [greenspotter, relais]
adrs: []
ticket: greenspotter:follow-ups/lofty-river-release-the-cli-probe-build-limit-and-set-it-in
plan-id: p-01MAHFTKT02APKV6KSE7YPHP1S
---
# Release the cli-probe build limit and set it in relais

## Review panel

👉 **Decide:** none — a ticket plan, approved with the programme (decided-by: agent, ADR-0080).
📍 greenspotter, relais · 3 phases · 2 releases · next: Phase 1. Panel: backend, rust, typescript, tui, unix (sonnet), codex.
**Changed by review:** npm lock in the bump; release dry run before the tag; second cold run at the committed limit, capped at 9000.
**Verdicts:** 9 approve-with-changes; 6 carried; words 523 → 770 (×1.47, kept: each protects tag or measure).
📄 Full reviews: [reviews](2026-12-23-release-cli-probe-build-limit.reviews.md)

## Picture

```
main (key merged, unreleased)
   │ 1. version PR, tag v0.24.0 ──► GitHub release, tap, npm
   ▼
this host: brew 0.22.1 ──2──► 0.24.0  (runs relais's pre-push gate)
   │ 3. cold, timed `greenspotter cli-probe` in a new relais worktree
   ▼
relais greenspotter.toml: build_timeout_seconds = <from the measure>
   │ 4. ticket Resolution (greenspotter PR)
```

The key reaches relais only after a release and a host upgrade, and its value
comes from a measured cold build.

## Goal

`build_timeout_seconds` is merged (greenspotter#105) but no release holds it
and no repository sets it, so the loaded-host failure still happens. Release
it, set it in relais, and record one cold build on a loaded host.

## Phases

- [x] Phase 1 — release greenspotter v0.24.0: `Cargo.toml`, `Cargo.lock`, `npm/eslint-config/package.json`, `npm/eslint-config/package-lock.json`, `CHANGELOG.md`
- [x] Phase 2 — upgrade the host, measure, set the limit in relais: `greenspotter.toml`
- [x] Phase 3 — close the ticket: `docs/programmes/follow-ups/lofty-river-release-the-cli-probe-build-limit-and-set-it-in.md`

Phase 1 bumps what the release guard compares, plus `Cargo.lock` and the npm
lock (both version fields, which no check reads), and heads the Unreleased notes
`## v0.24.0`. Minor, not patch: a new config key and a stricter shell ratchet
(ADR-0121). PR, merge on green, dry-run the release on the merge commit (`gh
workflow run release.yaml --ref main`: nothing published) and require success,
then tag that commit and land the tag. Done when the release has its four
archives and `SHA256SUMS`, and the tap and npm jobs concluded `success`. A
failed or unstarted job is rerun alone (`gh run rerun --failed`); the tag never
moves, and a fix that needs a commit ships as v0.24.1.

Phase 2, after the tap job succeeded, runs `brew update && brew upgrade
fredericrous/tap/greenspotter` once, and stops unless `greenspotter --version`
prints 0.24.0. In a new relais worktree (no `target/`, so the build is cold) it
sets `build_timeout_seconds = 86400` uncommitted and times `greenspotter
cli-probe`, with `uptime` before and after and the cargo job count. The run is
in the background, output and exit status logged, since the build prints nothing
until it ends. An aborted run is signalled by process group and its `target/`
removed before measuring again. The 1-minute load must be at least 24 (twice the
cores), else the record says no loaded measure was taken. If a probe invocation
times out after the build finished, the wall time still counts and the run is
repeated for the exit 0. It commits the key as three times that wall time,
rounded up to the next 600, never below 1800 nor above 9000 (greengate's 3 h
ceiling kills only the probe and orphans the build; a capped value is said in
the Resolution). The comment beside it gives the measure, load and date, and
says the build is silent after its `building` line. Then a second cold, loaded
`cli-probe` run (new worktree, the committed value) must exit 0, its time and
margin recorded; else the ticket stays open and the 9000 cap is not raised.
relais gets a pointer plan naming this ticket; PR, merge on green. relais CI
pins greenspotter 0.22.1 for `check` and `sync`; that binary ignores the unknown
key, so the pin stays.

Phase 3 writes the Resolution, `status = "closed"` and the `gist:` line; PR,
merge.

## Handoff

2026-12-23: stopped for a Mac restart (asked by a peer session on the person's behalf).

- Done: plan and review panel; version bump to 0.24.0 committed (rebased onto 42d853c, then the help-wrap note added on review).
- Not done: no PR, no dry run, no tag, no release. The release has reached no step on origin.
- Local `cargo test` did not run (no host slot); CI covers it.
- relais worktree `../relais-wt-lofty-river` exists on the same branch name, with no commits.
- The branch is NOT pushed: `amont land` was refused (behind origin/main, and no implementation review of this tree; none was started because of the stop).
- 2026-12-23, resumed by a relaunch: rebased, F4b implementation review run (approve-with-changes: a missing help-wrap note, applied), then `amont land`, the PR and Phase 1 from "merge on green".

- 2026-12-23, later: Phase 1 done (greenspotter#112, v0.24.0 released, every
  job `success`; two macOS builds needed one rerun each, never started). Phase 2:
  relais sets 1800 and pins 0.24.0 (relais#1327; departs from the pin non-goal:
  `make lint-tools` requires the exact version, so the host upgrade broke local lint); three cold runs exit 0 in 212, 209 and 174 s
  (a fourth, after the merge, in 206 s),
  none at load 24 or more at both ends, so Phase 3 waits (ticket `## Handoff`).
- 2026-12-24: loaded cold run in relais at origin/main c49978c0f, load 73.2 →
  33.3, exit 0 in 248 s at limit 1800 (margin 1552 s); 1800 kept, ticket closed.

## Verification

| input | expected |
|---|---|
| `cargo test --locked` at 0.24.0 | exit 0 |
| `release.yaml` dry run on the merge commit, before the tag | guard, four builds, checksums `success`; publish jobs skipped |
| v0.24.0 release run | every job `success` |
| `greenspotter --version` after upgrade | `greenspotter 0.24.0` |
| cold `cli-probe` in relais | exit 0; stderr names the limit; wall time recorded |
| cold `cli-probe` with the committed value | exit 0; stderr names that limit; time and margin recorded |
| 0.22.1 `greenspotter check .` on the edited relais tree | exit 0 (relais CI) |

## Non-goals

- Changing when the gate runs (f09, greenspotter's own pack line).
- The other cli-probe follow-ups (social-crown, gentle-charm).
- Bumping relais CI's greenspotter pin.

## Code review
- greenspotter: none — version strings and release notes only, no code change (backend, lang:rust, lang:typescript, unix, tui left out: nothing to read beyond the bump)
- relais: none — one config key and its comment (backend, lang:rust, unix, tui, architect left out: no code change)

<!-- panel: repos=greenspotter,relais reviewers=backend,lang:rust,lang:typescript,tui,unix body-sha=1389b2e122ff -->
