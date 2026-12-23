---
status: done
branch: prog/follow-ups/social-crown-a-build-holding-its-pipes-open-reads-as-timed-ou
repos: [greenspotter]
adrs: []
ticket: greenspotter:follow-ups/social-crown-a-build-holding-its-pipes-open-reads-as-timed-ou
plan-id: p-01MAHFMWCV7K4TE774VTK4HHJ0
---
# Held pipe is not a timeout

## Review panel

👉 **Decide:** none — an exited program with a held pipe gets its own ending (decided-by: agent).
📍 greenspotter · Phase 1 done · next: merge. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** partial stderr is kept; one shared pipe end; a writing holder cannot extend the wait.
**Verdicts:** 4 approve-with-changes round 1, 1 approve at round 2; 6 carried; words 440 → final (see diff).

## Picture

```
 exit seen ──> pipes closed by max(limit, exit+1s)? ── yes ──> Exited
                        └── no ──> PipeHeld       (today: TimedOut)
 still running at the limit ──> killed ──> TimedOut
```

A program that exited but whose output is still held open stops being reported
as one that ran past its limit.

## Goal

The person whose `cli-probe` build leaves a background process holding its
stdout or stderr is told that, not told to raise `build_timeout_seconds`.

Ticket: `greenspotter:follow-ups/social-crown-a-build-holding-its-pipes-open-reads-as-timed-ou`.
The map has no `## Goal anchor`.

## Non-goals

- Killing the process that holds the pipe, or signalling a process group.
- Changing any exit status or any limit: a held pipe stays a failure.
- Releasing greenspotter.

## Code review

- greenspotter: backend, lang:rust, unix (tui left out: only plain error text, no terminal UI)

## Behaviour

- `process` tells two endings apart: still running at the deadline (`TimedOut`,
  as today), and exited with stdout or stderr still open at the deadline
  (`PipeHeld`, with the exit status and the stderr read by then).
- A `cli-probe` build ending in `PipeHeld` exits 3 with
  ``the build of `<name>` exited (<status>), but a process it left running still
  held its output open at the <N> s limit; redirect that process's output and
  stop the one still running (cli.programs entry <i> in <file>)``, then the
  stderr tail. A non-zero status says `failed` in place of `exited`.
- A `cli-probe` check ending in `PipeHeld` exits 3 with ``<command>` exited
  (<status>), but a process it started still held its output open after 10 s;
  redirect that process's output and stop the one still running``.
- The git-question path (`size`) and `process::run*` say ``<command>` exited
  (<status>), but a process it started still held its output open`` in place of
  "did not answer".
- The stderr of a `PipeHeld` is what was read by then, closed or not: the drain
  appends chunks to a shared buffer and signals once at end of stream; the reader
  waits for that signal until the shared end, then takes the buffer once, so a
  process that keeps writing cannot extend the wait. Taking the buffer ends
  retention: the drain keeps nothing it reads afterwards.
- Both pipes share one end, `max(start + limit, exit + 1 s)`, fixed when the
  exit is seen, so a slow read is not reported as a held pipe and the 1 s is
  never paid twice. The `process` module doc says so.
- The exit 3 text in `cli-probe`'s usage also names output held open.
- `docs/formats.md` describes the new message in place of "counts as an
  unfinished build"; `CHANGELOG.md` gets one `## Unreleased` line.

## Phases

- [x] Phase 1 — tell the two endings apart and say which: `src/process.rs`,
  `src/cli_probe.rs`, `src/size/mod.rs`, `src/greentopo.rs`, `tests/cli_probe.rs`,
  `docs/formats.md`, `README.md`, `CHANGELOG.md`

## Decision log

- 2026-12-23 — a new `PipeHeld` ending, not a flag on `TimedOut`, so every
  `match` must answer it (decided-by: agent, ADR-0080).
- 2026-12-23 — rebased onto the v0.24.0 release; the note moved from that
  released section to a new `## Unreleased`.

## Verification

Observed on 2026-12-23 (macOS): `cargo test --locked` passed, no failure, at a
load average between 20 and 45; fmt and clippy clean. By hand, the debug binary
on a scratch `greenspotter.toml` with a 3 s limit.

- Phase 1: a build `echo boom >&2; sleep 60 & exit 0` with a 5 s limit → exit 3,
  the held-output message with the entry, `boom`, no `build_timeout_seconds`,
  under 30 s; with `exit 7` it says `failed` → both tests pass; by hand
  (`sleep 21`), exit 3 after 3 s for each, with that text
- Phase 1: a build whose holder writes a line every 0.1 s without end, 5 s limit
  → exit 3, the held-output message, under 30 s → test passes
- Phase 1: a build past its limit still gets "did not finish" → the existing test
  passes; by hand (`sleep 21`), exit 3 after 3 s, naming `build_timeout_seconds`
- Phase 1: unit tests without sleeping: the shared pipe end (early exit → the
  limit; exit near, at or past it → exit + 1 s); `exit_one_means_no` on
  `PipeHeld`; the check message → pass
- Phase 1: the `src/greentopo.rs` held-pipe test (`process::run`) gets the
  held-output message → passes
- Phase 1: a `cli-probe` check whose program leaves `sleep 21` running → by hand,
  exit 3 after 10 s, "`./demo -h` exited (exit status: 0), but a process it
  started still held its output open after 10 s; redirect that process's output …"

## Implementation review

- implementation-review: approve-with-changes, then Delta approve-with-changes, plan edits only, made here (103k + 44k tokens, 46 s + 48 s).
- backend: approve-with-changes, then approve; test limits widened, two `holds-until:` comments (73k + 26k, 59 s + 18 s).
- lang:rust: approve-with-changes, then approve; two comments corrected (67k + 21k, 45 s + 13 s).
- unix: approve-with-changes, then approve; README exit 3 line (57k + 21k, 36 s + 12 s).

## Outcome

A held pipe has its own ending and message; a build past its limit reads as
before. Two limits older than this change stay, each with a `holds-until:`
comment in `src/process.rs`: no byte cap on retained output, and an unbounded
`child.wait()` after the kill.

## Full reviews (reference)

- backend (37k, 72 s; round 2 32k; final 20k): approve-with-changes. Carried: raise the `src/greentopo.rs` test limit to 2 s; add the unit case "exit less than 1 s before the limit → exit + 1 s".
- lang:rust (36k, 71 s; round 2 30k): approve-with-changes; applied.
- tui (31k, 37 s; round 2 23k): approve. Carried: say `, and` in place of `, but` after `failed`.
- unix (38k, 42 s; round 2 29k): approve-with-changes; applied.
- codex: approve-with-changes. Applied: retention ends when the buffer is taken. Carried as follow-ups, both older than this plan: a byte cap on retained stderr; a bounded `child.wait()` after the kill. Carried into implementation: the new held-pipe tests bound their own wait.

<!-- panel: repos=greenspotter reviewers=backend,lang:rust,tui,unix,codex body-sha=548f7067a8bd -->
