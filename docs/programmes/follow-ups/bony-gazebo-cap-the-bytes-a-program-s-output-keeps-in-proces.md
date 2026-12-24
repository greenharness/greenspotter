+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greenspotter"]
+++
# cap the bytes a program's output keeps in process.rs

## Question

`src/process.rs` keeps every byte a program writes to stdout and stderr. A
program, or a leftover process that holds the pipe, that never stops writing
can grow greenspotter's memory until the build limit, which can be 86400 s.
Cap the kept bytes, and decide what happens to the excess (drop it, or keep a
truncated tail with a marker). This predates the change in social-crown
(greenspotter#114) and is marked `holds-until:` in the code.

## Look at

- `src/process.rs`: the output capture, and the `holds-until:` marker beside it.
- The `PipeHeld` and `TimedOut` paths added by greenspotter#114.

## Answer looks like

A cap on the kept output with a named constant, a test that writes past the
cap and checks the memory bound and the marker, and the existing exit statuses
unchanged. The `holds-until:` marker is removed.

## Resolution

gist: `src/process.rs` keeps at most 16 KiB of a program's stderr and 1 GiB of an answer; the rest is read, counted and dropped.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/bony-gazebo-cap-the-bytes-a-program-s-output-keeps-in-proces.md

Every pipe is still read to its end, so no program blocks on a full one. What is
kept depends on what the caller uses:

- a `cli-probe` build, the only run whose limit can reach 86400 s: nothing of
  stdout, and the last 16 KiB of stderr (`KEPT_STDERR_BYTES`). When the lines
  shown start at the cut, `[<N> earlier bytes of stderr dropped]` stands above
  them;
- a run judged by its exit status alone: nothing;
- a run whose stdout is the answer: its first 1 GiB (`KEPT_ANSWER_BYTES`) and the
  first 16 KiB of stderr. A longer answer is a failure naming the cap, never a
  cut answer, because callers parse it.

A build running `yes >&2` for 5 s took 6.2 GB of memory in v0.24.0 and takes
2.9 MB now. Exit statuses are unchanged. The `holds-until:` marker is removed.
