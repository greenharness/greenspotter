+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: learn keys a fine clause by its quoted span or its text without trailing notes and punctuation, sums the spellings, and shows the most frequent one.

`clause_key` in `src/learn.rs`: a clause that opens with `"` keys as the quoted span (an inner `"` after a space or `(` opens a nested quote, so rule text with quotes survives), with trailing `.,;:` dropped; anything after the closing quote is the reviewer's note. Any other clause drops balanced trailing `(…)` notes and `.,;:` until nothing changes. An empty key falls back to the trimmed clause. Substrings stay apart (`acceptable only in a tiny, conventional scope` is not the full sentence). The group's count sums its spellings; the shown spelling is the most frequent, a tie going to the byte-first one. On this machine's ledgers, homelab `go-weak-name` now shows one x198 line for the short-name clause (was x97, x55, x7, x5 and more), relais `rust-weak-name` one x201 (was x90, x20, x11). Plan: `docs/plans/2026-12-11-learn-groups-clauses-by-text.md`.
