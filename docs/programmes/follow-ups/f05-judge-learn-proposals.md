+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: rust-panic narrowed to skip cfg(all(test, ...)) modules; manifest-entry, rust-wildcard-arm and rust-mut-param kept broad, on record in ADR-0044's Log.

Ruled on 2026-12-11 against `learn --since 2026-11-13` (violation / fine).
Each ruling is recorded in ADR-0044's Log (decisions#585), and the plan is
[docs/plans/2026-12-11-judge-learn-narrowing-proposals.md](../../plans/2026-12-11-judge-learn-narrowing-proposals.md).

- **failures.expected-vs-defect/rust-panic** (3 / 229): **narrow**, for one
  case. The pattern has skipped a `#[cfg(test)]` module since greenspotter#9,
  because there a panic is how a test reports a defect: "a defect … is the
  only thing that panics". `#[cfg(all(test, …))]` compiles only under test
  too, but the old regex missed it. Across whole trees on origin/main this
  drops greenbelay from 263 candidates to 22, amont and greengate from 284 to
  16, and relais from 196 to 189. Every removed line is inside a
  `cfg(all(test, unix))` module. `cfg(any(test, …))`, `cfg(not(test))` and
  `test` nested deeper stay candidates. Production `unwrap` whose invariant
  is proven stays broad: "only where the invariant is proven" is the
  reviewer's call. Landed in this ticket's greenspotter PR. The rule's
  `Checked by:` line now names the test-code exclusion (decisions#585).
- **change.a-new-dependency-is-owned/manifest-entry** (1 / 108): **keep
  broad**. The rule is checked by "judge (whether ownership is argued)", and
  whether an entry is "third-party" is not decided by its syntax: a `path` or
  `workspace:` entry can point at vendored third-party code, and a rename
  needs the diff read. Recorded in decisions#585.
- **types.exhaustive-matching/rust-wildcard-arm** (1 / 51): **keep broad**.
  The body names "a `_ =>` arm on a domain enum". Whether the scrutinee is
  the crate's own enum depends on its type, and a tuple, an `Option` or a
  slice can wrap one, as grh's `(Kind, SupersededRow)` does. Recorded in
  decisions#585.
- **functions.no-hidden-side-effects/rust-mut-param** (8 / 59): **keep
  broad**. "No output parameters; return a value or mutate the receiver":
  telling an output parameter from a collaborator (`Command`, `Child`, a
  `Write` sink) is a judgement, and a list of type names would be a denylist
  the body does not state (ADR-0044). Recorded in decisions#585.

No rule contradicts itself or another record. Follow-ups, not fixed here:
some ruling records skew `learn`'s counts. 29 records in the window read
`violation` while their clause starts "none." or "no;", meaning fine (3
rust-panic, 3 manifest-entry and 5 rust-mut-param among them), and some
`fine` records say "unruled" or "I did not read".
