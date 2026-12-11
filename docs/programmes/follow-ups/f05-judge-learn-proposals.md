+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenspotter"]
+++
# Judge learn's open narrowing proposals

## Question

`greenspotter learn` proposes narrowing several candidate patterns whose
rulings are mostly `fine` (28 days to 2026-12-11):
failures.expected-vs-defect/rust-panic (229 fine, 3 violation),
change.a-new-dependency-is-owned/manifest-entry (108/1),
types.exhaustive-matching/rust-wildcard-arm (51/1),
functions.no-hidden-side-effects/rust-mut-param (59/7). For each, is the
pattern broader than its rule's `Checked by:` line, or broad on purpose? A
proposal is a question, not a change: names.reveal-intent stays broad on
purpose (decisions ADR-0044 Log, 2026-12-11; greenspotter#80 reverted by
#81).

## Look at

- `greenspotter learn --since <28 days ago> --from ~/.claude/greenbelay/rulings/*.jsonl`
  and each proposal's `ruled:` lines.
- Each rule's body and `Checked by:` line in decisions
  `docs/principles/*.md`, and the pattern's git history here (why it was
  widened, if it was).

## Answer looks like

- One line per pattern in the Resolution: propose narrowing (with the rule
  clause that justifies it and the pattern's history), or keep broad.
- This ticket changes no pattern and no ADR. Each proposed narrowing goes to
  the person as an inbox line; a pattern is narrowed only after the person
  says so, in its own PR.
