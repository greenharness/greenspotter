+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# cli-probe timeout kills the build's whole process group

## Question

When a `cli-probe` build passes its time limit, greenspotter kills only the
direct child. A cargo started by a build script keeps running and holds the
worktree's build lock. It should stop the build's whole process group. Filed
by the fold of relais pearly-dusk (PR #1388); see also gentle-charm.

## Look at

The build deadline path in greenspotter's `cli-probe`.

## Answer looks like

A merged change that signals the build's process group at the limit, with a
test whose build script starts a grandchild that must be gone afterwards.
