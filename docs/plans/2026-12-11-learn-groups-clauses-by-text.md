---
status: done
branch: prog/follow-ups/f04-learn-groups-clauses-by-text
repos: [greenspotter]
adrs: []
ticket: greenspotter:follow-ups/f04-learn-groups-clauses-by-text
plan-id: p-01M9KFXJTEMMJC5RJP3CW8YET7
---
# learn groups clauses by text

## Review panel

👉 **Decide:** none — approve if folding quote, period and trailing note is enough to merge one clause's spellings.
📍 greenspotter · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (all sonnet-5-5); codex: not installed.
**Changed by review:** inner-quote rule for the closing quote; USAGE and formats.md named; edge-case unit tests listed.
**Verdicts:** round 2: 3 approve, 1 approve-with-changes; 3 carried; words 686 → 900 (×1.31, closing-quote rule exempt); remove 0, merge 0.
📄 Full reviews: [2026-12-11-learn-groups-clauses-by-text.reviews.md](2026-12-11-learn-groups-clauses-by-text.reviews.md)

## Picture

```
 today                           after this plan
 -----                           ---------------
 "X"         --> group x97       "X"         --+
 "X."        --> group x55       "X."        --+--> key X --> x164
 "X" (note)  --> group x7        "X" (note)  --+    shown: "X"
 "X." (note) --> group x5        "X." (note) --+
 (four lines, four counts)       (one line, the summed count)
```

A fine ruling's clause used to be its own group per spelling; after this
plan each clause is reduced to a key first, and spellings of one clause
share one group and one count.

## Goal

`greenspotter learn` groups `fine` rulings by their exact `clause` text, so
one rule clause quoted with and without a trailing period, a closing quote or
a reviewer's note is counted as several clauses, none of which may reach the
5-quote threshold. After this change `learn` folds those spellings into one
group before counting, so a recurring clause makes its proposal once.

## Non-goals

- No merging by substring or prefix: `acceptable only in a tiny, conventional
  scope` stays apart from the full sentence it is cut from. They are
  different quotes, not different spellings.
- No case folding, and `...` is not treated as `…`.
- No change to the ruling-record format, to `--check`, or to what producers
  write.

## Code review

- greenspotter: backend, lang:rust, unix (tui left out: no flag, exit status or output line shape changes; only which clauses share a line)

## Behaviour

`learn` reduces each `fine` clause to a key before grouping:

1. Trim surrounding whitespace.
2. When the clause opens with `"` and the span closes, the key is the text
   inside it, with trailing `.`, `,`, `;`, `:` and spaces removed. Inside the
   span, a `"` after a space or `(` and before a non-space opens an inner
   quote; any other `"` closes the innermost quote, so `"a "b" c" (note)`
   keys as `a "b" c`. A span that never closes goes to step 3. What follows the closing quote is the reviewer's note and is
   dropped. A parenthesis inside the quotes is rule text and is kept.
3. Otherwise, repeat until nothing changes: drop a balanced trailing
   parenthesised note when text remains before it, then trailing `.`, `,`,
   `;`, `:` and spaces. `a (b (c))` keys as `a`; an unbalanced `a (b` stays
   `a (b`. A quoted clause and the same text bare share one key.
4. A key that comes out empty falls back to the trimmed clause, so empty
   keys never merge unrelated clauses.

The key comes from a pure `clause_key(&str) -> String` that scans chars,
never byte offsets. The tally becomes key → spelling → ruled list; the
threshold, the `x<count>` figure and the `ruled:` lines all use the group.
Rulings are still deduplicated by (review, candidate) before the fold.

Rulings with the same key form one group; its count is the sum of the
spellings. The clause shown on the `fine x<count>:` line is the most frequent
spelling in the group; a tie goes to the spelling that sorts first. The
`ruled:` lines list every ruling of the group, in (tree, candidate) order.
Groups are ordered by key. The output line shape is unchanged: a merged line
is not marked, since `ruled:` already lists every ruling behind it.

Example: the short-name clause of names.reveal-intent quoted bare, with a
period inside the closing quote, with a period after it, and with a trailing
parenthesised note naming the Go test parameter, is one group whose count is
the sum of the four.

## Phases

- [x] Phase 1 — fold clause spellings before grouping, with unit and
  integration tests; the `USAGE` text says spellings fold, the count is
  summed and the most frequent is shown, and the `clause` field in
  `docs/formats.md` says how `learn` groups it: `src/learn.rs`,
  `tests/learn.rs`, `docs/formats.md`, `CHANGELOG.md`

## Decision log

- 2026-12-11 — A leading quoted span is the clause, and the rest is the
  reviewer's note, because the real ledgers carry notes after `—`, `;`, `:`
  and whole sentences, not only in a trailing parenthesis; a rule that only
  strips `(…)` leaves most variants split.
- 2026-12-11 — Implemented by hand, not through a relais run: one function
  and its tests in one file, smaller than a worker run.
- 2026-12-11 — No curly quotes appear at the start of any clause in the
  ledgers on this machine (0 of all `fine` rulings), so only `"` opens a
  quoted span.

## Verification

- Phase 1: `greenspotter learn --from ~/.claude/greenbelay/rulings/homelab.jsonl`
  before and after → before, `names.reveal-intent` shows the short-name
  clause as x97, x55, x7 and x5 (with and without a period and a
  parenthesised note); after, one `fine x164` line for that clause → after:
  one `fine x198` line on go-weak-name (the semicolon and dash notes fold
  too); python-weak-name, a separate pattern, x25 → x57
- Phase 1: same on `relais.jsonl` → before x90, x20, x11 for the short-name
  clause; after one x121 line → after: one `fine x201` line on rust-weak-name
- Phase 1: `cargo test --test learn` and the unit tests in `src/learn.rs`
  → a fixture with the four spellings gives one `fine x<sum>:` line showing
  the most frequent; a tie shows the spelling that sorts first; different
  clauses stay apart; a parenthesis inside quotes survives; inner quotes,
  an unclosed quote, nested and unbalanced parentheses, a multibyte note and
  an empty key each have a unit test → the fold fixture prints
  `fine x8: "short names only in a tiny scope"` and its `ruled:` block in
  order (candidates 0-4, then 100-102); the tie shows `a`, an empty map
  gives `None`; 9 unit and 15 integration tests pass, clippy clean
- Phase 1: before/after on `homelab.jsonl` with the `fine x` and `ruled:`
  lines removed → identical; the sorted `ruled:` lines → identical →
  observed against an origin/main build, on homelab and relais: other
  lines identical; no `ruled:` line lost; 101 and 281 new `ruled:` lines,
  from groups that reach 5 only once folded (the backend's round-2 check)

## Implementation review

- implementation-review (opus): round 1 approve-with-changes, 3 fixed (docs wording, `ruled:` order test, this row); Delta approve-with-changes, row fixed here. 73k+26k tok, 132+34 s.
- backend (sonnet): approve; 2 lows deliberate: notes fold by design, unclosed quote keys apart. 29k tok, 24 s.
- lang:rust (sonnet): approve; `Spellings` alias and `Option` from `max_by_key` applied. 27k tok, 20 s.
- unix (sonnet): approve; `ruled:` order named in `--help`. 26k tok, 11 s.

## Outcome

Shipped as planned. Surprise: notes after `;`, `—` and a sentence were as
common as parenthesised ones, so the quoted-span rule folds more than the
ticket's four spellings (x198, not x164). Follow-up filed to the inbox: on
an all-x1 tie the byte-first spelling can carry a long note.

<!-- panel: repos=greenspotter reviewers=backend,lang:rust,tui,unix body-sha=bb0617c0a2ef -->
