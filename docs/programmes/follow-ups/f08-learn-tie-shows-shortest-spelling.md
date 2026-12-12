+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greenspotter"]
+++
# learn shows a long note when every spelling of a clause ties

## Question

From f04's Resolution: when several spellings of a clause group tie (all x1),
`learn` shows the byte-first one, which can carry a long reviewer note
(relais `typescript-weak-name`, x6). Should a tie go to the shortest spelling
instead, so the shown clause is the rule text rather than a note?

## Look at

- `clause_key` and the group's shown spelling in `src/learn.rs`.
- This machine's `~/.claude/greenbelay/rulings/*.jsonl` for the
  `typescript-weak-name` group.

## Answer looks like

- A tie on count shows the shortest spelling (then the byte-first), with a
  test of a group whose spellings all count once.

## Resolution

gist: a tie on count shows the spelling with the fewest chars, then the byte-first, so the shown clause is the rule text rather than a long reviewer note.

Yes: `most_frequent_spelling` keys on `(count, Reverse(chars))` and `learn` shows the rule text on an all-x1 group. Plan: `docs/plans/2026-12-12-learn-tie-shows-shortest-spelling.md`. Seen in passing: this machine's `~/.claude/greenbelay/rulings/*.jsonl` rows are written under the old format name (`adr-lint.ruling/1`), so `learn` skips them all and the real `typescript-weak-name` group could not be re-read; a report-level test stands in.
