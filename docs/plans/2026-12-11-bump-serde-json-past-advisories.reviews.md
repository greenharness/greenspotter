# Full reviews: Bump serde_json past the RUSTSEC advisories

## Round 1 (body 71ef7b77184e)

- backend (sonnet), approve-with-changes, 15k, 11 s: (1, medium) Behaviour
  claims same bytes for writers that are not compared; (2, medium) release-gate
  audit not verified; (3, low) floor wording, no edit; (4, low) Cargo.toml
  comment; (5, low) no `[[package]]` added. 1, 2, 4, 5 accepted; 3 rejected
  (no edit asked).
- lang:rust (sonnet), approve-with-changes, 16k, 14 s: (1, medium) only
  candidates compared; (2, low) decision-log wording, no edit; (3, low) forbid
  `[[package]]` changes; (4, low) comment names the floor's reason; (5, low)
  MSRV `cargo +1.85.0 check --locked`. 1, 3, 4, 5 accepted; 2 rejected.
- tui (sonnet), approve-with-changes, 13k, 10 s: (1, medium) exact audit
  command and exit; (2, medium) baseline paths and `cmp`; (3, low) CHANGELOG
  line. All accepted.
- unix (sonnet), approve-with-changes, 13k, 13 s: (1, low) compare every
  writer in separate builds; (2, low) audit exit read bare, grep a captured
  file; (3, low) `--numstat` `2 2` and `cargo build --locked`. All accepted.

The overlapping Verification patches were merged into one edit (backend#1),
plus tui#3 (Phases) and lang:rust#4 (Behaviour).

## Round 2 (body f4596ada9f25)

- backend (sonnet), approve-with-changes, 18k, 13 s: round-1 findings
  resolved; new (1, low) the comment edit belongs in Phase 1; (2, medium) name
  the ruling files' source and `cmp` the copies after each run; (3, low) the
  before build is origin/main at a566998. Carried into implementation.
- lang:rust (sonnet), approve, 14k, 8 s: all resolved; no new finding.
- tui (sonnet), approve-with-changes, 15k, 12 s: (1, low) `cargo audit` to the
  file with `2>&1`, grep `yanked`; (2, medium) one `.out`/`.err`/`.rc` file per
  command and `diff -r`; (3, low) exact CHANGELOG wording. Carried.
- unix (sonnet), approve, 14k, 9 s: all resolved; (1, low) a non-zero audit
  exit is investigated; (2, low) record exit codes. Carried.

## Codex (gpt, high effort)

approve-with-changes: (1, medium) `coverage --json` is missing from the
comparison, and the ruling serializer is test-only while `size summary` is
text; (2, medium) byte equality on empty output proves little: use inputs that
produce at least one candidate, check finding and coverage problem, with the
expected exit status declared. Both carried into implementation.
