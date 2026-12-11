+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greenspotter"]
+++
# The size-tree gate fails on nearly every land

## Question

greengate's f35 count (greengate `docs/programmes/follow-ups/f35-unknown-outcome-rollback-count.md`, "Seen in passing") found `pre-push-greenspotter-size-tree` reading `failed` on 22 of the 34 lands from 2026-12-04 to 2026-12-11 that printed a `did not pass` line. Those lands ran in relais and sre-agent, where the gate comes from this repository's pack as `warn  greenspotter size --tree`, so they still landed. A warn gate that fails on nearly every land is noise people learn to skip. Is `size --tree` flagging real size problems that the repositories should fix or suppress, is its threshold or scope wrong for a whole-tree check, or should the pack declare it differently?

## Look at

- `greenspotter size --tree` run in relais and sre-agent at their `origin/main`: which files it names and why.
- The pack's `greengate.conf` block (`pre-commit greenspotter-size` and `pre-push greenspotter-size-tree`) and the `size` rule's thresholds.
- The f35 Resolution's transcript recipe, to recount the failures after a change.

## Answer looks like

The findings `size --tree` reports in each repository, sorted into real and spurious, and a merged change: a fix to the check or its pack declaration, or ticket(s) in the repositories concerned for the real findings.

## Resolution

gist: no change to the check or the pack — every `size --tree` finding in relais and sre-agent is a package group the ADR-0089 signal is meant to report; the noise is standing "not yet" answers the two repositories have not written down.

Run on 2026-12-12 at each repository's `origin/main`. Both print only `group` findings (no file over the 1000-line ceiling, so the ratchet is silent) and exit 1, which a `warn` gate reports as `failed`.

| repository | findings | directory packages | single-file top-level modules |
|---|---|---|---|
| relais (`crates/relais/src`) | 13 | 9: runner 14901, programme 9704, coordinator 3454, doctor 2561, shared_state 2511, adapter 2193, install 2018, context 1878, hook 1671 | 4: prune 807, seed 652, reap 378, quiet 350 |
| sre-agent (`src/sre_agent`) | 17 | 4: tools 3967, agents 954, diag_shell 648, scripts 324 | 13: deferred_loop 900, schemas 754, config 685, posture 652, recovery 508, playbooks 414, manifest_grounding 395, admin 386, executor 382, drift_detector 352, kubeopencode_runner 341, llm_backoff 338, policy 330 |

Sorting:
- **Real:** the 13 directory packages. Each is 1 to 50 times the 300-line group limit; ADR-0089 answers one with a `holds-until:` waiver in the group's entry file ("not yet"), a recorded partial boundary, or a split.
- **Single-file modules (17):** counted by design. The plan (2026-11-29-size-check-in-greenspotter, Phase 4) defines groups as "top-level modules under `package_root`, the t04 grouping rule", and `docs/formats.md` counts them. Excluding them would change what ADR-0089 decided ("a warn for each group of at least 300 lines"), which only a record in `decisions` that replaces it can do. They are the same standing question, answered the same way.
- **Pack declaration:** `pre-push greenspotter-size-tree … warn greenspotter size --tree` is as the ADR says (warn, pre-push). greengate reads a `warn` check that exits 1 as `failed`; that is its documented outcome, not a mis-declaration.
- **Not done, on purpose:** a ratchet on groups against the merge-base (report only new or grown groups). It is a design change to a decided signal, so it is not made here.

Why the gate stays red: the 30 findings never go away until each repository answers them, so every land prints `did not pass`. The fix is the repositories', as the ADR says: write "not yet" with `holds-until: YYYY-MM-DD — <reason>` on line 1 of each group's entry file (`# …` in Python, `// …` in Rust), or set `group_lines` in `[size]` where the visible override is the honest answer.

Follow-ups, to file in the repositories concerned (not filed from here: neither has a follow-ups programme):
- relais: answer its 13 group findings (list above), or raise `group_lines`.
- sre-agent: answer its 17 group findings (list above), or raise `group_lines`.
- decisions, the person's call: whether ADR-0089's package signal should report only groups new or grown since the merge-base, as its file ratchet does, so a standing finding stops failing every land.

After the repositories answer, recount with the f35 Resolution's recipe: the `pre-push-greenspotter-size-tree` `failed` share of lands should fall from 22 of 34.
