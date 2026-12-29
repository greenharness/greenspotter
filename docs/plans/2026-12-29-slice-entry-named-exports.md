---
status: in-progress
branch: prog/vertical-slices/steep-guava-check-named-exports-only-in-slice-entry-files
repos: [greenspotter]
ticket: decisions:vertical-slices/steep-guava-check-named-exports-only-in-slice-entry-files
adrs: [decisions:ADR-0125]
---

# Named exports only in slice entry files

## Goal

G2: greenspotter can express and check slice isolation in a repository's
contract. The shape of the slice rule says a slice's entry files use named
exports only (no `export *`); `check` reports an `export *` in an entry file
as an `architecture.slice-isolation` finding naming the slice and file.

## Steps

1. `src/graph/typescript/scan.rs`: `Import.star`, true for `export * from`
   and `export type * from` (not `export * as ns from`).
2. `src/graph/typescript.rs`: `Edge.star`; `slice_findings` reports a star
   edge whose importing file is an entry of its slice.
3. Tests: unit test of the star detection; a planted violation through the
   binary (entry local and package star, namespace/named/non-entry/shared/root pass).
4. `docs/formats.md`, CHANGELOG, version 0.26.0 (Cargo, lock, npm package).
5. Release: tag v0.26.0 on the merge commit.

## Code review
- greenspotter: backend, lang:rust
