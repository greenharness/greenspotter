+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# bound the child.wait() after the kill in process.rs

## Question

After greenspotter kills a timed-out program, `src/process.rs` calls an
unbounded `child.wait()`. A program stuck in the kernel (uninterruptible
sleep) never exits, so greenspotter blocks forever. Bound the wait, and decide
what is reported when the process still has not exited. This predates the
change in social-crown (greenspotter#114) and is marked `holds-until:` in the
code.

## Look at

- `src/process.rs`: the kill path and the `child.wait()` after it, and the
  `holds-until:` marker beside it.
- The `TimedOut` path, for the exit status a stuck child should produce.

## Answer looks like

A wait with a finite bound (a named constant) after the kill, a test whose
child ignores or delays the kill and checks that greenspotter returns within
the bound with a message naming the stuck process, and the existing exit
statuses unchanged. The `holds-until:` marker is removed.
