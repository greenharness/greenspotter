+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# a signalled cli-probe leaves its build running

## Question

Filed by the fold of [f10](f10-cli-probe-build-limit.md) (greenspotter#105),
from its Unix review; predates that change and was not reproduced. Signalling
only the `greenspotter` process (not its process group) probably leaves the
`cli-probe` build running with nothing enforcing its limit.

## Answer looks like

A reproduction, then either the build is stopped with `greenspotter` (with a
test) or a written reason to leave it.
