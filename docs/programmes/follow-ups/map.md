+++
status = "standing"
+++
# Follow-ups

## Destination

Work noticed while doing something else in greenspotter is a ticket here, and each one is closed, or knowingly dropped, by a merged change.

## Notes

- Lines filed from the repository inbox at a session boundary (worktree-task Handoff).
- One pull request per ticket, unless two tickets touch the same function.

## Decisions so far

- [f01](f01-names-candidates-python-go.md): Python and Go mark weak names in every loop, unpacking and parameter position; only `i`, `j`, `k` exempt (greenspotter#63).
- [f02](f02-names-candidates-remaining-binders.md): the remaining binders are marked too: Python `with`/`except` alias and walrus, Go variadic, type switch, select `:=` receive, `const`, interface method parameters, Rust trait method signatures. The ticket's `k` example stays exempt as a loop index; the fixtures use `p`.

## Handoff

2026-11-22, boundary: f02 closed by the `fix/names-remaining-binders` PR: every binding position #63 left unmarked is now marked in Python, Go and Rust, with a valid and an invalid fixture each; it ships in the next greenspotter release (Unreleased in the CHANGELOG). No ticket is open in this programme.

2026-12-11: filed f06 (the `greenspotter-size-tree` warn gate failed on 22 of 34 lands that week), from greengate follow-ups f35's "Seen in passing".

2026-12-11: f05 closed (greenspotter#84, decisions#585): rust-panic narrowed, three patterns kept broad. Filed f07 (rulings whose verdict and clause disagree skew `learn`'s counts), from f05's Resolution.

2026-12-12: f04 closed (greenspotter#87): `learn` groups a clause by its quoted span or its text without trailing notes and punctuation. Filed f08 (a tie shows the byte-first spelling, which can be a long note), from f04's final answer.

2026-12-12: f06 closed (greenspotter#88): no change to the check or the pack; every `size --tree` finding in relais (13) and sre-agent (17) is a group ADR-0089 means to report. Filed sre-agent t15 (answer its 17) and decisions f218 (hitl: report only new or grown groups); relais's 13 are already relais f88.

2026-12-12: f03 closed (greenspotter#85): serde_json 1.0.157 clears RUSTSEC-2026-0649, -0650 and -0659; no output greenspotter writes changes. Filed nothing: f03's Resolution names no follow-up.

2026-12-12: f08 closed (greenspotter#93): a tie on count shows the spelling with the fewest chars, then the byte-first, so `learn` shows the rule text, not a long reviewer note. Filed nothing: f08's Resolution names one observation, that old `adr-lint.ruling/1` rows are read as history, which plan 2026-11-24 (rule 2, ADR-0076) already decides.

2026-12-23: filed [f10](f10-cli-probe-build-limit.md) (the `cli-probe` build's fixed 600 s limit fails on a loaded host), from relais fleet-orchestrator t62's answer.

2026-12-23: f10 closed by greenspotter#105; filed [lofty-river](lofty-river-release-the-cli-probe-build-limit-and-set-it-in.md), [social-crown](social-crown-a-build-holding-its-pipes-open-reads-as-timed-ou.md) and [gentle-charm](gentle-charm-a-signalled-cli-probe-leaves-its-build-running.md) from its leftovers.

2026-12-23: gentle-charm closed by greenspotter#108: the build is left running after a signal to the pid alone, and `docs/formats.md` says to signal the group; no code change. Its one leftover is a greengate defect (a check past its limit is killed by pid, so its children run on), filed in greengate's follow-ups map as tasty-ink. Its local cli-probe gate was deferred under warn on a docs-only push, the case [f09](f09-cli-probe-gate-runs-on-docs-push.md) already holds, so nothing new is filed here.

2026-12-23: the serde bump to 1.0.230 closed by greenspotter#107 (`Cargo.lock` only; the yanked warnings are gone). Filed [great-cymbal](great-cymbal-size-tests-fail-on-git-timeouts-under-host-load.md) (two size tests failed on `git` timeouts at load average 570) and [tough-puzzle](tough-puzzle-rerun-the-byte-identical-output-check-on-current.md) (the byte comparison ran before the rebase and was not repeated), from its leftovers.

2026-12-23: social-crown closed by greenspotter#114: a program that exits while a descendant holds its output open is `PipeHeld`, with its own message for `cli-probe` builds, checks and `size`; exit statuses unchanged. Filed [bony-gazebo](bony-gazebo-cap-the-bytes-a-program-s-output-keeps-in-proces.md) (cap the bytes a program's output keeps in `src/process.rs`) and [hardy-ibis](hardy-ibis-bound-the-child-wait-after-the-kill-in-process-r.md) (bound the `child.wait()` after the kill), both `holds-until:` markers that predate the change, from its leftovers.

2026-12-24: bony-gazebo closed by greenspotter#117: `src/process.rs` keeps at most 16 KiB of a program's stderr and 1 GiB of an answer, and the `holds-until:` marker is removed; exit statuses unchanged. Its leftovers are none, so nothing is filed.

## Not yet specified

## Out of scope
