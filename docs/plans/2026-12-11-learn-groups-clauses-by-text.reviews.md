# Full reviews: learn groups clauses by text

## Round 1 (body fc100bd4e8a2)

- backend (sonnet, 16.5k, 16 s): approve-with-changes. 1 medium: which `"` closes the span is unstated; accepted (inner-quote depth rule). 2 medium: nested/unbalanced parentheses unspecified; accepted. 3 low: ruled order and dedup; accepted. 4 medium: verification needs a fixture test and a tie; accepted. 5, 6 low: no change.
- lang:rust (sonnet, 19.0k, 23 s): approve-with-changes. 1 closing quote; accepted (merged). 2 tally key → spelling → ruled; accepted. 3 scan chars, pure `clause_key`; accepted. 4 edge-case tests; accepted. 5 quoted and bare merge stated; accepted. 6 formats.md scope; accepted (a sentence on the `clause` field).
- tui (sonnet, 15.7k, 17 s): approve-with-changes. 1 USAGE text; accepted. 2 merged line unmarked; accepted as deliberate. 3 tie and order tests; accepted. 4 newline in shown clause; rejected: 0 of 4419 fine clauses hold one.
- unix (sonnet, 17.7k, 18 s): approve-with-changes. 1 USAGE; accepted. 2 first-quote closes; merged into the depth rule. 3 diff of the rest of the output; accepted. 4 newline; rejected as above.

## Round 2 (body bb0617c0a2ef)

- backend (22.0k, 14 s): approve-with-changes; 1-3 resolved, 4 partly. New medium: the before/after check cannot hold where folding lifts a group over 5; carried into implementation (the check run is: every `ruled:` line before is present after, new ones belong to groups below 5 before).
- lang:rust (22.3k, 11 s): approve; all resolved; lows on ruled order and the tie test name, carried.
- tui (18.7k, 9 s): approve; new lows on a stray inner quote and per-pattern ordering of the diff, carried.
- unix (20.8k, 9 s): approve; all resolved.
