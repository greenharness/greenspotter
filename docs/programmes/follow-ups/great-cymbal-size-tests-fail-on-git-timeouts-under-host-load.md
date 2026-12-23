+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# size tests fail on git timeouts under host load

## Question

Two greenspotter tests failed on `git` timeouts while the host load average was
about 570, and passed on rerun: `size::tests::a_drop_or_growth_of_an_over_directory_passes_the_ratchet`
and `size::summary::tests::long_paths_and_many_entries_stay_within_80_columns`.
Found while landing the serde bump (PR #107, the session's first `cargo test` run).
Decide whether they should hold their own `git` timeout or be made independent of
host load, so a loaded host does not fail them.

## Look at

- The two tests above, in the `size` module, and the `git` call and timeout they use.
- The first failing `cargo test` output of PR #107 (session 0ad9a1f2 transcript) for the exact timeout message.

## Answer looks like

Either a change that makes both tests pass at load average 570 with the timeout
unchanged in production code, or a recorded reason they stay load-sensitive.
Both pass on rerun under the same load before the decision is taken.
