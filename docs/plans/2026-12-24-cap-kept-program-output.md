---
status: done
branch: prog/follow-ups/bony-gazebo-cap-the-bytes-a-program-s-output-keeps-in-proces
repos: [greenspotter]
adrs: []
ticket: greenspotter:follow-ups/bony-gazebo-cap-the-bytes-a-program-s-output-keeps-in-proces
plan-id: p-01MAK6JJ04XXM68T8YCX6P3RPK
---
# Cap kept program output

## Review panel

👉 **Decide:** none — approve if a build's last 16 KiB of stderr is enough (decided-by: agent).
📍 greenspotter · Phase 1 done · next: merge. Panel: backend, lang:rust, tui, unix (sonnet). ⚠ codex: usage limit until 2026-12-26.
**Changed by review:** ring buffer; stderr cap 1 MiB → 16 KiB; the marker is decided in `stderr_tail`.
**Verdicts:** 4 approve-with-changes, then 3 approve and 1 approve-with-changes; 1 carried; words 630 → 826 (×1.31); remove 0, merge 0.

## Picture

```
 program
   ├─ stdout ─ answer ────────> keep the first 1 GiB; more is a failure
   │           no answer ─────> keep nothing
   └─ stderr ─ build ─────────> keep the last 16 KiB, marked when cut
               answer ────────> keep the first 16 KiB
               status only ───> keep nothing
```

Every pipe is still read to its end, so no program blocks; only what is kept
is bounded.

## Goal

A program, or a leftover process holding its pipe, that never stops writing
cannot grow greenspotter's memory without limit, even under a build limit of
86400 s.

Ticket: `greenspotter:follow-ups/bony-gazebo-cap-the-bytes-a-program-s-output-keeps-in-proces`.
The map has no `## Goal anchor`.

## Non-goals

- Killing a program because it writes too much, or a configurable cap.
- The unbounded `child.wait()` after the kill: ticket hardy-ibis.
- Releasing greenspotter.

## Code review

- greenspotter: backend, lang:rust, unix (tui left out: only plain error text, no terminal UI)

## Behaviour

- What `src/process.rs` keeps of each stream is chosen by the caller's entry
  point, and the rest is read and dropped:
  - `run_status`: neither stream (both are discarded today after being held).
  - `run_status_with_stderr` (the `cli-probe` builds, the only runs with a limit
    above 30 s): nothing of stdout; the last `KEPT_STDERR_BYTES` (16 KiB) of stderr, in a
    `VecDeque` that drops from the front, so a full buffer is not shifted on
    every read.
  - `run`, `run_bytes`, `run_with_input`: the first `KEPT_ANSWER_BYTES` (1 GiB)
    of stdout and the first `KEPT_STDERR_BYTES` of stderr, whose first line is
    what a failure shows.
- `launch` takes what to keep of each stream; `run_fed` takes the answer's cap,
  which the entry points pass.
- A build's stderr comes back with the number of bytes dropped before it.
  `stderr_tail` still shows the last 20 lines, now of at most 16 KiB, so one huge
  line cannot scroll the message away. When the oldest kept line is among those
  shown and bytes were dropped, ``[<N> earlier bytes of stderr dropped]`` stands
  above them.
- An answer over its cap is never returned cut, since callers parse it: a
  program that exits 0 after printing more is a `Failure::Failed`,
  `` `<program>` printed more than 1024 MiB, the most greenspotter keeps ``,
  which each caller treats like any other `Failed`: most exit 3; `sync/go.rs`
  reports it as not verified, `sync/typescript.rs` tries its next sample, and the
  `.ok()` callers in `check.rs` and `cli_probe.rs` take their fallback. A non-zero exit, a timeout and a held
  pipe keep their messages and statuses.
- The `holds-until:` marker on `drain` and the "very long text" comment in
  `stderr_tail` are removed; the module doc states the caps.
- `docs/formats.md` states the build stderr cap with its marker, and the answer cap
  with its message; one release note.

## Phases

- [x] Phase 1 — bound what each stream keeps: `src/process.rs`,
  `src/cli_probe.rs`, `tests/cli_probe.rs`, `docs/formats.md`, `CHANGELOG.md`

## Decision log

- 2026-12-24 — stderr keeps a tail with a marker, not a silent drop: a build's
  cause is at its end. 16 KiB is 20 lines of 800 bytes, and bounds what is shown
  as well as what is kept (decided-by: agent, ADR-0080).
- 2026-12-24 — an over-long answer fails instead of being truncated: a cut
  `git cat-file --batch` would parse as a smaller or broken tree. 1 GiB is
  assumed far above any real answer (not measured); a repository that exceeds it
  now gets an error naming the cap (decided-by: agent, ADR-0080).
- 2026-12-24 — the vendored `.adr/packs/decisions.pack` was behind, so its refresh
  rides this branch as its own commit, as worktree-task's Start asks.
- 2026-12-24 — `run_fed` takes only the answer's cap, not two `Keep` values: no
  caller can then ask for a cut answer (implementation review).

## Verification

Observed on 2026-12-24 (macOS). `cargo test` passed whole in the relais run
(run-6635a1c84aa72-119b5, accepted), fmt and clippy clean. Each unit and
`tests/cli_probe.rs` item below has its test, and passes. The hand checks ran
the debug binary, against the installed v0.24.0:

| hand check | expected | v0.24.0 | this change |
|---|---|---|---|
| build `yes >&2`, 5 s limit | exit 3, under 50 MiB | exit 3, 6232 MB | exit 3, 2.9 MB |
| build `yes`, 5 s limit | exit 3, under 50 MiB | exit 3, 1075 MB | exit 3, 2.8 MB |
| fake `git` printing 1 GiB + 1 byte, `candidates --base main` | exit 3 naming 1024 MiB | not run | exit 3, "`git` printed more than 1024 MiB, the most greenspotter keeps", 1076 MB peak |

- Unit, small caps on an in-memory stream: a tail keeps the last bytes and
  counts the dropped ones; a head keeps the first; `Nothing` keeps none; at the
  cap exactly nothing is dropped; the buffer never holds more than the cap.
- Unit, a real `/bin/sh` that writes 3 MiB to stderr through
  `run_status_with_stderr` → at most 16 KiB kept, the exact count dropped, and the
  program's last line at the end.
- Unit, through `run_fed`, an answer over a small cap with exit 0 → `Failed` with
  the message; with a non-zero exit → the existing `failed (<status>): <first line>`.
- Unit, through `run`: a first line, then 1 MiB more on stderr, exit 1 → the
  message shows that first line.
- Unit, `stderr_tail`: 20 kept lines with bytes dropped → the marker and 20
  lines; 21 kept lines → no marker; nothing dropped → no marker.
- `tests/cli_probe.rs`: a build that prints one 2 MiB line to stderr and exits 1
  → exit 3, the marker, and under 20 KiB of stderr in all; the existing held-pipe,
  timeout and failing-build tests pass unchanged.
- By hand, the real answer cap: a fake `git` on `PATH` that prints 1 GiB + 1 byte
  → exit 3 naming 1024 MiB.
- By hand: a build that runs `yes >&2`, and one that runs `yes`, each under a 5 s
  limit → exit 3, and peak
  resident memory from `/usr/bin/time -l` under 50 MiB, against hundreds of MiB
  before the change.

## Implementation review

- implementation-review (opus): approve-with-changes, then Delta approve-with-changes; its one plan wording fix is made here (78k + 34k tokens, 46 s + 25 s).
- backend: approve (56k, 54 s).
- lang:rust: approve-with-changes, then approve; `run_fed` takes only the answer's cap (55k + 18k, 31 s + 10 s).
- unix: approve (45k, 36 s).
- deliberate: `stderr` and `dropped` stay two fields of `EndedWithStderr`; two fields and one consumer need no struct.

## Outcome

A program that never stops writing no longer grows greenspotter's memory without
limit. The one other `holds-until:` wait in `src/process.rs`, the
`child.wait()` after the kill, is ticket hardy-ibis.

## Full reviews (reference)

- backend (37k, 54 s; round 2 37k, 47 s): approve-with-changes twice. Carried into implementation: the hand check of the 1 GiB cap runs `greenspotter candidates`.
- lang:rust (41k, 80 s; round 2 27k, 18 s): approve-with-changes, then approve.
- tui (24k, 28 s; round 2 15k, 12 s): approve-with-changes, then approve. Rejected: arguments and directory in the over-cap message; sibling messages name only the program.
- unix (35k, 60 s; round 2 17k, 14 s): approve-with-changes, then approve.
- codex: did not run (usage limit until 2026-12-26).
- Growth past ×1.25 is kept: the additions are the checks and caller facts the reviewers asked for.

<!-- panel: repos=greenspotter reviewers=backend,lang:rust,tui,unix body-sha=90538abc47ea -->
