---
status: in-progress
branch: prog/vertical-slices/steep-guava-check-named-exports-only-in-slice-entry-files
repos: [greenspotter]
ticket: decisions:vertical-slices/steep-guava-check-named-exports-only-in-slice-entry-files
adrs: [decisions:ADR-0125]
plan-id: p-01MB1KQDD3YMMXGYX22FVY13A2
---

# Named exports only in slice entry files

## Review panel

📍 greenspotter · 302 words · next: implement and push. Panel: backend (sonnet-5-6).
**Verdicts:** 1 approve-with-changes; 1 carried; words 192 → 302 (×1.57).

👉 **Decide:** none — approve if a nameless `export *` in an entry should fail `check` like any slice-isolation break.
**Changed by review:** star sites recorded before resolution; Verification section; type-star planted through ast-grep.

## Picture

```
index.ts --scan--> Import{star} --> star site
                                        |
                                        v
                        slice_findings: slice-isolation
```

The scan marks a nameless re-export; the slice rule reports it when its
file is an entry.

## Goal

G2: greenspotter can express and check slice isolation in a repository's
contract. The shape of the slice rule says a slice's entry files use named
exports only (no `export *`); `check` reports an `export *` in an entry file
as an `architecture.slice-isolation` finding naming the slice and file.

## Steps

1. `src/graph/typescript/scan.rs`: `Import.star`, true for `export * from`
   and `export type * from` (not `export * as ns from`).
2. `src/graph/typescript.rs`: record each star site (file, offset,
   specifier) before resolution, so a `Left` or unresolved target is still
   judged; `slice_findings` reports a site whose file is an entry of its
   slice, with a detail that covers `export *` and `export type *` and says
   to name the exports (`export { … } from`).
3. `scan.rs`: unit test of the star detection. `tests/check_contract_typescript.rs`:
   a planted violation through the real ast-grep (entry local, package,
   `export type *` and unresolved-target star; namespace, named, non-entry,
   shared and root pass).
4. `docs/formats.md`, `CHANGELOG.md`, version 0.27.0 in `Cargo.toml`.
5. Release: tag v0.27.0 on the merge commit.

## Verification

- Entry with `export * from "./internal"`, `export * from "zod"`,
  `export type * from "./types"` and `export * from "./gone"` (unresolved):
  `check` exits 1, one `architecture.slice-isolation` finding per line.
- `export * as ns`, `export { a } from`, and `export *` in a non-entry,
  shared or root file: no finding.
- `cargo test` passes.

Observed (ast-grep as pinned in `AST_GREP_VERSION`): the planted entry reports
findings at lines 1, 2, 5 and 6 and exits 1; `export * as ns`, the named
re-export, and the non-entry, shared and root stars add none; the full suite passes.

## Non-goals

- No new rule key; no check of non-entry files; no greentopo change.

## Code review
- greenspotter: backend, lang:rust, lang:typescript, unix (tui left out: one finding's wording, read by backend)

## Full reviews (reference)

Round 1 (backend, lang:rust, lang:typescript, tui, unix): approve-with-changes, applied except tui#1 (another branch drops SLICE_RULE_STATEMENT). Round 2 backend: approve-with-changes, one low finding carried into implementation (assert each planted line; done).

<!-- panel: repos=greenspotter adds= reviewers=backend,lang:rust,lang:typescript,tui,unix body-sha=3613d8d115b5 -->
