---
status: done
---
# Full reviews: layers summary without layers

Round 1 (all approve-with-changes): backend (27k, 32 s): verification did not observe all of the behaviour (accepted).
lang:rust (30k, 32 s): tests unspecified, explain unguarded (accepted); format doc by line position (accepted).
tui (20k, 23 s): doc by position (duplicate); `layer none` line in `explain PATH` (rejected: true, outside the ticket); verification (duplicate).
unix (19k, 17 s): doc by position, verification (duplicates).
Round 2 (all approve): backend 25k/13 s, lang:rust 18k/12 s, tui 17k/13 s, unix 12k/7 s.
Codex: exit 1, usage limit until 2026-12-26; not relaunched.
