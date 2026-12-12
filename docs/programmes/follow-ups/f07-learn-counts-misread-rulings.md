+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: `learn` sets aside rulings whose clause contradicts the verdict (21 of 68 violations on the f05 window) and says how many on stderr; the writers are greenbelay, greenpiste and amont-agent.

Fixed in `learn`, plan `docs/plans/2026-12-12-learn-sets-aside-misread-rulings.md`. Recount of the f05 window (`--since 2026-11-13`, 2312 rulings of format `greenspotter.ruling/1`): violation 68 → 47; 21 set aside, 0 fine. The 29 and 19 seen in the raw files include old-format rows `learn` already skips (8 violations, all 19 "unruled" fine rows). Rust-panic 3, manifest-entry 1 (not 3), rust-mut-param 3 of those. The writer fix is a follow-up filed for greenbelay, greenpiste and amont-agent (repositories outside this one).
