+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# rerun the byte-identical output check on current main

## Question

The byte-identical comparison of release-build output for serde 1.0.230 (PR #107)
ran before the branch was rebased onto the new `main`. The commits that landed in
between changed the `cli-probe` code, so the comparison was not repeated. Rerun it
on current `main`, and run the `greenspotter-cli-probe` pre-push gate, which was
deferred to CI because the host queue was full. Report whether stdout, stderr and
exit status still match the pre-bump baseline.

## Look at

- `Cargo.lock` at the merge of PR #107 (8988592), and its parent, for the before and after builds.
- The release commands listed in `docs/programmes/follow-ups/inland-lake-bump-serde-past-the-yanked-1-0-229.md` Resolution: `candidates --json`, `check --json`, `coverage --json`, `ruling-record --check` (valid and malformed input), `learn --from`, `size summary`.

## Answer looks like

Each listed command gives byte-identical stdout, stderr and exit status against
the pre-bump build on current `main`, and the `greenspotter-cli-probe` gate has a
recorded result on the same tree.
