# Full reviews (reference)

Plan: [cli-probe build limit key](2026-12-23-cli-probe-build-limit-key.md). All seats on sonnet.

| seat | verdict | main findings | tokens, time |
|---|---|---|---|
| backend r1 | approve-with-changes | adds=contract; observable no-build test; silence limit; merge phases | 39k, 42 s |
| lang:rust r1 | approve-with-changes | tests above 600 s; help in a phase; observable no-build | 37k, 64 s |
| tui r1 | approve-with-changes | next action in message; rejected value; building line; help | 23k, 28 s |
| unix r1 | approve-with-changes | idle limit; kill and empty-tail wording | 23k, 25 s |
| backend r2 | approve-with-changes | building line unverified; tui reason stale | 29k, 38 s |
| lang:rust r2 | approve-with-changes | toml Value has no Display; building line unverified | 26k, 38 s |
| tui r2 | approve | building line unverified | 13k, 12 s |
| unix r2 | approve-with-changes | idle wording wrong | 15k, 21 s |
| architect | approve-with-changes | do not restate greengate rules; unknown keys ignored | 25k, 36 s |
| po | approve-with-changes | release and consumer setting unowned; idle wording | 31k, 41 s |
| backend final | approve-with-changes | float rejection case (applied) | 31k, 28 s |
| codex | approve-with-changes | see below | - |

Carried into implementation (Codex):

- medium: verify limits are independent across entries (three entries, limits
  900, absent and 1, in one run).
- low: at N = 86400 the timeout message must not advise raising the key.
