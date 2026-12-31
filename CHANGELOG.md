# Changelog

## v0.28.0

- The file-ceiling ratchet of `greenspotter size` keys each file over the ceiling by path, as the shell directory ratchet does (decisions ADR-0126): a production file over the ceiling at HEAD that was not over it at the merge-base fails (exit 1) and is listed as `files newly at or over N lines`, so a swap of two files with the count unchanged is caught. A file already over may grow, shrink or drop under; a renamed file over the ceiling reads as new.
- `greenspotter --help` and `size --help` say the ratchets key by path. The help-width test reads its command list from the `commands:` block of the top-level help and checks each `usage: greenspotter <command>` prefix.

## v0.27.0

- `greenspotter check` reports `export * from …` (and `export type * from …`) in a slice's `entry` file as an `architecture.slice-isolation` finding naming the slice, the file and the module: an entry uses named exports only. `export * as ns from …` and `export { a } from …` pass; only an entry file is judged.

## v0.26.0

- A slice finding prints greentopo's statement for `architecture.slice-isolation` (decisions ADR-0125) and no longer greenspotter's own wording. A repository that declares `[[architecture.slices]]` and vendors a decisions pack without the rule then has a `check` or `layers explain PATH` with a slice finding print nothing on stdout and exit 3 until the pack is refreshed: `greentopo add <source>`, the pack's `# source:` line.
- `greenspotter coverage` maps `architecture.slice-isolation` in `map/rules.toml`.

## v0.25.0

- `[[architecture.slices]]` in `greenspotter.toml` (`root`, `entry`, `shared`, `handles`) declares slice isolation for TypeScript: `greenspotter check` reports a file importing a peer slice's non-entry file, shared code importing a slice, and a slice importing a file outside slices and `shared` that `handles` does not list, as `architecture.slice-isolation`, relative, alias, type-only and dynamic imports alike, naming both slices. A cycle among slices is a `components.acyclic-dependencies` finding. `layers explain` shows the units.
- What greenspotter keeps of a program's output is bounded: of a build's stderr the last 16 KiB, marked when cut, and of an answer 1 GiB, past which a program that succeeded is reported as printing more than greenspotter keeps.
- A program that exits while a process it started still holds its stdout or stderr open is now reported as that (exit 3 from `cli-probe`, with the stderr read by then for a build), no longer as one that ran past its limit.
- `greenspotter layers summary` omits the `layers` line, and `layers explain` the `layers, inner first` heading, when the contract declares no layers.

## v0.24.0

- `[[cli.programs]]` in `greenspotter.toml` takes an optional `build_timeout_seconds` (1 to 86400, default 600) that sets how long `greenspotter cli-probe` lets that entry's `build` run; another value exits 3 before any build. Each build is announced on stderr with its limit, and a timed-out build names the key to set.
- The shell-directory ratchet keys each directory by path: a directory newly at or over `shell_dir_lines` fails, so a swap that leaves the count unchanged is caught (ADR-0121).
- The `greenspotter-cli-probe` pre-push row of `greengate.pack` now selects only pushes that touch `*.rs,*.ts,*.tsx,*.go,*.py` or `greenspotter.toml`, like `greenspotter-size-tree`; a docs-only push no longer builds the probed programs. Consumers pick it up on their next pack update. The default 600 s build limit is unchanged.
- `greenspotter --help` and `greenspotter size --help` are wrapped to 80 columns; the wording is unchanged.

## v0.23.1

- Release only: v0.23.0 was tagged with `npm/eslint-config` still at 0.22.1, so the release check refused it and nothing was published. The npm package now carries the same version as the crate. The shell-directory signal below is v0.23.0's change, first published here.

## v0.23.0

- `greenspotter size` gains a shell-directory signal (ADR-0109): production `*.sh` and `*.bash` files are counted by non-blank lines per immediate directory, apart from the language signals (the file ceiling, growth, function length and package groups are unchanged). Excluded: a path component `tests`, `test`, `e2e`, `hack`, `completions` or a vendored directory, a base name `test-*.sh`, `*_test.sh` or `*.test.sh`, and a generated header. `[size]` gains `shell_dir_lines` (default 800). On the committed tree each directory at or over the mark prints `warn: shell directory <dir>: <n> lines (>= <mark>)`; the number of such directories may not rise above the merge-base's (exit 1, naming the rising directory; skipped with the existing stderr line without a merge-base or in a shallow clone). `--staged` prints nothing for shell. `size count` and `size summary` gain a shell-directories line; the summary is now at most five lines (`docs/formats.md`). Exit codes are unchanged.

- failures.expected-vs-defect's Rust pattern also skips a `mod` under `#[cfg(all(test, …))]` (with `test` as a direct argument of `all`), which compiles only under test like the `#[cfg(test)]` module it already skipped. `cfg(any(test, …))`, `cfg(not(test))` and `test` nested deeper stay candidates. On origin/main this drops greenbelay's rust-panic candidates over a whole tree from 263 to 22 and amont's from 284 to 16. The rule's Checked-by line names the exclusion (decisions#585, ADR-0044 Log 2026-12-11).
- `greenspotter learn` counts spellings of one `fine` clause together: a clause quoted with or without surrounding quotes, a period inside or after them, or a trailing reviewer's note (`"X"`, `"X."`, `"X".`, `"X" (note)`, `"X" — note`) is one group whose count is the sum, shown as its most frequent spelling, so a recurring clause reaches the 5-quote threshold once. A clause that opens with `"` counts as the quoted span (inner quotes kept); any other drops trailing `(…)` notes and `.,;:`. `ruled:` lines within a group are in (tree, candidate) order.
- `greenspotter learn`: when spellings of one `fine` clause tie on count, the group shows the one with the fewest chars (the rule text, not a long reviewer note), then the byte-first.
- serde_json 1.0.157: clears RUSTSEC-2026-0649, -0650, -0659; output unchanged.
- `greenspotter learn` sets aside rulings whose clause contradicts the verdict and counts them nowhere: a `violation` whose clause opens `none` (`none. fine: ...`) or `no. fine`, and a `fine` whose clause opens `unruled` or `I did not read`. One line on stderr says how many of each; stdout and the exit status are unchanged. Over `--since 2026-11-13` on one machine that is 21 violation rulings of 2312 (old-format rows were already skipped), written by greenbelay.

## v0.22.1

- `greenspotter candidates --base <tree>` takes a tree as its own base, so a first push to an empty origin (base = the empty tree) no longer fails with "object is a tree, not a commit" (#78).

## v0.22.0

- `greenspotter size` (ADR-0089, programme code-size-signals): four size signals, warn only, silent in a repository with no `[size]` section in `greenspotter.toml` (`ceiling`, `growth_lines`, `growth_days`, `function_lines`, `group_lines`, `package_root`). Growth: a staged file over the ceiling (1000 non-blank production lines) that grew 200 lines in 30 days. Function length: a function over 100 non-blank lines, measured by ast-grep on the staged blobs. A count ratchet: the number of production files over the ceiling may not rise against the merge-base (`size --tree`). Package groups: each top-level group of 300 or more production lines under `package_root`. A `holds-until: YYYY-MM-DD — <reason>` comment above the mark waives it; an expired waiver is a finding of its own. `size count --tree` prints the counts; `size summary` prints `greenspotter.size-summary/1` (at most 4 lines of 80 columns, documented in `docs/formats.md`). `greengate.pack` gains a pre-commit and a pre-push `size` row, both `warn`. Missing history (a shallow clone, no base ref) skips only the signals that need it, with one line on stderr; a missing ast-grep skips only function length.

## v0.21.0

- `adr-lint.toml` is no longer read (ADR-0073's one fallback, removed once the fleet sweep renamed the files): a repository with only that file has no contract, and `check`, `candidates`, `layers` and `cli-probe` print no old-name warning. The fix is `git mv adr-lint.toml greenspotter.toml`. The `greengate.pack` rows no longer list the old name. The `sync` `adrLint` import refusal stays: it reads no file, it refuses an old ESLint config.

## v0.20.1

- The release publishes `@greenharness/greenspotter-eslint-config` with npm trusted publishing: the job's OIDC token is the only credential, with npm 11.6.2 and no `NPM_TOKEN`. 0.20.0's npm publish failed because the token could not create the new package; 0.20.1 is the package's first real version on npm. The binaries are unchanged from 0.20.0.

## v0.20.0

- adr-lint is now greenspotter (ADR-0072), at `greenharness/greenspotter`: the binary `greenspotter`, the config file `greenspotter.toml`, the environment variables `GREENSPOTTER_*`, the npm package `@greenharness/greenspotter-eslint-config` (exports `greenspotter()` and `greenspotterTyped()`, rule ids `greenspotter/*`) and the tap formula `greenspotter`. The decisions program it calls is `greentopo` (`GREENSPOTTER_GREENTOPO`). The commands, flags, JSON fields and exit codes are unchanged. No alias ships; the old release assets, pack shas and `fredericrous/adr-lint` URLs keep resolving through the repository transfer.
- One fallback read, until the fleet sweep renames the files (ADR-0073): a repository that has only `adr-lint.toml` is read as before, with one `warning:` line on stderr (nothing on stdout, no JSON change); with both files, `greenspotter.toml` wins and the warning says the old one is ignored, and when the two differ it says so. Messages name the file actually read. `candidates --head` tries `greenspotter.toml`, then `adr-lint.toml`.
- The stored formats are `greenspotter.candidates/1`, `greenspotter.ruling/1` and `greenspotter.contracts/1`, written and read under the new ids only. `ruling-record --check` refuses an `adr-lint.ruling/1` row as an unknown format. `learn --from` skips rows written under the old name as history and prints one stderr line with their count. The ruling `tool` is `greenbelay` or `relais` (`amont-agent` is dropped).
- `learn --from` and `ruling-record --check` number a bad row by its line in the file (skipped old rows included). `sync`'s `adrLint` refusal is two stderr lines: the first starts with the path and ends `nothing written`, the second names the `eslint-disable` rule ids. `candidates` prints the same one old-name warning as `check`.
- `greenspotter sync` writes `import {greenspotter} from "@greenharness/greenspotter-eslint-config"` and demands that package at 0.20.0 or later. A config that still imports `adrLint`, from any package, is refused before anything is written, in any language, with exit 1 and a message naming the rename.

## v0.19.0

- `adr-lint sync` refuses an `adrLint` import from any package other than `@aval-adr/eslint-config`, not only from the design system's config: the sync would add a second `adrLint` binding, which ESLint cannot load. The names `@duro-app/eslint-config` and `@greenharness/greenrack-eslint-config` are no longer special; nothing is written and the exit is 1, as before for the greenrack config.
- The Python, Go and Rust `names.reveal-intent` candidates mark a weak name in the binding positions v0.18.1 left out: a Python `with … as f` or `except … as e` alias and a walrus target (`n := …`); a Go variadic parameter, a type-switch binding (`switch v := x.(type)`), a select receive (`case m := <-ch`), a `const` name and an interface method's parameters and named results; the parameters of a Rust trait method signature without a body (`fn get(&self, p: &str);`). Only `i`, `j` and `k` stay unmarked; a select receive with `=` reuses a name and declares none.

## v0.18.1

- The Rust `names.reveal-intent` candidate marks a weak name wherever a pattern binds it, not only in a plain `let x =`: inside `let Ok(p) = … else`, a tuple or struct destructuring, `if let`, `while let`, a match arm (not its guard) and a `for` loop. A `for` variable is no longer exempt as a whole: only `i`, `j` and `k` stay unmarked, and a closure parameter and a function parameter written as a pattern (`mut d`, `(p, q)`, `&x`) are marked like any other binding. A path, a tuple-struct name or a range bound (`Kind::A`, `P(x)`, `0..=N`) names an existing item, and an array length in a parameter's type (`[u8; N]`) is a read; both stay unmarked. Before, `for p in paths` and `let Ok(p) = p.canonicalize() else { … }` reached a reviewer unmarked.
- The Python and Go `names.reveal-intent` candidates mark a weak name in the loop and parameter positions the Rust candidate covers: a Python `for` or comprehension target, a tuple, starred or `self.d` assignment target, a lambda, typed or default `def` parameter, a `*args` or `**kwargs` parameter; a Go `range` variable, the init of a three-clause `for`, and a function or method parameter, receiver, named result or function-literal parameter. Only `i`, `j` and `k` stay unmarked, as the conventional loop index. A Go `range` with `=` reuses a name and declares none. A name read as the object of a subscript or attribute target (`d[0] = 1`, `cfg.timeout = 3`) declares nothing and stays unmarked.

## v0.18.0

- `@aval-adr/eslint-config` exports `serverImportBans`, the `@typescript-eslint/no-restricted-imports` entry the `effect` preset sets (the OTel barrel and Kysely bans), and the preset uses that same value. A consumer that scopes `effect` to part of its tree restates the bans elsewhere by importing the name instead of searching the preset's blocks.
- `adr-lint sync` also refuses an `adrLint` import from the design system's new name, `@greenharness/greenrack-eslint-config`, with exit 1 and nothing written, as it does for `@duro-app/eslint-config`. Before, such a config was told to declare `@aval-adr/eslint-config` (exit 3).

## v0.17.0

- `adr-lint sync` for TypeScript targets `@aval-adr/eslint-config` (>= 0.16.0) instead of `@duro-app/eslint-config`: it adds `adrLint` to an existing import from that package or inserts `import {adrLint} from "@aval-adr/eslint-config"` after the last import (at the top of a config with none), and appends `...adrLint()` with no `stack`. Neither installed nor declared exits 3 with `declare @aval-adr/eslint-config >= 0.16.0 first: pnpm add -D @aval-adr/eslint-config@^0.16.0`; a version below 0.16.0 exits 1; a `workspace:` range passes.
- A config that imports `adrLint` from `@duro-app/eslint-config` or calls `adrLint({stack: ...})` is refused with exit 1 and nothing written. The Duro version gates (5.33, 5.38), the Duro 6 cap, the workspace-package scan and the `stack` and preset logic are removed.

## v0.16.0

- `@aval-adr/eslint-config` ships the general presets `base`, `effect` and `tests`, moved from `@duro-app/eslint-config` (ADR-0048): `base` is the recommended sets plus prettier interop and the `^_` unused-vars convention, `effect` adds the `@effect` barrel warning and the OTel barrel and Kysely import bans, `tests` bans test-id and CSS-class locators in test files. New dependencies `@eslint/js`, `eslint-config-prettier` and `@effect/eslint-plugin`.
- `adrLint({restrictedImports})` reports its decided bans under the rule id `adr-lint/no-restricted-imports`, so a preset's `@typescript-eslint/no-restricted-imports` is no longer overridden by them and both report in one file.
- `adr-lint sync` for TypeScript writes nothing and exits 1 for `@duro-app/eslint-config` 6 or later (installed, declared, or a `workspace:` range in a v6 tree): Duro 6 moved `adrLint` to `@aval-adr/eslint-config`; import it by hand, or upgrade to adr-lint 0.17.0.

## v0.15.1

- `effects.no-ambient-access` candidates: a Go file at the repository root is the root package `.`, as in a layer's `paths`, so `[architecture.ambient] paths = ["."]` covers `main.go`. 0.15.0 read it as `""` and reported its reads (found in the duro-operator pilot).

## v0.15.0

- Architecture contracts (ADR-0056): an `[architecture]` section in `adr-lint.toml` (`adr-lint.contracts/1`) declares layers inner first, `only_in` imports, `ambient` paths or modules and the cycle check. `adr-lint check` reports violations from adr-lint's own import graphs of Rust, TypeScript, Python and Go as findings of `architecture.dependency-rule`, `boundaries.own-the-interface` and `components.acyclic-dependencies`, waivable like any finding; a contract or config change reports them for every file. No new dependency.
- `adr-lint layers summary` (at most four lines, `adr-lint.layers-summary/1`, for a session start) and `adr-lint layers explain [PATH]` show the contract; read-only.
- `effects.no-ambient-access` candidates for Rust, Python and Go, kept only outside a declared `[architecture.ambient]`; with `--head` the contract is read from the commit.
- `check` prints a finding's detail lines in text mode, wrapped at 80 columns.
- The `adr-lint-check` pack row also triggers on `*.mts`, `*.cts`, `adr-lint.toml`, `tsconfig.json`, `pyproject.toml` and `go.mod`.

## v0.14.0

- `adr-lint coverage` checks the `**Reviewed by:**` line: a rule whose `Checked by:` classes are all `judge` must carry exactly one such line naming only known profiles (backend, language, platform, unix, tui, react, architect, ui-design), and a rule with any `exact` or `candidate` class must carry none. Each violation is a problem naming the rule (and the unknown profile).

## v0.13.0

- `adr-lint cli-probe` with no program reads `adr-lint.toml` at the repository root: each `[[cli.programs]]` entry is built (`build`, an argv array, 10 minute limit), warmed up once with `--version` (60 s, result ignored) and probed through `run`. With no file or no `[cli]` programs it prints `cli-probe: no [cli] programs declared` to stderr and exits 0; a failed or timed-out build exits 3 naming the program.
- `adr-lint candidates --base default` uses the first of `origin/HEAD`, `origin/main`, `main` that exists, and exits 3 when none does. `default` is a keyword: a ref literally named `default` must be given as `refs/heads/default`.
- A failed or timed-out `cli-probe` build now includes the last 20 lines of the build's stderr in the exit-3 message.
- `amont.pack` gains `adr-lint-candidates` and `adr-lint-cli-probe` pre-push rows at warn.

## v0.12.0

- `adr-lint sync` (TypeScript) writes a scoped `stack` entry, `{ name: "react", files: X }`, for a preset the config spreads only as `...react.map((c) => ({ ...c, files: X }))` (`X` an identifier or an array literal, copied as written), one entry per such spread; a preset also spread plainly stays a plain name. A scoped entry needs `@duro-app/eslint-config` 5.38.0, and the version gate then refuses an older one naming 5.38.0; plain-only configs keep the 5.33.0 minimum.

## v0.11.0

- `adr-lint cli-probe <program> [args...]` checks a CLI black-box: `-h`, `--help`, `--bogus --help` and `--version` must exit 0 and an unknown flag must exit 2, each run with stdin from /dev/null and a 10 s limit. One `PASS`/`FAIL` line per check; exit 0 all pass, 1 a failure, 2 usage, 3 the program could not be started or timed out.
- New `adr-lint learn [--since <YYYY-MM-DD>] --from <file>...`: reports reviewers' `fine` rulings per pattern id from `adr-lint.ruling/1` files, and writes nothing (it reports, it never applies). Records are keyed by (review, candidate), the last winning; `--since` drops earlier records. A `fine` clause recurring at least 5 times is listed, and its pattern gets a `proposal:` line; a rule with at least 50 rulings and more than 90% `fine` is printed as `retire candidate:`. Exit 2 on usage errors, 3 on an unreadable or invalid file.

## v0.10.0

- `adr-lint sync` now syncs Go too: golangci-lint `nolintlint` enabled with `require-explanation: true`, `require-specific: true` and `allow-unused: false`, in `.golangci.yml` or `.golangci.yaml` (version 2, edited losslessly with the new `yaml-edit` dependency; `nolintlint` in `linters.disable` or in an exclusion rule, or a weaker setting, is a conflict and nothing is written; a TOML or JSON config is refused). `--check` also runs `golangci-lint config verify` when it is installed.
- `adr-lint sync` now syncs TypeScript too: it adds `adrLint` to the `@duro-app/eslint-config` import of `eslint.config.{js,mjs,ts,mts,cts}` (an `eslint.config.cjs` is refused with exit 3: `module.exports` is not edited) and appends `...adrLint({ stack: [...] })` as the last element of the default-exported array (or the last argument of `tseslint.config(...)`/`defineConfig(...)`), with `stack` naming `react` and `effect` when the import does. Edit points come from ast-grep, the edit is text, and the result is re-parsed before it is written. `--check` also runs the repository's `node_modules/.bin/eslint --print-config`, trying up to 20 listed `.ts`/`.tsx` files until ESLint prints a config (it names the file used, and on failure gives ESLint's last error), and reports a required setting not at `error`; without ESLint installed it says so; it exits 3 when no file works or `git ls-files` fails. More than one import declaration from `@duro-app/eslint-config`, no installed or declared version, and a range with `||`, a space, a hyphen range, `x` or `*` are refused with exit 3; `>5.32.0` reads as 5.32.1 and a prerelease of 5.33.0 as below it. A `@duro-app/eslint-config` older than 5.33.0 (installed, else the lowest the `package.json` range admits) is refused with exit 1, writing nothing; an unreadable range or an aliased `adrLint` import is refused with exit 3. A config with no such import, a default export of another shape, or a symlink is refused (exit 3).

## v0.9.0

- `adr-lint sync` now syncs Python too: ruff `PGH003`, `PGH004` and `RUF100` selected, and pyright `enableTypeIgnoreComments = false` and `reportUnnecessaryTypeIgnoreComment = "error"`, in `.ruff.toml`, `ruff.toml`, `pyproject.toml` or `pyrightconfig.json` (format-preserving; an ignore of a covered code or a weaker pyright value is a conflict and nothing is written; a tool with no config is skipped). Known limits: nested ruff configs, pyright `executionEnvironments` and `extend` chains.

## v0.8.1

- Fix: a waiver comment is read only with the file's own comment leader (`#` in Python, `//` or `/*` elsewhere), so a `#` inside a Rust string literal is no longer a waiver.

## v0.8.0

- New `adr-lint sync [--check] [-C <dir>]`: writes clippy's `allow_attributes` and
  `allow_attributes_without_reason` at `deny` into Cargo.toml (workspace-aware,
  format-preserving, each file written atomically by temporary file and rename). Rust is the only language synced so far.

## v0.7.0

- New candidate patterns for `errors.never-swallowed`: a Rust `let _ =` of a call
  and a Rust `.ok();` statement, a Go blank assignment of a call or an error, a
  Python `except …: pass`. `candidates` now honours `metadata.commentExempt`
  (the function `check` uses), so these are listed only with no comment on the same line.
- `check` and `candidates` skip generated files: a comment among the first 15
  lines carries a standalone `@generated` tag, or starts with a generator's
  sentence (for example "Code generated", "Generated by") and says `DO NOT EDIT`. A
  comment that merely discusses the markers does not count.

## v0.6.0

- New npm package `@aval-adr/eslint-config` (`npm/eslint-config/`): `adrLint` and
  `adrLintTyped` flat-config factories for the decided code rules a linter
  matches exactly, published by the release workflow when `PUBLISH_NPM` is `true`.

## v0.5.0

- `amont.pack` declares the `adr-lint check` row, for amont and for amont-agent's write-time hook,
  at severity `warn`.
- `adr-lint check --json` findings carry `text`: the source line with
  whitespace trimmed and collapsed, normalized as `candidates` ids are.
- `check` skips a named or `$AMONT_FILES` path that is missing and that git
  reports as deleted, instead of exiting 3; other missing paths still exit 3.

## v0.4.0

- `adr-lint candidates --head <ref>` measures the change from the merge-base
  of <ref> and `--base` to <ref>, reading every changed file's text from
  <ref>'s git objects instead of the working tree, so a commit that is not
  checked out can be listed. The JSON `head` is then the sha of <ref>.
- A changed symlink is no longer scanned in either mode; before, the
  working-tree run followed a symlink to a source file.

## v0.3.0

- BREAKING: candidate ids now also hash the 1-based column of the match, so
  two matches on one line (two `.unwrap()` calls) get distinct ids. This
  changes every id.
- The failures.expected-vs-defect candidate patterns no longer match in test
  files nor inside a Rust `mod` carrying `#[cfg(test)]`.
- A file named `tests.rs` (Rust's out-of-line test module) now counts as a
  test file, for failures.expected-vs-defect and also for tests.no-real-waits,
  whose sleeps in `tests.rs` are now candidates.
- docs/formats.md: `adr-lint learn` is described as not yet shipped, and
  renaming a pattern id is documented as a breaking change within `/1`.

## v0.2.0

- Candidate ids now include the occurrence number of the line among the
  file's added identical lines, so identical added lines get distinct ids.
  This changes every id; acceptable before any consumer exists.
- Paths in all output use `/` separators.
- `adr-lint candidates --json` prints a versioned `adr-lint.candidates/1`
  document `{format, base, head, candidates, overflow}` instead of a bare array.
- docs/formats.md documents the candidates document and the
  `adr-lint.ruling/1` ruling-record JSONL.
- `adr-lint ruling-record --check <file>` validates a ruling-record file.

## v0.1.0

The first release (decisions ADR-0044).


- `adr-lint coverage`: checks every active governs:code constraint against `map/rules.toml`.
- `adr-lint check`: runs the exact ast-grep rules embedded in the binary.
- `adr-lint candidates`: prints candidate matches on added lines for reviewers.
