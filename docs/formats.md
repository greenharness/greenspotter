# Formats

greenspotter owns two documented formats (ADR-0044, `harness.tool-boundaries`).
Other tools read them only through the version token each carries, never by
parsing anything else of greenspotter's (ADR-0039, `harness.cross-tool-reads`).
The owner is the lower, more stable tool, so the readers and writers conform
to this page.

Stability promise, for both formats: within one major version of a token
(`/1`), a field is never removed and never re-meant; a field may be added. A
breaking change gets a new major token (`/2`), and a reader that meets a token
it does not know refuses the data instead of guessing. A reader ignores a
field it does not know. A field documented as a closed set (`tool`,
`ruling`) gains a value only with a new major token, because a `/1` reader
refuses a value it was not told about.

Paths in every greenspotter output use `/` separators on every OS.

## `greenspotter.candidates/1`

Written by `greenspotter candidates --json`; read by greenbelay and relais, which
put the candidates in a reviewer's brief. One JSON object on stdout:

```json
{
  "format": "greenspotter.candidates/1",
  "base": "<merge-base sha>",
  "head": "<HEAD or --head sha>",
  "candidates": [
    {"id": "<64 hex>", "rule": "names.reveal-intent",
     "pattern_id": "names.reveal-intent/rust-weak-name", "pattern": "<message>",
     "path": "src/a.rs", "line": 6, "col": 9, "text": "let x = 2;"}
  ],
  "overflow": {"<rule id>": 3}
}
```

- `format`: the version token.
- `base`: the merge-base of `head` and the `--base` ref, the commit the change
  is measured from; a `--base` that names a tree is its own base, so `base` is
  that tree's id (the empty tree for a first push). `head`: the commit the diff was read at: the `--head` commit when given,
  else HEAD.
- `candidates`: the matches on lines the diff adds, at most `--max`.
  - `id`: lowercase hex sha256 of the rule id, a NUL byte, the repository-
    relative path with `/` separators, a NUL byte, the line text with
    Unicode whitespace trimmed and every run of it collapsed to one ASCII
    space, a NUL byte, the
    decimal occurrence number of the line among the diff's added lines in
    that file with the same normalised text, in file order (1 for the
    first), whether or not an earlier one was itself a candidate, a NUL byte
    and the decimal 1-based column of the match (so two matches on one line
    have distinct ids). For a
    given merge-base, file content and set of added lines the id is the
    same on any machine, and identical added lines in one file have
    distinct ids. It is not stable across edits that renumber occurrences:
    adding an identical line earlier in the same file, or measuring from a
    base that adds or removes one, shifts every later occurrence's id, so a
    ruling from an earlier review round no longer matches it. Moving a match
    to another column, as re-indenting its line does, changes its id too: the
    text drops leading whitespace but the column does not.
  - `rule`: the greentopo rule id. `pattern_id`: the stable id of the pattern
    that matched, `<rule id>/<pattern>` (an ast-grep rule id, or
    `change.a-new-dependency-is-owned/manifest-entry` for the manifest
    reader); its message may be reworded, its id is not. Renaming a pattern id
    is a breaking change within `/1`: a pattern is retired and a new id added
    instead. `pattern`: that
    pattern's message, for people. `path`: repository-relative, `/` separators. `line`, `col`:
    1-based position of the match. `text`: the normalised line text.
- `overflow`: per rule id, how many candidates `--max` cut. Always present;
  `{}` when nothing was cut.

A candidate is a line to look at, not a finding.

## `greenspotter.ruling/1`

JSON Lines: one object per line, written when a reviewer rules on a candidate.
Written by greenbelay and relais (the `tool` field says which). The only
reader today is greenspotter, through `greenspotter ruling-record --check`; no other
tool reads these records.

```json
{"format": "greenspotter.ruling/1", "review": "<reviewer id>", "tool": "relais",
 "repo": "greenspotter", "tree": "<64 hex>", "candidate": "<64 hex>",
 "rule": "names.reveal-intent", "pattern_id": "names.reveal-intent/rust-weak-name",
 "pattern": "<pattern message>",
 "ruling": "fine", "clause": "<rule-body clause>", "at": "2026-10-24T12:00:00Z"}
```

- `format`: the version token.
- `review`: the reviewer's id, such as a Claude Code agent id or a relais
  dispatch id.
- `tool`: `"greenbelay"` or `"relais"`, the tool that wrote the record.
- `repo`: the repository name.
- `tree`: the 64-hex content id of the tree the review bound.
- `candidate`: the 64-hex candidate `id` ruled on.
- `rule`, `pattern_id`, `pattern`: the candidate's rule id, pattern id and
  pattern message. `greenspotter learn` will group rulings by `pattern_id`
  once it ships, so a reworded message keeps its history.
- `ruling`: `"violation"` or `"fine"`.
- `clause`: for `fine`, the rule-body clause quoted that makes the line fine;
  for `violation`, the finding text. `greenspotter learn` counts `fine`
  clauses by their text with surrounding quotes, trailing punctuation and
  a trailing reviewer's note left out: a clause that opens with `"` counts as
  the quoted span, any other drops trailing `(…)` notes and `.,;:`.
  A ruling whose clause contradicts its verdict is set aside and left out of every
  count (it still supersedes an earlier record for the same review and
  candidate): a `violation` whose clause opens `none` or `no. fine`, a `fine`
  whose clause opens `unruled` or `I did not read`.
- `at`: an RFC 3339 UTC time in the profile `YYYY-MM-DDTHH:MM:SS[.fraction]Z`
  (uppercase `T` and `Z`, no numeric offset), as `2026-10-24T12:00:00Z`.

Every line is one record: a blank line is invalid. Records are keyed by
(`review`, `candidate`). A reader keeps the last record for a key, in file
order and, across several files, in the order the files are given, so a
reviewer corrects a ruling by writing a new line.

`greenspotter ruling-record --check <file>` validates a file: exit 0 when every
line is a valid record, 1 naming the first bad line and why, 2 on a usage
error, 3 when the file cannot be read.

## `greenspotter.toml` `[cli]`

Read by `greenspotter cli-probe` with no program argument, from the repository
root (the git top level, else the current directory).

```toml
[[cli.programs]]
name = "mytool"                      # optional; defaults to run[0]
build = ["cargo", "build", "--locked"]   # argv, run from the root, no shell
build_timeout_seconds = 900          # optional; 1 to 86400, default 600
run = ["target/debug/mytool"]        # program path, then any leading args
```

Each entry is built, started once with `--version` as a warm-up (60 s limit,
result ignored), then given the five `cli-probe` checks. `build` and `run` are
non-empty arrays of strings. A failed or timed-out build exits 3 naming the
program; no file, or no `[cli]` programs, prints
`cli-probe: no [cli] programs declared` to stderr and exits 0.

`build_timeout_seconds` is the limit on one entry's `build`, an integer from 1
to 86400, 600 when absent. Any other value exits 3 before any build, naming
the entry and the value. Before each build, stderr says
``cli-probe: building `<name>` (limit <N> s)``. A build past its limit has its
direct child killed (not its descendants) and the probe exits 3. To stop a
running probe, signal its process group: a signal to the `greenspotter` process
alone leaves the build running, with no limit on it. A build that
exited while a process it left running still holds its output open at the limit
(or 1 s after the exit, if later) is not reported as unfinished: the probe exits
3 with ``the build of `<name>` exited (<status>), but a process it left running
still held its output open at the <N> s limit; redirect that process's output
and stop the one still running (cli.programs entry <i> in <file>)``, then the
end of the build's stderr; after a non-zero status it says ``failed
(<status>), and``. The gate runner's own limits still apply on top of the key,
and the key does not change them. A greenspotter without the key ignores it and
keeps 600 s.

Of a build's stderr the last 16 KiB are kept, and its last 20 lines are shown
with the failure. When earlier bytes were dropped and the oldest kept line is
among those shown, ``[<N> earlier bytes of stderr dropped]`` stands above them.

Of any other program it runs, greenspotter keeps at most 1 GiB of the answer
(stdout). A program that exits 0 after printing more is a failure, never a cut
answer: `` `<program>` printed more than 1024 MiB, the most greenspotter keeps ``.

## `greenspotter.toml` `[architecture]`

Version token: `greenspotter.contracts/1`. Read through the shared loader
(`config::load`, from the repository root) and validated whole; a bad contract
is an error naming `greenspotter.toml:N`. `greenspotter check` enforces it;
`greenspotter layers` shows it.

```toml
[[architecture.layers]]          # listed inner first
name    = "domain"
paths   = ["app/lib/crm/domain.ts"]    # TS and Go: globs, "!" excludes
modules = ["crate::contract", "ledger"]   # Rust `crate::` paths; Python dotted

[[architecture.only_in]]
imports = ["@effect/sql", "rusqlite"]  # required, non-empty
paths   = ["app/lib/services/**"]
modules = ["crate::ledger"]            # paths or modules is required

[architecture.ambient]
paths   = ["pkg/config"]
modules = ["crate::ledger::clock"]

[[architecture.slices]]                # TypeScript only
root    = "app/slices/*"               # required: each matched directory is a slice
entry   = ["index.ts", "index.server.ts"]  # files a peer may import, relative to the slice
shared  = ["app/shared/**"]            # globs: imported by any slice, imports no slice
handles = ["app/runtime.server.ts"]    # globs: other files a slice or shared may import

[architecture.cycles]
check = true                           # the default
```

- A layer needs a unique `name` and at least one positive `paths` glob or a
  `modules` entry. A layer may import itself and the layers before it.
- Globs: `**` matches any number of path segments, `*` and `?` stay inside
  one segment. A `!` entry excludes; it applies to `paths` only.
- A module matches an entry equal to it or a prefix of it on a `::` or `.`
  boundary; the longest entry wins.
- A module listed in two layers, a path glob written in two layers, or a
  literal path another layer's globs match is a contract error (exit 3)
  naming both entries and their `greenspotter.toml` lines. A file matched by two
  layers is the same error when it is classified.
- Python cycles: the roots are the `[tool.uv.workspace]` members (minus
  `exclude`) and the root project when it holds a package; a member's `src/`
  (else its directory) is a root and a top-level package under it a module
  prefix. Cycles are among sibling modules at every package depth, each
  sibling package folded with its descendants. Imports under `TYPE_CHECKING`,
  in functions and in `try` count; a literal `importlib.import_module("a")`
  does not. Tests, `conftest.py` and generated files are not nodes.
- Python layers and `only_in`: a layer's `modules` own the modules under
  them; an import (any form, a literal `importlib.import_module` included)
  into a later layer is `architecture.dependency-rule`. An `only_in`
  `imports` entry names an external package (`psycopg` covers
  `psycopg.rows`, never `psycopg2`), allowed in the entry's `modules` and
  `paths`, reported elsewhere, layered or not, as
  `boundaries.own-the-interface`.
- Go layers and `only_in`: each `go.mod` is one module, and a directory
  belongs to its nearest `go.mod` (a nested one is its own module). A node is
  a package: a directory holding non-test `.go` files outside `vendor/`;
  generated files count, a file whose `//go:build` constraint is exactly
  `ignore` does not, other build tags are ignored. Every import spec form
  (single, grouped, aliased, `_`, `.`, raw string) is an edge. A path under
  the importing module's path is an edge to that package; any other path,
  another module of the repository included, is external. A layer's `paths`
  globs match package directories (`.` for the repository root; a nested module's root package is its directory, such as `tools`). An `only_in`
  `imports` entry matches whole path segments (`github.com/jackc/pgx`
  covers `github.com/jackc/pgx/v5`, never `github.com/jackc/pgxlisten`),
  allowed in packages matching the entry's `paths`. Go has no cycle check:
  the compiler refuses import cycles. A change to a `go.mod` reports on
  every file.
- Go skips a file when any directory segment is `testdata`, starts with `_`
  or starts with `.` (as the go tool does), and a file guarded only by a legacy
  `// +build ignore` line (no `//go:build` line before the package clause). A
  `//go:build tools` file counts: it is compiled under that tag, and its
  imports are edges.
- A TypeScript node (a `.ts`, `.tsx`, `.mts` or `.cts` file that is not a
  test or generated file), or a Go package directory, matched by the globs of
  two layers is a contract error: `greenspotter check` exits 3
  naming both layer entries and their `greenspotter.toml` lines, whether or not
  the file imports anything.
- TypeScript resolution follows `tsconfig.json`. A `paths` pattern with an
  empty prefix (`*`) that finds no file falls back to `baseUrl`, then to a
  package, as TypeScript does; a prefixed alias such as `~/*` that finds
  nothing stays unresolved and warns. A `rootDirs` entry that is not a
  directory on disk prints one warning naming it. Warnings about how a
  tsconfig is read (a package `extends`, say) print only when a `tsconfig*.json`
  is among the checked files.
- A staged deletion or rename widens `check` to every file only when the
  removed path is a source file the graphs read (`.rs`, `.ts`, `.tsx`, `.mts`,
  `.cts`, `.py`, `.go`, an `__init__.py` included), a `pyproject.toml`, a
  `go.mod`, a `tsconfig*.json` or `greenspotter.toml`; a renamed document does
  not widen. A staged added `.py` file does not widen. `layers explain PATH`
  never widens from the index.
- Exit 3 of `greenspotter layers` also covers a `-C` directory that cannot be
  entered and, for `explain PATH`, a missing ast-grep.
- TypeScript slices (`[[architecture.slices]]`, `architecture.slice-isolation`):
  `root` is a relative glob of directories, one per slice, with no `**`, `.` or `..` segment
  (`app/slices/*`); a file is in the slice whose directory holds it, at any
  depth. A slice file may import its own slice, `shared`, a peer's `entry`
  file (named relative to that slice's directory) and a `handles` file. A
  `shared` file may import `shared` and `handles` files, never a slice. A file
  in neither a slice nor `shared` is a composition root and imports anything.
  With no `entry` no slice imports another. Every import form counts: a
  relative or alias path, `import type`, `export … from` and a literal
  `import()`. A finding names the importing and the imported slice. An
  `entry` file also uses named exports only: `export * from "x"` and
  `export type * from "x"` in an entry (a local or a package module alike)
  is a finding under the same rule, naming the slice, the file and the module;
  `export * as ns from "x"` and `export { a } from "x"` are not. The finding is raised whatever the module resolves to, an
  unresolved one included. Test and
  generated files, an inline `import("x").T` type position, and imports that do not resolve to a source file (a
  `./+types/…` module, an asset), are not graph nodes and, apart from a star export written in an entry,
  are not judged.
  Several `[[architecture.slices]]` units are judged independently: a file of
  another unit's slices or `shared` is, for this unit, outside every slice, so
  list it in `handles` or keep the units' roots apart. A `root` that matches
  no file of the graph prints a warning on stderr. A
  `[[architecture.slices]]` in a repository with no TypeScript judges nothing. Slices are
  independent of layers: a file may be in both. A cycle that crosses two slices
  through files that import each other is reported twice at one site, once
  over files and once over slices. With `cycles.check`, a cycle
  among the slices of a unit (static imports folded to slices) is a
  `components.acyclic-dependencies` finding. A file in both a slice and
  `shared` is a contract error (exit 3), raised whenever the slice rule or the
  cycle check runs. `slices` is read for TypeScript only,
  and an older greenspotter rejects the key as unknown, so a repository pins
  a version that has it. Without a greentopo statement for the rule, a `check`
  (and `layers explain PATH`) with a slice finding prints no findings and exits
  3; refresh the rule pack with `greentopo add <source>`, where `<source>` is the
  `# source:` line of the vendored pack.
- Unknown keys are errors. With no `[architecture]` there is no contract.

## `greenspotter.layers-summary/1`

The stdout of `greenspotter layers summary`: at most four lines, every one at most
80 columns, nothing at all (exit 0) when `greenspotter.toml` has no
`[architecture]`.

```
architecture (greenspotter.toml, ADR-0056):
  layers   domain -> application -> adapters
  only in  rusqlite: crate::adapters
  detail   greenspotter layers explain [PATH]
```

- The `layers` line lists the layers in declared order, inner first; it is
  omitted when the contract declares none. The `only in` line is the first
  `only_in` entry, `<imports>: <paths, then modules>`; it is omitted when there
  is none. The `detail` line is fixed and always last.
- A list that does not fit ends with `, +N more`, N being the items left out.
- An unreadable or invalid contract prints nothing on stdout, the cause on
  stderr, and exits 3.

`greenspotter layers explain [PATH]` is for people and has no version token: the
whole contract, and with a PATH that file's layer, the layers it may import,
the `only_in` entries that apply to it, its place in each slices unit and its open findings as `greenspotter check
PATH` prints them. Exit 0 printed (findings included), 2 usage or a PATH
outside the tree, 3 an invalid contract, or a finding whose rule greentopo has
no statement for (refresh with `greentopo add <source>`, the vendored pack's
`# source:` line).

## Rule body lines: `**Checked by:**` and `**Reviewed by:**`

A code rule's body says how it is checked in a `**Checked by:**` line: a
comma-separated list of classes (`exact`, `candidate`, `judge`), each with an
optional parenthesised mechanism. `greenspotter coverage` reads it.

Beside it, a rule whose classes are all `judge` carries exactly one
`**Reviewed by:** <profile>[, <profile>].` line naming the code-review
profiles that rule on it. The known profiles, from ADR-0052, are
`backend`, `language`, `platform`, `unix`, `tui`, `react`, `architect`
and `ui-design` (the `KNOWN_PROFILES` constant in `src/reviewed_by.rs`).
`language` stands for every `lang:<x>`. A rule with
any `exact` or `candidate` class carries no such line. `greenspotter coverage`
reports a missing, repeated, empty or unknown-profile line, and a line on a
rule that may not carry one, as a problem naming the rule.

## Ambient-read candidate rules

The Go rule marks `time.Now`, `time.Since`, `time.Until`, `os.Getenv`,
`os.LookupEnv`, `os.Environ`, `os.ExpandEnv` and the `rand.` package
functions, except every `rand.New*` constructor (an injected seeded source,
`math/rand/v2` `NewPCG` and `NewChaCha8` included). The Python rule marks
`datetime.now`, `utcnow` and `today`, `date.today`, `time.time`,
`os.getenv`, `os.environ`, `uuid.uuid4` and the `random.` functions, except
`random.Random` and `random.seed`. Names imported with `from` (such as
`from os import environ`) are not matched.

## `greenspotter.size-summary/1`

The stdout of `greenspotter size summary`: at most five lines, every one at most
80 columns, computed on the committed tree (HEAD) with the `[size]` section of
`greenspotter.toml` (ADR-0089). It prints nothing at all (exit 0) when there is
no `[size]`.

```
size (greenspotter.toml, ADR-0089):
  files    35 over 1000 (merge-base 33); largest: src/a.rs 1500, +34 more
  growing  src/a.rs 1500 lines, +240 in 30 d (holds-until: none)
  groups   4 of 300+ lines; largest: check 910, graph 640, +2 more
  shell    2 of 800+ lines; largest: scripts 1200, ci 900
```

- Line 1 is fixed. Line 2 is the number of production files over `ceiling`, the
  number at the merge-base, and the largest files with their lines. Line 3 is
  the files over the ceiling that grew by `growth_lines` or more in
  `growth_days` days, measured at HEAD against the last commit at or before
  that window; `holds-until: <date>` replaces `none` when a current waiver
  stands above the file. Several entries are joined with `; `. Line 4 is the
  package groups of `group_lines` or more lines, with the largest. Line 5 is
  the directories whose production `*.sh` and `*.bash` files hold
  `shell_dir_lines` or more non-blank lines (default 800, ADR-0109), with the
  largest.
- A line whose data cannot be read is omitted, with the cause on stderr: a
  shallow clone or a missing base leaves out line 3 and the `(merge-base M)`
  part of line 2; no package root with source leaves out line 4. An empty line
  (no file over the ceiling, no growing file, no group, no shell directory) is omitted too; a count
  is never printed as 0. Function length is not in the summary.
- A path or name longer than the space left is cut in the middle with `…`; a
  list that does not fit ends with `, +N more`, N being the items left out.
- An unreadable or invalid `greenspotter.toml` or `[size]` prints nothing on
  stdout, the cause on stderr, and exits 3. The exit status is otherwise 0, and
  the summary is never coloured.

## `greengate.pack` rows

amont's row grammar refuses globs in bare names, so the `greenspotter-check` row
lists `tsconfig.json,tsconfig.base.json,tsconfig.app.json,tsconfig.node.json`
explicitly instead of `tsconfig*.json`; a differently named tsconfig is not
listed there.
