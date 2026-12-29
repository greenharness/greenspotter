//! `greenspotter check` with an `[architecture]` contract over TypeScript files
//! (ADR-0056) through the binary: scratch git repositories, the real ast-grep
//! named in AST_GREP_VERSION, and a fake greentopo. Skipped locally when that
//! ast-grep is not on PATH.

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const EXPECTED_AST_GREP: &str = include_str!("../AST_GREP_VERSION");

const FAKE_GREENTOPO: &str = r#"#!/bin/sh
cat <<'JSON'
{"rules":[
{"id":"architecture.dependency-rule","active":true,"statement":"Layers."},
{"id":"architecture.slice-isolation","active":true,"statement":"Slices stay apart."},
{"id":"boundaries.own-the-interface","active":true,"statement":"Own it."},
{"id":"components.acyclic-dependencies","active":true,"statement":"No cycles."}
]}
JSON
"#;

const LAYERS: &str = r#"[[architecture.layers]]
name = "domain"
paths = ["src/domain/**/*.ts"]

[[architecture.layers]]
name = "adapters"
paths = ["src/adapters/**/*.ts"]
"#;

const ONLY_IN: &str = r#"
[[architecture.only_in]]
imports = ["@effect/sql"]
paths = ["src/adapters/**/*.ts"]
"#;

const DOMAIN_IMPORTS_ADAPTER: &str =
    "import { db } from \"../adapters/db\";\nexport const x = db;\n";

struct Repo(PathBuf);

impl Repo {
    fn new(name: &str, toml: &str) -> Repo {
        let dir =
            std::env::temp_dir().join(format!("greenspotter-ts-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok(); // a leftover from an earlier run may not exist
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let repo = Repo(dir);
        repo.write("greenspotter.toml", toml);
        repo.write("tsconfig.json", "{\"compilerOptions\":{}}\n");
        repo.write("greentopo-fake", FAKE_GREENTOPO);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                repo.0.join("greentopo-fake"),
                std::fs::Permissions::from_mode(0o755),
            )
            .expect("chmod");
        }
        repo.git(&["init", "-q"]);
        repo
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, text).expect("fixture");
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(&self.0)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn commit_all(&self) {
        self.git(&["add", "src", "greenspotter.toml", "tsconfig.json"]);
        self.git(&["commit", "-q", "-m", "base"]);
    }

    fn layers(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_greenspotter"))
            .arg("layers")
            .args(args)
            .current_dir(&self.0)
            .env_remove("GREENSPOTTER_AST_GREP")
            .env_remove("NO_COLOR")
            .env("GREENSPOTTER_GREENTOPO", self.0.join("greentopo-fake"))
            .stdin(Stdio::null())
            .output()
            .expect("greenspotter runs")
    }

    fn check(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_greenspotter"))
            .arg("check")
            .args(args)
            .current_dir(&self.0)
            .env_remove("GREENGATE_FILES")
            .env_remove("GREENSPOTTER_AST_GREP")
            .env_remove("NO_COLOR")
            .env("GREENSPOTTER_GREENTOPO", self.0.join("greentopo-fake"))
            .stdin(Stdio::null())
            .output()
            .expect("greenspotter runs")
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok(); // a leftover temp dir fails nothing
    }
}

fn real_ast_grep() -> bool {
    if !cfg!(unix) {
        eprintln!("SKIPPED: the fake greentopo is a shell script, which needs unix");
        return false;
    }
    let wanted = format!("ast-grep {}", EXPECTED_AST_GREP.trim());
    let found = Command::new("ast-grep")
        .arg("--version")
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default(); // a missing binary reads as no version
    if found == wanted {
        return true;
    }
    assert!(
        std::env::var_os("CI").is_none(),
        "CI needs `{wanted}` on PATH (found `{found}`)"
    );
    eprintln!("SKIPPED: `{wanted}` is not on PATH (found `{found}`)");
    false
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn layered(name: &str) -> Repo {
    let repo = Repo::new(name, &format!("{LAYERS}{ONLY_IN}"));
    repo.write("src/adapters/db.ts", "export const db = 1;\n");
    repo.write(
        "src/adapters/types.ts",
        "export type Row = { id: number };\n",
    );
    repo
}

#[test]
fn a_later_layer_import_is_reported_with_its_detail_lines() {
    if !real_ast_grep() {
        return;
    }
    let repo = layered("later");
    repo.write("src/domain/core.ts", DOMAIN_IMPORTS_ADAPTER);
    let out = repo.check(&["src/domain/core.ts"]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.contains("src/domain/core.ts:1:1: architecture.dependency-rule: Layers.\n"),
        "{stdout}"
    );
    let detail: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("    "))
        .collect();
    let joined = detail.join(" ");
    for expected in [
        "src/adapters/db.ts",
        "../adapters/db",
        "greenspotter.toml:5",
    ] {
        assert!(joined.contains(expected), "{expected}\n{stdout}");
    }
    let importer = joined.find("(layer `domain`) imports");
    let imported = joined.find("(layer `adapters`)");
    assert!(
        matches!((importer, imported), (Some(a), Some(b)) if a < b),
        "the importing layer is named before the imported one\n{stdout}"
    );
    assert!(detail.len() >= 2, "{stdout}");
    for line in detail {
        assert!(line.chars().count() <= 80, "{line}");
    }
}

#[test]
fn a_type_import_and_a_dynamic_import_across_layers_are_reported() {
    if !real_ast_grep() {
        return;
    }
    let repo = layered("forms");
    repo.write(
        "src/domain/typed.ts",
        "import type { Row } from \"../adapters/types\";\nexport type R = Row;\n",
    );
    repo.write(
        "src/domain/lazy.ts",
        "export const load = () => import(\"../adapters/db\");\n",
    );
    let out = repo.check(&["src/domain/typed.ts", "src/domain/lazy.ts"]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.contains("src/domain/typed.ts:1:1: architecture.dependency-rule"),
        "{stdout}"
    );
    assert!(
        stdout.contains("src/domain/lazy.ts:1:"),
        "a dynamic import counts for layers\n{stdout}"
    );
}

#[test]
fn a_suffix_exclude_leaves_a_file_in_no_layer() {
    if !real_ast_grep() {
        return;
    }
    let repo = Repo::new(
        "excludes",
        r#"[[architecture.layers]]
name = "domain"
paths = ["app/domain/**/*.ts"]

[[architecture.layers]]
name = "lib"
paths = ["app/lib/**/*.ts", "!app/lib/**/*.server.ts"]
"#,
    );
    repo.write("app/lib/util.ts", "export const util = 1;\n");
    repo.write("app/lib/db.server.ts", "export const db = 1;\n");
    repo.write(
        "app/domain/a.ts",
        "import { util } from \"../lib/util\";\nexport const a = util;\n",
    );
    repo.write(
        "app/domain/b.ts",
        "import { db } from \"../lib/db.server\";\nexport const b = db;\n",
    );
    let out = repo.check(&["app/domain/a.ts", "app/domain/b.ts"]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.contains("app/domain/a.ts:1:1: architecture.dependency-rule"),
        "{stdout}"
    );
    assert!(!stdout.contains("app/domain/b.ts"), "{stdout}");
}

#[test]
fn an_only_in_package_is_reported_in_an_unlayered_file_and_allowed_inside() {
    if !real_ast_grep() {
        return;
    }
    let repo = layered("only-in");
    repo.write(
        "src/routes/home.ts",
        "import { sql } from \"@effect/sql\";\nimport { x } from \"@effect/sql/x\";\nexport const h = [sql, x];\n",
    );
    repo.write(
        "src/adapters/pg.ts",
        "import { sql } from \"@effect/sql\";\nexport const s = sql;\n",
    );
    let out = repo.check(&["src/routes/home.ts", "src/adapters/pg.ts"]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.contains("src/routes/home.ts:1:1: boundaries.own-the-interface: Own it.\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("src/routes/home.ts:2:1: boundaries.own-the-interface"),
        "{stdout}"
    );
    assert!(!stdout.contains("src/adapters/pg.ts"), "{stdout}");
}

#[test]
fn a_waiver_on_the_import_line_gives_exit_0() {
    if !real_ast_grep() {
        return;
    }
    let repo = layered("waiver");
    repo.write(
        "src/domain/core.ts",
        "import { db } from \"../adapters/db\"; // greenspotter: allow architecture.dependency-rule -- a bridge\nexport const x = db;\n",
    );
    let out = repo.check(&["src/domain/core.ts"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
}

#[test]
fn only_tsconfig_staged_widens_to_every_file() {
    if !real_ast_grep() {
        return;
    }
    let repo = layered("tsconfig");
    repo.write("src/domain/core.ts", DOMAIN_IMPORTS_ADAPTER);
    repo.commit_all();
    let quiet = repo.check(&[]);
    assert_eq!(quiet.status.code(), Some(0), "{}", text(&quiet.stdout));
    repo.write("tsconfig.json", "{\"compilerOptions\":{\"strict\":true}}\n");
    repo.git(&["add", "tsconfig.json"]);
    let out = repo.check(&[]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.contains("src/domain/core.ts:1:1: architecture.dependency-rule"),
        "{stdout}"
    );
}

#[test]
fn unresolved_warnings_stop_at_five_then_count_the_rest() {
    if !real_ast_grep() {
        return;
    }
    let repo = layered("warnings");
    let body: String = (0..8)
        .map(|index| format!("import \"./missing{index}\";\n"))
        .collect();
    repo.write("src/domain/broken.ts", &body);
    let out = repo.check(&["src/domain/broken.ts"]);
    let stderr = text(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{}{stderr}", text(&out.stdout));
    assert_eq!(stderr.matches("cannot resolve").count(), 5, "{stderr}");
    assert!(stderr.contains("+3 more"), "{stderr}");
}

#[test]
fn a_file_in_two_layers_is_exit_3_naming_both_entries() {
    if !real_ast_grep() {
        return;
    }
    let repo = Repo::new(
        "two-layers",
        r#"[[architecture.layers]]
name = "domain"
paths = ["src/**/*.ts"]

[[architecture.layers]]
name = "adapters"
paths = ["src/adapters/**/*.ts"]
"#,
    );
    repo.write("src/adapters/db.ts", "export const db = 1;\n");
    let out = repo.check(&["src/adapters/db.ts"]);
    let stderr = text(&out.stderr);
    assert_eq!(out.status.code(), Some(3), "{}{stderr}", text(&out.stdout));
    for expected in [
        "`domain`",
        "`adapters`",
        "greenspotter.toml:1",
        "greenspotter.toml:5",
    ] {
        assert!(stderr.contains(expected), "{expected}\n{stderr}");
    }
}

fn staged_renames_repo(name: &str) -> Repo {
    let repo = layered(name);
    repo.write("src/domain/core.ts", DOMAIN_IMPORTS_ADAPTER);
    repo.write("docs/notes.md", "# notes\n\nsome text that stays similar\n");
    repo.commit_all();
    repo.git(&["add", "docs"]);
    repo.git(&["commit", "-q", "-m", "docs"]);
    repo
}

#[test]
fn a_staged_doc_rename_does_not_widen_but_a_ts_rename_does() {
    if !real_ast_grep() {
        return;
    }
    let repo = staged_renames_repo("rename");
    repo.git(&["mv", "docs/notes.md", "docs/memo.md"]);
    let quiet = repo.check(&[]);
    assert_eq!(
        quiet.status.code(),
        Some(0),
        "{}{}",
        text(&quiet.stdout),
        text(&quiet.stderr)
    );
    repo.git(&["mv", "src/adapters/types.ts", "src/adapters/rows.ts"]);
    let out = repo.check(&[]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.contains("src/domain/core.ts:1:1: architecture.dependency-rule"),
        "{stdout}"
    );
}

#[test]
fn layers_explain_a_path_never_widens_from_the_index() {
    if !real_ast_grep() {
        return;
    }
    let repo = staged_renames_repo("explain");
    repo.git(&["mv", "src/adapters/types.ts", "src/adapters/rows.ts"]);
    let out = repo.layers(&["explain", "--no-color", "src/adapters/rows.ts"]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}{}", text(&out.stderr));
    assert!(stdout.contains("findings none"), "{stdout}");
    assert!(!stdout.contains("core.ts"), "{stdout}");
}

#[test]
fn a_star_paths_pattern_with_no_target_falls_back_to_the_package() {
    if !real_ast_grep() {
        return;
    }
    let repo = layered("star");
    repo.write(
        "tsconfig.json",
        "{\"compilerOptions\":{\"paths\":{\"*\":[\"./types/*\"]}}}\n",
    );
    repo.write(
        "src/routes/home.ts",
        "import { sql } from \"@effect/sql\";\nexport const h = sql;\n",
    );
    let out = repo.check(&["src/routes/home.ts"]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.contains("src/routes/home.ts:1:1: boundaries.own-the-interface"),
        "{stdout}"
    );
}

#[test]
fn a_missing_root_dirs_root_is_one_warning_naming_it() {
    if !real_ast_grep() {
        return;
    }
    let repo = layered("rootdirs");
    repo.write(
        "tsconfig.json",
        "{\"compilerOptions\":{\"rootDirs\":[\".\",\".gen/types\"]}}\n",
    );
    repo.write("src/domain/a.ts", "export const a = 1;\n");
    repo.write("src/domain/b.ts", "export const b = 1;\n");
    let out = repo.check(&["src/domain/a.ts", "src/domain/b.ts"]);
    let stderr = text(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{}{stderr}", text(&out.stdout));
    assert_eq!(stderr.matches(".gen/types").count(), 1, "{stderr}");
}

#[test]
fn a_package_extends_warns_only_when_a_tsconfig_is_checked() {
    if !real_ast_grep() {
        return;
    }
    let repo = layered("extends");
    repo.write(
        "tsconfig.json",
        "{\"extends\":\"@tsconfig/node20/tsconfig.json\"}\n",
    );
    repo.write("src/domain/a.ts", "export const a = 1;\n");
    let without = repo.check(&["src/domain/a.ts"]);
    let stderr = text(&without.stderr);
    assert_eq!(without.status.code(), Some(0), "{stderr}");
    assert!(!stderr.contains("@tsconfig/node20"), "{stderr}");
    let with = repo.check(&["src/domain/a.ts", "tsconfig.json"]);
    let stderr = text(&with.stderr);
    assert_eq!(with.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("@tsconfig/node20"), "{stderr}");
}

#[test]
fn a_wrong_ast_grep_version_is_exit_3_with_the_expected_version() {
    if !cfg!(unix) {
        return;
    }
    let repo = layered("version");
    repo.write("fake-ast-grep", "#!/bin/sh\necho 'ast-grep 0.0.1'\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            repo.0.join("fake-ast-grep"),
            std::fs::Permissions::from_mode(0o755),
        )
        .expect("chmod");
    }
    let out = Command::new(env!("CARGO_BIN_EXE_greenspotter"))
        .args(["check", "--rule", "architecture.dependency-rule"])
        .current_dir(&repo.0)
        .env_remove("GREENGATE_FILES")
        .env_remove("NO_COLOR")
        .env("GREENSPOTTER_AST_GREP", repo.0.join("fake-ast-grep"))
        .env("GREENSPOTTER_GREENTOPO", repo.0.join("greentopo-fake"))
        .stdin(Stdio::null())
        .output()
        .expect("greenspotter runs");
    let stderr = text(&out.stderr);
    assert_eq!(out.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains(&format!("expected `ast-grep {}`", EXPECTED_AST_GREP.trim())),
        "{stderr}"
    );
}

const SLICES: &str = r#"[[architecture.slices]]
root = "app/slices/*"
entry = ["index.ts"]
shared = ["app/shared/**"]
handles = ["app/runtime.ts"]
"#;

fn sliced(name: &str, toml: &str) -> Repo {
    let repo = Repo::new(name, toml);
    repo.write("app/slices/orders/index.ts", "export const order = 1;\n");
    repo.write(
        "app/slices/orders/internal.ts",
        "export const secret = 2;\n",
    );
    repo.write(
        "app/slices/orders/types.ts",
        "export type Order = { id: number };\n",
    );
    repo.write("app/slices/billing/index.ts", "export const bill = 1;\n");
    repo.write("app/shared/util.ts", "export const util = 1;\n");
    repo.write("app/runtime.ts", "export const runtime = 1;\n");
    repo.write("app/slices/ok/index.ts", "export const ok = 1;\n");
    repo
}

fn slice_report(repo: &Repo, files: &[&str]) -> (Option<i32>, String) {
    let out = repo.check(files);
    // Detail lines are wrapped: join them so a phrase is found whole.
    let joined = format!("{}{}", text(&out.stdout), text(&out.stderr))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (out.status.code(), joined)
}

#[test]
fn a_deep_relative_import_into_a_peer_names_both_slices() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced("slice-deep", SLICES);
    repo.write(
        "app/slices/billing/pay.ts",
        "import { secret } from \"../orders/internal\";\nexport const p = secret;\n",
    );
    let (code, out) = slice_report(&repo, &["app/slices/billing/pay.ts"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains(
            "app/slices/billing/pay.ts:1:1: architecture.slice-isolation: Slices stay apart."
        ),
        "{out}"
    );
    assert!(out.contains("(slice `app/slices/billing`)"), "{out}");
    assert!(out.contains("(slice `app/slices/orders`)"), "{out}");
    assert!(out.contains("not an entry of `app/slices/orders`"), "{out}");
}

#[test]
fn a_slice_finding_without_a_greentopo_statement_is_exit_3_and_prints_nothing() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced("slice-no-statement", SLICES);
    repo.write("greentopo-fake", "#!/bin/sh\necho '{\"rules\":[]}'\n");
    repo.write(
        "app/slices/billing/pay.ts",
        "import { secret } from \"../orders/internal\";\nexport const p = secret;\n",
    );
    let out = repo.check(&["app/slices/billing/pay.ts"]);
    let stderr = text(&out.stderr);
    assert_eq!(out.status.code(), Some(3), "{}{stderr}", text(&out.stdout));
    assert_eq!(text(&out.stdout), "");
    assert!(
        stderr.contains("`architecture.slice-isolation`")
            && stderr.contains("greentopo add <source>"),
        "{stderr}"
    );
    let explain = repo.layers(&["explain", "app/slices/billing/pay.ts"]);
    let stderr = text(&explain.stderr);
    assert_eq!(explain.status.code(), Some(3), "{stderr}");
    assert_eq!(text(&explain.stdout), "");
    assert!(stderr.contains("greentopo add <source>"), "{stderr}");
}

#[test]
fn an_alias_and_a_type_only_and_a_dynamic_import_into_a_peer_are_reported() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced("slice-forms", SLICES);
    repo.write(
        "tsconfig.json",
        "{\"compilerOptions\":{\"baseUrl\":\".\",\"paths\":{\"~/*\":[\"app/*\"]}}}\n",
    );
    repo.write(
        "app/slices/billing/alias.ts",
        "import { secret } from \"~/slices/orders/internal\";\nexport const a = secret;\n",
    );
    repo.write(
        "app/slices/billing/typed.ts",
        "import type { Order } from \"../orders/types\";\nexport type T = Order;\n",
    );
    repo.write(
        "app/slices/billing/lazy.ts",
        "export const l = () => import(\"../orders/internal\");\n",
    );
    repo.write(
        "app/slices/billing/reexport.ts",
        "export { secret } from \"../orders/internal\";\n",
    );
    let files = [
        "app/slices/billing/alias.ts",
        "app/slices/billing/typed.ts",
        "app/slices/billing/lazy.ts",
        "app/slices/billing/reexport.ts",
    ];
    let (code, out) = slice_report(&repo, &files);
    assert_eq!(code, Some(1), "{out}");
    for file in files {
        assert!(
            out.split(&format!("{file}:1:"))
                .nth(1)
                .is_some_and(|rest| rest
                    .split_once(": ")
                    .is_some_and(|(_, tail)| tail.starts_with("architecture.slice-isolation:"))),
            "{file}\n{out}"
        );
    }
}

#[test]
fn an_export_star_in_a_slice_entry_names_the_slice_and_file() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced("slice-star", SLICES);
    repo.write(
        "app/slices/orders/index.ts",
        "export * from \"./internal\";\nexport * from \"zod\";\n\
         export * as ns from \"./types\";\nexport { secret } from \"./internal\";\n\
         export type * from \"./types\";\nexport * from \"./gone\";\n",
    );
    repo.write(
        "app/slices/orders/pay.ts",
        "export * from \"./internal\";\n",
    );
    repo.write("app/shared/all.ts", "export * from \"./util\";\n");
    repo.write("app/routes.ts", "export * from \"./slices/billing\";\n");
    let (code, out) = slice_report(
        &repo,
        &[
            "app/slices/orders/index.ts",
            "app/slices/orders/pay.ts",
            "app/shared/all.ts",
            "app/routes.ts",
        ],
    );
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("app/slices/orders/index.ts:1:1: architecture.slice-isolation:"),
        "{out}"
    );
    assert!(
        out.contains("app/slices/orders/index.ts:2:1: architecture.slice-isolation:"),
        "{out}"
    );
    for line in [5, 6] {
        assert!(
            out.contains(&format!(
                "app/slices/orders/index.ts:{line}:1: architecture.slice-isolation:"
            )),
            "{out}"
        );
    }
    assert!(
        out.contains(
            "entry `app/slices/orders/index.ts` of slice `app/slices/orders` re-exports `./internal` with `export *`"
        ),
        "{out}"
    );
    // Only the four star lines of the entry are findings: a namespace
    // re-export, a named one, a non-entry, shared and a root pass.
    assert_eq!(
        out.matches("architecture.slice-isolation:").count(),
        4,
        "{out}"
    );
}

#[test]
fn entries_shared_handles_roots_and_a_slice_itself_are_allowed() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced("slice-ok", SLICES);
    repo.write(
        "app/slices/billing/pay.ts",
        "import { order } from \"../orders\";\nimport { util } from \"../../shared/util\";\n\
         import { runtime } from \"../../runtime\";\nimport { bill } from \"./index\";\n\
         export const p = [order, util, runtime, bill];\n",
    );
    repo.write(
        "app/shared/more.ts",
        "import { util } from \"./util\";\nimport { runtime } from \"../runtime\";\nexport const m = [util, runtime];\n",
    );
    repo.write(
        "app/routes.ts",
        "import { secret } from \"./slices/orders/internal\";\nexport const r = secret;\n",
    );
    let (code, out) = slice_report(
        &repo,
        &[
            "app/slices/billing/pay.ts",
            "app/shared/more.ts",
            "app/routes.ts",
        ],
    );
    assert_eq!(code, Some(0), "{out}");
}

#[test]
fn shared_importing_a_slice_and_a_slice_importing_a_root_are_reported() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced("slice-shared", SLICES);
    repo.write(
        "app/shared/bad.ts",
        "import { order } from \"../slices/orders\";\nexport const b = order;\n",
    );
    repo.write("app/lib.ts", "export const lib = 1;\n");
    repo.write(
        "app/slices/billing/root.ts",
        "import { lib } from \"../../lib\";\nexport const r = lib;\n",
    );
    let (code, out) = slice_report(&repo, &["app/shared/bad.ts", "app/slices/billing/root.ts"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("app/shared/bad.ts:1:1: architecture.slice-isolation"),
        "{out}"
    );
    assert!(out.contains("shared code imports no slice"), "{out}");
    assert!(
        out.contains("app/slices/billing/root.ts:1:1: architecture.slice-isolation"),
        "{out}"
    );
    assert!(out.contains("listed in `handles`"), "{out}");
}

#[test]
fn a_slice_without_entries_is_imported_by_no_peer() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced(
        "slice-no-entry",
        "[[architecture.slices]]\nroot = \"app/slices/*\"\nshared = [\"app/shared/**\"]\n",
    );
    repo.write(
        "app/slices/billing/pay.ts",
        "import { order } from \"../orders\";\nexport const p = order;\n",
    );
    let (code, out) = slice_report(&repo, &["app/slices/billing/pay.ts"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("entries: none declared"), "{out}");
}

#[test]
fn a_cycle_between_slices_is_reported_as_a_cycle_of_slices() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced("slice-cycle", SLICES);
    repo.write(
        "app/slices/orders/a.ts",
        "import { bill } from \"../billing\";\nexport const order = bill;\n",
    );
    repo.write(
        "app/slices/billing/b.ts",
        "import { order } from \"../orders\";\nexport const bill = order;\n",
    );
    let (code, out) = slice_report(
        &repo,
        &["app/slices/orders/a.ts", "app/slices/billing/b.ts"],
    );
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("components.acyclic-dependencies"), "{out}");
    assert!(out.contains("these slices import each other:"), "{out}");
    assert!(
        out.contains("app/slices/billing -> app/slices/orders"),
        "{out}"
    );
}

#[test]
fn a_file_in_a_slice_and_in_shared_is_exit_3() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced(
        "slice-overlap",
        "[[architecture.slices]]\nroot = \"app/slices/*\"\nshared = [\"app/**\"]\n",
    );
    repo.write(
        "app/slices/billing/pay.ts",
        "import { order } from \"../orders\";\nexport const p = order;\n",
    );
    let (code, out) = slice_report(&repo, &["app/slices/billing/pay.ts"]);
    assert_eq!(code, Some(3), "{out}");
    assert!(
        out.contains("is in slice `app/slices/billing`") && out.contains("and in `shared`"),
        "{out}"
    );
}

#[test]
fn a_slice_and_shared_overlap_is_exit_3_under_the_cycle_rule() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced(
        "slice-overlap-rule",
        "[[architecture.slices]]\nroot = \"app/slices/*\"\nshared = [\"app/**\"]\n",
    );
    let (code, out) = slice_report(
        &repo,
        &[
            "--rule",
            "components.acyclic-dependencies",
            "app/slices/ok/index.ts",
        ],
    );
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("and in `shared`"), "{out}");
}

#[test]
fn with_two_units_each_sees_the_others_files_as_outside_its_slices() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced(
        "slice-two-units",
        &format!(
            "{SLICES}\n[[architecture.slices]]\nroot = \"app/other/*\"\nentry = [\"index.ts\"]\n"
        ),
    );
    repo.write("app/other/x/index.ts", "export const x = 1;\n");
    repo.write(
        "app/slices/billing/uses-other.ts",
        "import { x } from \"../../other/x\";\nexport const u = x;\n",
    );
    let (code, out) = slice_report(&repo, &["app/slices/billing/uses-other.ts"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("outside every slice"), "{out}");
}

#[test]
fn a_root_that_matches_no_file_warns_even_on_a_single_file_run() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced(
        "slice-typo-root",
        "[[architecture.slices]]\nroot = \"app/slice/*\"\nshared = [\"app/shared/**\"]\n",
    );
    let (code, out) = slice_report(&repo, &["app/shared/util.ts"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(
        out.contains("greenspotter.toml:2: slices `root` `app/slice/*` matches no file"),
        "{out}"
    );
    let good = sliced("slice-good-root", SLICES);
    let (_, quiet) = slice_report(&good, &["app/shared/util.ts"]);
    assert!(!quiet.contains("matches no file"), "{quiet}");
}

#[test]
fn a_file_cycle_across_two_slices_is_reported_over_files_and_over_slices() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced("slice-double-cycle", SLICES);
    repo.write(
        "app/slices/orders/index.ts",
        "import { bill } from \"../billing\";\nexport const order = bill;\n",
    );
    repo.write(
        "app/slices/billing/index.ts",
        "import { order } from \"../orders\";\nexport const bill = order;\n",
    );
    let (code, out) = slice_report(&repo, &["app/slices/orders/index.ts"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("these files import each other:"), "{out}");
    assert!(out.contains("these slices import each other:"), "{out}");
}

#[test]
fn the_slice_rule_can_be_selected_and_a_waiver_on_the_import_line_silences_it() {
    if !real_ast_grep() {
        return;
    }
    let repo = sliced("slice-rule-waiver", SLICES);
    repo.write(
        "app/slices/billing/pay.ts",
        "import { secret } from \"../orders/internal\";\nexport const p = secret;\n",
    );
    let (code, out) = slice_report(
        &repo,
        &[
            "--rule",
            "architecture.slice-isolation",
            "app/slices/billing/pay.ts",
        ],
    );
    assert_eq!(code, Some(1), "{out}");
    repo.write(
        "app/slices/billing/pay.ts",
        "import { secret } from \"../orders/internal\"; // greenspotter: allow architecture.slice-isolation -- a bridge\nexport const p = secret;\n",
    );
    let (code, out) = slice_report(&repo, &["app/slices/billing/pay.ts"]);
    assert_eq!(code, Some(0), "{out}");
}
