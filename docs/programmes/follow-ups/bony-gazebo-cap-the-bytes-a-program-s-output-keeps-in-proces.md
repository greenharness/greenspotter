+++
type = "task"
mode = "afk"
status = "open"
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
