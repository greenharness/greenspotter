# Full reviews

Round 1 (plan 6f22f85eb026), all approve-with-changes, all findings applied:
backend (42k, 59 s): npm lock; cap; load floor and retry; partial release.
rust (27k, 31 s): npm lock; dry run. typescript (28k, 32 s): npm lock; dry run.
tui (27k, 32 s): background run; comment says build is silent.
unix (30k, 39 s): cap 9000 (high); background and group abort; single upgrade.

Round 2 (plan 86f1315fb84e): backend, rust, typescript re-run; tui and unix not re-run.

Codex (high effort): second cold run at the committed value (high, applied);
main CI green on the tagged SHA before tagging (medium, carried).

Delta (backend, plan 1389b2e122ff): approve-with-changes, both carried.

## Carried into implementation

- Tag the dry run's `headSha`, which must contain the version PR.
- Require main's `ci` success on that same SHA before tagging.
- Load at least 24 in both `uptime` readings, else the ticket stays open.
- Second cold run: worktree detached at the commit that adds the key, load at least 24.
- Phase 3 starts only once the second run passed; the relais PR merges either way.
