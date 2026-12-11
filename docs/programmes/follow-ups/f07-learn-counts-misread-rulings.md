+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# learn counts rulings whose verdict and clause disagree

## Question

`greenspotter learn` counts a ruling by its verdict field. From f05
(`--since 2026-11-13`): 29 records read `violation` while their clause starts
"none." or "no;", which means fine (3 rust-panic, 3 manifest-entry and 5
rust-mut-param among them), and some `fine` records say "unruled" or "I did
not read". Both skew the violation/fine ratios `learn` uses to propose
narrowing. Should `learn` discount such records, or is the fix at the
writer of the ruling records, and where does that writer live?

## Look at

- `src/learn.rs` (counting) and `docs/formats.md` (`verdict`, `clause`).
- This machine's `~/.claude/greenbelay/rulings/*.jsonl`: the 29 records and
  the "unruled" ones; which tool wrote them.

## Answer looks like

- A recount of the f05 window with the skewed records set aside, and the
  change that does it: in `learn` (a test with such records) or a ticket in
  the repository that writes the records.
