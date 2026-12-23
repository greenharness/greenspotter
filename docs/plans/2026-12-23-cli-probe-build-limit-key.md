---
status: done
branch: prog/follow-ups/f10-cli-probe-build-limit
repos: [greenspotter]
adrs: []
ticket: greenspotter:follow-ups/f10-cli-probe-build-limit
plan-id: p-01MAGE4MBNQJTX92QMJVXC7WSX
---
# cli-probe build limit key

## Review panel

👉 **Decide:** none — a per-program `build_timeout_seconds`, default 600 s (decided-by: agent).
📍 greenspotter · 1 phase · next: implement. Panel: backend, lang:rust, tui, unix, architect, po (sonnet), codex.
**Changed by review:** rejected values and the build line are shown; greengate's rules are not restated; one phase.
**Verdicts:** 5 approve-with-changes, 1 approve at round 2; 2 carried (Codex); words 479 → 709 (×1.48, fixes).
📄 Full reviews: [sidecar](2026-12-23-cli-probe-build-limit-key.reviews.md)

## Picture

```
 greenspotter.toml                 greenspotter cli-probe
 [[cli.programs]]
   build ------------------------> cargo build --> done? --> run checks
   build_timeout_seconds --------> kill after N s (600 when absent)
```

The build used to be killed after a fixed 600 s; after this plan a declared
program can set that limit, and 600 s stays the default.

## Goal

A repository whose cold debug build outlasts 10 minutes on a loaded host can
raise the `cli-probe` build limit in its own `greenspotter.toml`.

Ticket: `greenspotter:follow-ups/f10-cli-probe-build-limit`. The map has no
`## Goal anchor`.

## Non-goals

- Reusing a `target/debug` binary without building. `build` is any argv, so
  greenspotter cannot tell whether a binary is current; `cargo build` already
  reuses a current `target/` and returns in seconds.
- Changing which pushes run the gate (ticket f09).
- Changing the 10 s probe limit or the 60 s warm-up limit.
- Changing greengate's own limits.
- Releasing greenspotter, or setting the key in any repository: the ticket
  report lists both as one follow-up (release, then relais sets the key and
  records a cold-build run on a loaded host).
- Rejecting unknown keys in `cli.programs`: a misspelled key is ignored and
  the limit stays 600 s; the timeout message names the correct key.

## Code review

- greenspotter: backend, lang:rust, unix (tui left out: only plain error, progress and help text, no terminal UI)

## Behaviour

- `[[cli.programs]]` takes an optional `build_timeout_seconds`, an integer from
  1 to 86400. Absent, the limit is 600 s as today.
- Another value (0, negative, larger, not an integer) exits 3 before any build:
  ``<file>: cli.programs entry <i>: `build_timeout_seconds` must be an integer
  from 1 to 86400, got <value>``, the value being the integer, the quoted
  string (`"900"`) or the TOML type name, with no new dependency feature.
- A build that passes its limit has its direct child killed (as today, its
  descendants are not) and the probe exits 3. The message reads
  ``the build of `<name>` did not finish within <N> s; to allow longer, set
  `build_timeout_seconds` on cli.programs entry <i> in <file>``, then the
  stderr tail as today, which is empty if a descendant still holds stderr open.
- Before each build, one line goes to stderr:
  ``cli-probe: building `<name>` (limit <N> s)``. PASS/FAIL stdout is unchanged.
- An older greenspotter ignores the key and keeps 600 s.
- A limit above greengate's total ceiling (1 h by default) does not lengthen
  the pre-push gate: greengate stops the check first, and that hour covers all
  entries' builds and probes together. The gate runner's own limits apply on top of
  the key, and the key does not change them; the docs say that, without
  restating greengate's rules.

## Phases

- [x] Phase 1 — the key, its validation, the message and the help text
  (build limit and exit 3 lines), with tests, docs and the ticket record:
  `src/cli_probe.rs`, `tests/cli_probe.rs`, `docs/formats.md`, `CHANGELOG.md`,
  `docs/programmes/follow-ups/f10-cli-probe-build-limit.md`

## Decision log

- 2026-12-23 — A config key, not binary reuse, because reuse needs a staleness
  rule that would repeat cargo's and could probe an old binary.
  decided-by: agent (ADR-0080)
- 2026-12-23 — Per `[[cli.programs]]` entry, not per file or environment
  variable, because the build it bounds is declared there.
- 2026-12-23 — At N = 86400 the timeout message says the entry already uses the
  maximum instead of advising a raise (Codex, carried into implementation).
- 2026-12-23 — The branch also refreshes `.adr/packs/decisions.pack` with
  `greentopo add`, because the vendored pack was behind (worktree-task Start).

## Verification

- A program with `build = ["/bin/sleep", "30"]` and a 1 s limit, in a test and
  with the built binary in a scratch directory → exit 3 well under 30 s, stderr
  names the program, "within 1 s", the entry and the key, after the
  `cli-probe: building` line; stdout does not carry that line.
- 0, -1, 86401, `1.5` (reported as `float`) and `"900"` in entry 2, entry 1's build being `exit 7` → exit 3
  naming entry 2, the key and the rejected value, not a failed build.
- An entry without the key parses to 600 s, and entries with 1, 900 and 86400
  parse to those limits (unit tests).
- A key of 900, larger than the build's time → the five checks pass and
  stderr has ``cli-probe: building `<name>` (limit 900 s)``, printed from the
  same `Duration` the build is run with.
- `greenspotter cli-probe --help` → says `build_timeout_seconds`, default
  600 s, range 1 to 86400, in place of "10 minute limit"; no line over 80
  columns (test).

Observed on 2026-12-23, on the final code tree:

- `cargo test --test cli_probe --test cli --bin greenspotter` → pass (38.9 s);
  it holds the rejected-value, parsed-limit, 900, three-entry, message and help
  tests above.
- Built binary, scratch directory, `sleep 30` build, limit 1 s → exit 3 after
  1 s, 0 bytes on stdout, stderr `cli-probe: building `slow` (limit 1 s)` then
  the timeout message naming entry 1 and the key.
- Pre-commit gates → 27 checks pass on the code commits.

## Implementation review

- implementation-review: approve-with-changes, then two deltas; names, records, docs wording fixed; 146k tokens.
- backend: approve-with-changes (docs sentence added), Delta approve; 85k tokens, 43 s.
- lang:rust: approve-with-changes (`{text:?}`, `map_or`), Delta approve; 73k tokens, 31 s.
- unix: approve; 56k tokens, 25 s. Its SIGTERM and open-pipe notes predate this change.

## Outcome

The key shipped as planned. The relais run hit its wall-time budget while queued
for host slots; its candidate was complete and was committed by hand.

<!-- panel: repos=greenspotter adds=contract reviewers=backend,lang:rust,tui,unix,architect,po body-sha=f45ed232f9f1 -->
