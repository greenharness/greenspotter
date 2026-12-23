+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: a program that exited while its output was still held open has its own ending, `PipeHeld`, and its own message.

`src/process.rs` now tells it apart from a program still running at its limit
(`TimedOut`). Both pipes are waited for until the limit, or 1 s after the exit
when that is later. For a `cli-probe` build the message gives the exit status,
names the `cli.programs` entry and says to redirect the output of the process
left running, without advising `build_timeout_seconds`; the build's stderr read
by then follows. A `cli-probe` check and the `git` questions of `size` say the
same of their own command. Every exit status is unchanged: a held pipe is still
exit 3. The process holding the pipe is not killed.
