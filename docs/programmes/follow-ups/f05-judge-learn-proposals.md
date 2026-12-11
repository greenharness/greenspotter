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
functions.no-hidden-side-effects/rust-mut-param (59/7). For each, the
decision corpus settles whether the pattern narrows or stays broad. A
`learn` proposal is a prompt to check the rule, never an instruction to
narrow: names.reveal-intent stays broad on purpose (decisions ADR-0044 Log,
2026-12-11; greenspotter#80 reverted by #81).

## Look at

- `greenspotter learn --since <28 days ago> --from ~/.claude/greenbelay/rulings/*.jsonl`
  and each proposal's `ruled:` lines.
- Each rule's body and `Checked by:` line in decisions
  `docs/principles/*.md`, and the pattern's git history here (why it was
  widened, if it was).

## Answer looks like

- The agent rules on each pattern by the rule's body, its `Checked by:`
  line and ADR-0044 (a lint only where it matches the body exactly):
  - **narrow** when the case to stop marking is one the rule body excludes
    in terms a syntactic pattern decides exactly;
  - **keep broad** when excluding it needs a judgement the body leaves to the
    reviewer (a scope, an intent, a receiver's type), as with
    names.reveal-intent's closure case.
- Each narrowing lands as its own PR with fixtures, through the usual
  review, and leaves the pattern and its rule's `Checked by:` line in
  agreement (a decisions PR for the line when it needs one).
- Each keep-broad lands as one line in ADR-0044's Log, so the proposal is
  answered on record and the next `learn` run is read against it.
- A rule whose text contradicts itself or another record is a
  contradiction: report it in the Resolution and change nothing for that
  pattern.
- The Resolution lists each pattern, its ruling, the clause it rests on and
  the PR that landed it.
