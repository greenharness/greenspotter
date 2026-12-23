---
status: active
branch: prog/follow-ups/social-crown-a-build-holding-its-pipes-open-reads-as-timed-ou
repos: [greenspotter]
adrs: []
ticket: greenspotter:follow-ups/social-crown-a-build-holding-its-pipes-open-reads-as-timed-ou
plan-id: p-01MAHFMWCV7K4TE774VTK4HHJ0
---
# Held pipe is not a timeout

## Review panel

👉 **Decide:** none — an exited program with a held pipe gets its own ending (decided-by: agent).
📍 greenspotter · 1 phase · next: implement. Panel: backend, lang:rust, tui, unix (sonnet), codex.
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

- [ ] Phase 1 — tell the two endings apart and say which: `src/process.rs`,
  `src/cli_probe.rs`, `src/size/mod.rs`, `src/greentopo.rs`, `tests/cli_probe.rs`,
  `docs/formats.md`, `CHANGELOG.md`

## Decision log

- 2026-12-23 — a new `PipeHeld` ending, not a flag on `TimedOut`, so every
  `match` must answer it (decided-by: agent, ADR-0080).

## Handoff

2026-12-23 stopped for a Mac restart, asked by the person.

- Phase 1 is written but NOT verified and NOT committed: it is staged in the
  worktree `greenspotter-wt-social-crown` (7 files). The commit was stopped
  while clippy queued for a host slot. A copy is relais run
  `run-6634cc424c59f-18188` (`candidate-latest.patch` under
  `~/.local/state/relais/runs/`).
- Before committing, in `tests/cli_probe.rs` replace `yes >&2 & exit 0` with a
  slow endless writer (`while :; do echo x >&2; sleep 0.1; done & exit 0`):
  `yes` makes the probe buffer a very large amount of stderr.
- Leftovers to file at the end: a byte cap on retained stderr; a bounded
  `child.wait()` after the kill in `src/process.rs`.
- The first worker hit its 20 min wall time. Verify run
  `run-6634d0d3b8f6c-16293` was cancelled while queued for a host slot: no
  check has passed on the candidate.
- Next: commit the staged files, run fmt, clippy and `cargo test`; then worktree-task F2 to F9
  (verification rows, ticket Resolution, implementation review with backend,
  lang:rust and unix, land, merge).

## Verification

- Phase 1: a build `sh -c 'echo boom >&2; sleep 5 & exit 0'` with a 1 s limit
  → exit 3, the held-output message with the entry, `boom`, no
  `build_timeout_seconds`, well under 5 s; with `exit 7` it says `failed` →
  pending
- Phase 1: a build `sh -c 'yes >&2 & exit 0'` with a 1 s limit → exit 3, the
  held-output message, well under 5 s → pending
- Phase 1: the existing test of a build past its limit still gets "did not
  finish" → pending
- Phase 1: unit tests without sleeping: the shared pipe end (early exit → the
  limit; exit at or past it → exit + 1 s); `exit_one_means_no` on `PipeHeld`;
  the check message → pending
- Phase 1: the `src/greentopo.rs` held-pipe test (`process::run`) gets the
  held-output message → pending

## Outcome

## Full reviews (reference)

- backend (37k, 72 s; round 2 32k; final 20k): approve-with-changes. Carried: raise the `src/greentopo.rs` test limit to 2 s; add the unit case "exit less than 1 s before the limit → exit + 1 s".
- lang:rust (36k, 71 s; round 2 30k): approve-with-changes; applied.
- tui (31k, 37 s; round 2 23k): approve. Carried: say `, and` in place of `, but` after `failed`.
- unix (38k, 42 s; round 2 29k): approve-with-changes; applied.
- codex: approve-with-changes. Applied: retention ends when the buffer is taken. Carried as follow-ups, both older than this plan: a byte cap on retained stderr; a bounded `child.wait()` after the kill. Carried into implementation: the new held-pipe tests bound their own wait.

<!-- panel: repos=greenspotter reviewers=backend,lang:rust,tui,unix,codex body-sha=548f7067a8bd -->
