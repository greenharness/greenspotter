+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# a build holding its pipes open reads as timed out

## Question

Filed by the fold of [f10](f10-cli-probe-build-limit.md) (greenspotter#105).
In `src/process.rs`, a program that exits while a descendant still holds its
stdout or stderr open past the deadline is returned as `TimedOut`. For a
`cli-probe` build, the message then says the build did not finish and advises
raising `build_timeout_seconds`, which is the wrong remedy.

## Answer looks like

A message that tells an exited program with a held pipe apart from one that
ran past its limit, with a test.
