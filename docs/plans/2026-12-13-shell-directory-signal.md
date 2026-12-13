---
status: done
branch: prog/code-size-signals/t16-shell-directory-signal
repos: [greenspotter]
adrs: [ADR-0109]
ticket: decisions:code-size-signals/t16-shell-directory-signal
---
# Shell directories enter the size signal (greenspotter)

Phase 2 of the decisions plan of the same name
(`decisions/docs/plans/2026-12-13-shell-directory-signal.md`, reviewed by a
backend, rust, unix and tui panel; ADR-0109).

## Goal

`greenspotter size` counts non-blank production lines of `*.sh`/`*.bash` per
immediate directory and prints a warning per directory at `shell_dir_lines`
(default 800) or more, with a count ratchet against the merge-base (exit 1
only on a rise). Tree only: not in `--staged`. Shell never enters the file
ceiling, growth, function or group signals.

## Code review
- greenspotter: backend, lang:rust, unix

## Phases
- [x] Phase 1 — `src/size/classify.rs`, `src/size/tree.rs`, `src/size/mod.rs`, `src/size/summary.rs`, `src/config.rs`, `docs/formats.md`, `CHANGELOG.md`: the signal, 0.23.0

## Verification
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` → pass
- homelab at origin/main `58c8394` with `[size]`: `scripts/merge-bot: 846 lines`; independent `grep -c '[^[:space:]]'` over its six production scripts sums to 846
