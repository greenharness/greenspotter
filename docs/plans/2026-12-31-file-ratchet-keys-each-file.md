---
status: active
branch: prog/follow-ups/f501-greenspotter-file-ratchet-misses-swap
ticket: decisions:follow-ups/f501-greenspotter-file-ratchet-misses-swap
repos: [decisions, greenspotter]
adrs: [ADR-0126]
phases: [1, 2]
---
# The file-ceiling ratchet keys each file

## Goal

The file-ceiling ratchet (files over 1000 lines) compares a count with the
merge-base's, so a swap passes. It keys each over-ceiling file by path, as the
shell ratchet has since ADR-0121. The ticket's other parts ride along: the help
-width test reads its commands from `--help`; the `size` help names the path
key and the ratchet tests read one case per outcome; the path-keyed shell
ratchet is verified on main.

## Non-goals

- A file already over may grow or drop; no rename tracking (a renamed file reads as new).

## Decision log

- 2026-12-31 — path-keyed, not the count recorded as the shape: the same reason
  as ADR-0121; decided-by: agent (ADR-0080).

## Code review

- greenspotter: none — one ~30-line function and tests; an implementation review runs before the push.

## Phases

- [ ] Phase 1 — decisions: ADR-0126 replaces ADR-0121 on `code.size-signals` (file ratchet by path); `docs/principles/code-size.md`, HEADS.
- [ ] Phase 2 — greenspotter `src/size/mod.rs`, `tests/cli.rs`, `CHANGELOG.md`, version 0.28.0: path-keyed file ratchet with swap, growth and drop tests; split shell drop/growth test; help text; help test from `commands:`.

## Verification

`cargo test size` and `cargo test --test cli` pass; the swap test fails on the
code before greenspotter#101 (exit 101, left 0 right 1) and `cargo test size`
passes on merged main `a301841`.
