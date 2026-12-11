---
status: active
branch: prog/follow-ups/f05-judge-learn-proposals
repos: [greenspotter, decisions]
adrs: [ADR-0044]
ticket: greenspotter:follow-ups/f05-judge-learn-proposals
plan-id: p-01M9KG5Z7DM0BGN0CVEE59THM5
---
# Judge learn's narrowing proposals

## Review panel

none — approve if the test-only `cfg(all(test, …))` exclusion is exact and the three keep-broads are judgements.
📍 greenspotter, decisions · 3 phases · next: Phase 1, the decisions PR. Panel: backend, platform (sonnet).
**Changed by review:** Phase 2 waits for Phase 1's merge; real-tree before/after counts; nested-`any` and `not(test)` cases.
**Verdicts:** round 1: 2 approve-with-changes; round 2: platform approve, backend approve-with-changes; 5 carried; words 793 → 913 (×1.15); remove 0, merge 0.
📄 Full reviews: [2026-12-11-judge-learn-narrowing-proposals.reviews.md](2026-12-11-judge-learn-narrowing-proposals.reviews.md)

## Picture

```
 learn proposal --> rule body + Checked by + ADR-0044
                         |
          +--------------+------------------+
          |                                 |
  body excludes it, a pattern        excluding it needs
  decides it exactly                 a judgement
          |                                 |
  narrow: rust-panic skips           keep broad: manifest-entry,
  cfg(all(test, ...)) modules        wildcard-arm, mut-param,
  + fixtures, Checked by line        rest of rust-panic
          |                                 |
          +---------> ADR-0044 Log <--------+
```

Each proposal used to sit unanswered; after this plan it is ruled once,
and the ruling is on record in ADR-0044's Log.

## Goal

`greenspotter learn --since 2026-11-13` proposes narrowing four candidate
patterns whose rulings are mostly `fine`. Each one is ruled by its rule body,
its `Checked by:` line and ADR-0044: narrow where the body excludes the case
in terms a syntactic pattern decides exactly, keep broad where excluding it
needs a judgement, and record every ruling so the next `learn` run is read
against it.

## Non-goals

- No new exclusion by type name or path that a rule body does not state
  (ADR-0044: no denylist entry a body does not state).
- names.reveal-intent: already ruled on 2026-12-11 (ADR-0044 Log,
  greenspotter#81); not reopened.
- `learn`'s own grouping (ticket f04) and the ruling records whose
  `violation` carries a "none. fine:" clause: reported as follow-ups, not
  fixed here.

## Code review

- greenspotter: backend, platform (lang:rust left out: no Rust source changes; the change is an ast-grep YAML rule over Rust `cfg` attributes and its fixtures)
- decisions: none — two prose lines and the generated pack

## Rulings

Counts are `learn --since 2026-11-13` on 2026-12-11 (violation / fine).

| Pattern | Counts | Ruling | Rests on |
|---|---|---|---|
| failures.expected-vs-defect/rust-panic | 3 / 229 | narrow, test-only `cfg(all(test, …))` modules; the rest stays broad | "a defect … is the only thing that panics"; the test-module exclusion since greenspotter#9 |
| change.a-new-dependency-is-owned/manifest-entry | 1 / 108 | keep broad | the judge class "whether ownership is argued"; "third-party" is not decided by a `path` or `workspace:` entry (a vendored path crate is third-party) |
| types.exhaustive-matching/rust-wildcard-arm | 1 / 51 | keep broad | "on the crate's own enum" is the scrutinee's type: a tuple, `Some(..)` or slice can wrap a domain enum (`(Kind, SupersededRow)` in grh) |
| functions.no-hidden-side-effects/rust-mut-param | 8 / 59 | keep broad | "No output parameters; return a value or mutate the receiver": an out-parameter versus a collaborator (`Command`, `Child`, a `Write` sink) is a judgement, and a type-name list would be a denylist the body does not state |

The rust-panic narrowing: since greenspotter#9 the pattern skips test
files and a `mod` under `#[cfg(test)]`, where a panic is how a test reports
a defect in the code it tests. `#[cfg(all(test, unix))]` compiles only under
test too, and is in amont, greengate, greenbelay and relais, but the regex
`cfg\(test\)` misses it. The exclusion now takes `cfg(test)` and
`cfg(all(…))` with `test` as a direct argument. `any(test, …)`,
`not(test)` and `test` nested deeper stay marked: they are not test-only, or
not decided exactly, and marking errs on the safe side. The remainder of
rust-panic's `fine` mass (production `unwrap` where an invariant is proven,
relais's conformance suite under `any(test, feature = "conformance")`) is a
judgement and stays broad.

`failures.expected-vs-defect`'s `Checked by:` line lists the candidates
with no test exclusion, while the pattern has had one since greenspotter#9.
The decisions PR brings the line into agreement.

## Phases

- [ ] Phase 1 — decisions PR: the `Checked by:` line of failures.expected-vs-defect names the test-code exclusion, and ADR-0044's Log gains one 2026-12-11 entry with the four rulings: `docs/principles/functional.md`, `docs/adr/0044-decided-code-rules-are-checked-by-fit.md`, `greentopo.pack`
- [ ] Phase 2 (pack refresh only after the Phase 1 PR has merged; `greentopo add --check` must then report current) — greenspotter: the test-module exclusion takes `cfg(all(…, test, …))`, with fixtures for each form; the vendored pack refreshed: `rules/candidates/failures.expected-vs-defect/rust.yml`, `tests/rules/candidates/failures.expected-vs-defect/rust-panic-test.yml`, `CHANGELOG.md`, `.adr/packs/decisions.pack`
- [ ] Phase 3 — the ticket's Resolution, `status = "closed"`, a `gist:` line: `docs/programmes/follow-ups/f05-judge-learn-proposals.md`

Rollback: revert the greenspotter PR; the pattern only marks again what it marked before (severity hint), and nothing is written.

## Decision log

- 2026-12-11 — drafted by the f05 ticket session in a drive; the
  programme's standing map is the approval.

## Verification

- Phase 1: `greentopo` reads the edited line (`greentopo show` on the rule's record, or the rebuilt pack) → output of the Checked-by line contains the words "test" and "exclu"; ADR-0044 Log has a 2026-12-11 entry listing four rulings → _pending_
- Phase 2: `ast-grep test --skip-snapshot-tests` with the new fixtures (valid `cfg(all(test))`, invalid `cfg(all(unix, test_helper))` among them) before the change → `Noisy` on the `all(test, …)` modules → _pending_; after → 71 rules passed → _pending_
- Phase 2: `greenspotter candidates` on a scratch repository whose diff adds an `unwrap` under `#[cfg(all(test, unix))] mod tests` one under `#[cfg(any(test, feature = "x"))] mod m`, one under `#[cfg(all(any(test, feature = "testing"), unix))] mod m` and one under `#[cfg(not(test))] mod m` → the last three are candidates, the first is not → _pending_
- Phase 2: `greenspotter candidates` on real greenbelay and relais trees before and after → rust-panic candidates drop for `all(test, …)` modules, unchanged for `any(test, …)` → _pending_
- Phase 2: `make check` → pass → _pending_
- Rollback: revert the Phase 2 PR; the rule only widens marking back (severity hint), and no data is written.

## Outcome

<!-- panel: repos=greenspotter,decisions reviewers=backend,platform body-sha=d20258fc7223 -->
