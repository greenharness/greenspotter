---
status: active
branch: prog/follow-ups/f315-greenspotter-help-lines-over-80-columns
repos: [greenspotter]
ticket: decisions:follow-ups/f315-greenspotter-help-lines-over-80-columns
---
# Wrap `greenspotter size --help` to 80 columns

## Goal

No line of `greenspotter size --help` is over 80 columns, wording unchanged,
and a test holds it.

## Code review
- greenspotter: backend, lang:rust

## Phases

1. Rewrap the three over-long lines of `USAGE` in `src/size/mod.rs`; add
   `size_help_has_no_line_over_80_columns` to `tests/cli.rs`.

## Verification

`cargo test --test cli`; `cargo run -q -- size --help | awk 'length>80'` empty.

Observed: `cargo test --test cli` passes, including
`size_help_has_no_line_over_80_columns`; the awk check printed nothing.
