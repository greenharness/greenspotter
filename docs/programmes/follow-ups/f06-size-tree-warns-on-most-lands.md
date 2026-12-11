+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# The size-tree gate fails on nearly every land

## Question

greengate's f35 count (greengate `docs/programmes/follow-ups/f35-unknown-outcome-rollback-count.md`, "Seen in passing") found `pre-push-greenspotter-size-tree` reading `failed` on 22 of the 34 lands from 2026-12-04 to 2026-12-11 that printed a `did not pass` line. Those lands ran in relais and sre-agent, where the gate comes from this repository's pack as `warn  greenspotter size --tree`, so they still landed. A warn gate that fails on nearly every land is noise people learn to skip. Is `size --tree` flagging real size problems that the repositories should fix or suppress, is its threshold or scope wrong for a whole-tree check, or should the pack declare it differently?

## Look at

- `greenspotter size --tree` run in relais and sre-agent at their `origin/main`: which files it names and why.
- The pack's `greengate.conf` block (`pre-commit greenspotter-size` and `pre-push greenspotter-size-tree`) and the `size` rule's thresholds.
- The f35 Resolution's transcript recipe, to recount the failures after a change.

## Answer looks like

The findings `size --tree` reports in each repository, sorted into real and spurious, and a merged change: a fix to the check or its pack declaration, or ticket(s) in the repositories concerned for the real findings.
