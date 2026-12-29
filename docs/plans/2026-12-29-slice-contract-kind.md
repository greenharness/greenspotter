---
status: in-progress
branch: prog/vertical-slices/ruby-knight-build-the-slice-contract-kind-in-greenspotter
repos: [greenspotter]
ticket: decisions:vertical-slices/ruby-knight-build-the-slice-contract-kind-in-greenspotter
adrs: [decisions:ADR-0056]
plan-id: p-01MB1DBJY30FCN8F17TER2T0J0
---

# Slice isolation in the greenspotter contract

## Goal

G2: greenspotter can express and check slice isolation in a repository's
contract (decisions programme `vertical-slices`, "The shape of the slice
rule"). `check` reports a cross-slice import (relative, alias and type-only)
as a finding naming both slices.

## Design (as decided by the ticket "The shape of the slice rule")

```toml
[[architecture.slices]]
root = "app/slices/*"                       # each matched directory is a slice
entry = ["index.ts", "index.server.ts"]     # what a peer may import
shared = ["app/shared/**"]                  # imports only itself
handles = ["app/runtime.server.ts"]         # roots a slice or shared may import
```

- A slice imports itself, `shared`, a peer's entry file, and `handles` files.
- `shared` imports itself and `handles` files, no slice.
- Any other file is a composition root and imports anything.
- Every import form counts (static, `export … from`, dynamic, type-only).
- Findings: `architecture.slice-isolation`; a cycle among slices is reported
  under `components.acyclic-dependencies` when `cycles.check` is on.
- TypeScript only; test and generated files are not graph nodes.
- A file in both a slice and `shared` is a contract error (exit 3).

## Steps

1. `src/contract.rs`: parse and validate `slices`; `Slices::place_of`.
2. `src/graph/typescript.rs`, `src/graph.rs`: the rule and the slice cycles.
3. `src/layers.rs`: `layers explain` lists the units and a PATH's place.
4. Tests: contract parsing, and planted violations through the binary
   (relative, alias, type-only, dynamic, deep import, no entry, shared to
   slice, root not handled, cycle) and the passes.
5. `docs/formats.md`, README, CHANGELOG. `map/rules.toml` waits for the
   follow-up once greentopo holds `architecture.slice-isolation`
   (`greenspotter coverage` refuses a map entry for an inactive rule).
6. Release: the version bump (0.25.0) is in this PR; the tag goes on the merge commit.

## Code review
- greenspotter: backend, lang:rust, unix

<!-- panel: repos=greenspotter adds= reviewers=backend,lang:rust,lang:typescript,tui,unix body-sha=2be4d56812ce -->
