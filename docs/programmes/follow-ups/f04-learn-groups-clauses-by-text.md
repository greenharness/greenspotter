+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# learn counts one quoted clause as several

## Question

`greenspotter learn` groups `fine` clauses by their exact text, so one rule
clause quoted with and without a trailing period, closing quote or a
reviewer's note is split into several groups (2026-12-11: one
names.reveal-intent clause appeared as x207, x80, x11 and x6). How should
`learn` normalise a clause before counting, so a recurring clause reaches
its 5-quote threshold once?

## Look at

- `src/learn.rs` (clause grouping), `docs/formats.md` (`clause` field).
- This machine's `~/.claude/greenbelay/rulings/*.jsonl` for real variants.

## Answer looks like

- `learn` folds trailing punctuation, quotes and a trailing parenthesised
  note before grouping; the clause shown is the most frequent spelling.
- A test with the variants above gives one group of their summed count.
