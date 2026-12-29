+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# Check the published greenspotter-eslint-config version

## Question

Filed by the fold of decisions' vertical-slices ticket ruby-knight (greenspotter#124, release v0.25.0). That session's `npm view` lookup used a wrong package name, so it never confirmed what the registry shows for `@greenharness/greenspotter-eslint-config` (`npm/eslint-config/`) after v0.25.0. Check whether the release published it, at which version, and whether that matches the release workflow's intent. Fix the workflow if a release that should publish it did not.

## Look at

- `npm/eslint-config/package.json` and the release workflow's npm publish step.
- `npm view @greenharness/greenspotter-eslint-config versions dist-tags`, and the v0.25.0 release run's log.

## Answer looks like

The published version stated against the release, and a merged fix if the two disagree.
