---
canonical: decisions:docs/plans/2026-12-22-tests-remove-their-temp-directories.md
phases: [4]
status: done
branch: prog/follow-ups/f565-tests-remove-their-temp-dirs
ticket: decisions:follow-ups/f565-tests-remove-their-temp-dirs
canonical-plan-id: p-01MAFXG5GPWAH4HYS9GW3S2745
---
# Tests remove their temp directories (pointer)

This repository's slice of the canonical plan in decisions: Phase 4.

## Code review
- greenspotter: unix (backend, lang:rust, tui left out: same script and same contract test as relais)

## Recorded

| Input | Expected | Observed |
|---|---|---|
| full suite on `origin/main`, empty `TMPDIR` | entries left | 159 entries, 2.9 MB |
| full suite on the branch | 0 entries, a runner directory seen during the run | 529 tests passed, 0 entries, directory seen; no greenspotter name among the new entries of `/tmp` and the per-user temp directory |
| one test made to panic | red, 0 entries | exit 101, 0 entries |
| SIGKILL of the test binary | 0 entries | cargo reports exit status 137, 0 entries |
| SIGKILL of the binary and the runner | removed by the next run | 1 entry, then 0 after the next run |
| the `runner` line deleted | contract test red | red, naming the `TMPDIR` and the fix |
| a passing and a failing doctest (throwaway crate, same runner) | 0 entries | 0 entries |

## Implementation review

- implementation-review (opus): approve-with-changes, 3 fixed; Delta approve-with-changes, its one finding (record the checks) answered above. 89k + 31k tokens, 112 s + 54 s.
- unix (sonnet): approve-with-changes, 3 fixed; Delta approve. 50k + 15k tokens, 44 s + 12 s.
