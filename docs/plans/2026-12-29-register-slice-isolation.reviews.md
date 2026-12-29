# Full reviews: register slice isolation

## Full reviews (reference)

Round 1 (sonnet): backend approve-with-changes, 3 findings, 47k, 62 s; lang:rust approve-with-changes, 2, 44k, 41 s; lang:typescript approve-with-changes, 2, 36k, 39 s; tui approve-with-changes, 3, 30k, 41 s; unix approve-with-changes, 3, 34k, 23 s. All accepted and applied.

Round 2 (sonnet): backend approve, 26k, 16 s; lang:typescript approve, 20k, 13 s; lang:rust approve-with-changes, 33k, 36 s; tui approve-with-changes, 25k, 36 s; unix approve-with-changes, 31k, 29 s.

Carried into implementation:
- `layers explain` also exits 3 without the statement; say so in Behaviour terms in `docs/formats.md` (lang:rust).
- The remedy is `greentopo add <source>`; a bare `greentopo add` is a usage error (tui, unix).
- Run the tests with `CI=1` so a missing ast-grep fails rather than skips (codex).
- The pre-ADR-0125 pack fixture is the one of commit `009dcdbc2a0eff8ac519fb70ebe21bb96a24a034`, not the moving `origin/main` (codex).

Codex: approve-with-changes, 2 medium findings, both carried.
