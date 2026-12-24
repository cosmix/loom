//! Tests of path claims and their resolution.

use anyhow::Result;

use crate::plan::schema::{Lane, UnitFacts, UnitSpec};

use super::paths::{owned_by, path_claims, resolve_paths};
use super::{ClaimFailure, ClaimKind, ClaimText, StageUnits, TreeView};

const PYTHON: &[&str] = &["src/store/load.py", "tests/test_load.py"];
const GO: &[&str] = &["internal/store/load.go", "go.mod"];
const RUST: &[&str] = &["loom/src/lib.rs", "loom/src/plan/mod.rs"];

struct FakeTree(Vec<String>);

impl FakeTree {
    fn new(paths: &[&str]) -> Self {
        let mut files = strings(paths);
        files.sort();
        Self(files)
    }
}

impl TreeView for FakeTree {
    fn tracked_files(&self) -> Result<Vec<String>> {
        Ok(self.0.clone())
    }

    fn files_holding_word(&self, _word: &str) -> Result<Vec<String>> {
        Ok(vec![])
    }

    fn exists(&self, path: &str) -> Result<bool> {
        Ok(self.0.iter().any(|file| {
            file == path
                || file
                    .strip_prefix(path)
                    .is_some_and(|rest| rest.starts_with('/'))
        }))
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn unit(id: &str, brief: &str, owns: &[&str]) -> UnitSpec {
    UnitSpec {
        id: id.into(),
        owns: strings(owns),
        creates: vec![],
        changes: vec![],
        brief: brief.into(),
        after: vec![],
        lane: Lane::Haiku,
        effort: None,
        facts: UnitFacts::default(),
        check: vec![],
        why: String::new(),
    }
}

fn stage<'a>(stage_id: &'a str, units: &'a [UnitSpec]) -> StageUnits<'a> {
    StageUnits {
        stage_id,
        units,
        waive: &[],
        exempt_paths: &[],
    }
}

fn text(source: &str, contents: &str) -> ClaimText {
    ClaimText {
        source: source.into(),
        text: contents.into(),
    }
}

fn path_failure(stage_id: &str, unit_id: &str, claim: &str) -> ClaimFailure {
    ClaimFailure {
        kind: ClaimKind::Path,
        stage_id: stage_id.into(),
        unit_id: unit_id.into(),
        claim: claim.into(),
        reason: "does not exist at the base and no unit owns it".into(),
    }
}

#[test]
fn a_missing_path_named_in_a_brief_fails() {
    for (files, missing) in [
        (PYTHON, "src/store/missing.py"),
        (GO, "internal/store/missing.go"),
        (RUST, "loom/src/plan/missing.rs"),
    ] {
        let tree = FakeTree::new(files);
        let units = [unit("store", "doc/brief.md", &[])];
        let plan = [stage("load", &units)];
        let brief = text(
            "doc/brief.md",
            &format!("Read `{}`, then add `{missing}`.", files[0]),
        );
        assert_eq!(
            resolve_paths(&tree, &plan, None, &[brief]).unwrap(),
            [path_failure("load", "store", missing)]
        );
    }
}

#[test]
fn a_new_file_a_unit_owns_passes() {
    for (files, new, mentions) in [
        (PYTHON, "src/store/migrate.py", "`src/store/migrate.py`"),
        (
            GO,
            "internal/store/migrate.go",
            "`internal/store/migrate.go`",
        ),
        (
            RUST,
            "loom/src/plan/claims/new.rs",
            "`loom/src/plan/claims/new.rs` in `loom/src/plan/claims/`",
        ),
    ] {
        let tree = FakeTree::new(files);
        let readers = [unit("reader", "doc/brief.md", &[])];
        let writers = [unit("writer", "doc/other.md", &[new])];
        let plan = [stage("read", &readers), stage("write", &writers)];
        let brief = text("doc/brief.md", mentions);
        assert!(resolve_paths(&tree, &plan, Some("read"), &[brief])
            .unwrap()
            .is_empty());
    }
}

#[test]
fn a_crate_relative_path_is_no_claim() {
    let tree = FakeTree::new(&["src/commands/mod.rs", GO[0], GO[1]]);
    let paths = [
        "internal/handlers/auth/login.go",
        "src/commands/status/web/config_api/tests.rs",
    ];
    let mentions = format!("`{}` and `{}`", paths[1], paths[0]);
    let top_level = strings(&["src", "internal", "go.mod"])
        .into_iter()
        .collect();
    assert_eq!(path_claims(&mentions, &top_level), paths);
    let brief = text("doc/brief.md", &mentions);
    assert!(resolve_paths(&tree, &[], None, &[brief])
        .unwrap()
        .is_empty());
}

#[test]
fn a_path_inside_a_tests_temporary_project_uses_a_placeholder_root() {
    let tree = FakeTree::new(&[
        "doc/loom/knowledge/mistakes.md",
        "doc/loom/knowledge/mistakes/INDEX.md",
    ]);
    let path = "doc/loom/knowledge/mistakes/umask-fixtures.md";
    let brief = text("doc/brief.md", &format!("`<project>/{path}`"));
    assert!(resolve_paths(&tree, &[], None, &[brief])
        .unwrap()
        .is_empty());
    let brief = text("doc/brief.md", &format!("`{path}`"));
    assert_eq!(
        resolve_paths(&tree, &[], None, &[brief]).unwrap(),
        [path_failure("", "", path)]
    );
}

#[test]
fn placeholders_urls_and_globs_are_no_claims() {
    let top_level = strings(&[
        "src",
        "loom",
        "<project>",
        "https:",
        "",
        "~",
        ".",
        "..",
        "$HOME",
    ])
    .into_iter()
    .collect();
    let mentions = concat!(
        "`<project>/a/b.py` `https://example.com/src/x.py` `src/**/*.py` ",
        "`/abs/src/x.py` `~/src/x.py` `./src/x.py` `../src/x.py` ",
        "`src/{a,b}.py` `$HOME/src/x` `src/a b.py` `src/x?.py` `load.py` ",
        "`loom/src/x>.rs` `loom/src/x\u{2003}y.rs` `unknown/file.rs`",
    );
    assert!(path_claims(mentions, &top_level).is_empty());
}

#[test]
fn a_suffix_is_cut_before_the_check() {
    let top_level = strings(&["src", "loom"]).into_iter().collect();
    let mentions = concat!(
        "`src/store/load.py::load_store` `src/store/load.py#L10` ",
        "`src/store/load.py:42` `src/store/load.py:42-60` `src/store/load.py,` ",
        "(`src/store/load.py`) `src/store/` `loom/src/lib.rs.,;:)` ",
        "`loom/src/lib.rs:42,` `loom/src/lib.rs:42-foo` `loom/src/lib.rs:12#L18::item`",
    );
    assert_eq!(
        path_claims(mentions, &top_level),
        [
            "loom/src/lib.rs",
            "loom/src/lib.rs:42-foo",
            "src/store",
            "src/store/load.py"
        ]
    );
}

#[test]
fn fenced_blocks_and_bare_prose_are_not_read() {
    let top_level = strings(&["src", "loom"]).into_iter().collect();
    let hidden = concat!(
        "```python\n",
        "`src/store/gone.py` `loom/src/gone.rs`\n",
        "```\n",
        "see src/store/gone2.py",
    );
    assert!(path_claims(hidden, &top_level).is_empty());
    let mentions = format!("{hidden}\nSee `src/store/gone.py`.");
    assert_eq!(path_claims(&mentions, &top_level), ["src/store/gone.py"]);
}

#[test]
fn only_single_backticks_on_the_same_line_delimit_spans() {
    let top_level = strings(&["src", "loom"]).into_iter().collect();
    let mentions = concat!(
        "Skip ``src/store/double.py`` and ```loom/src/triple.rs```\n",
        "Skip `src/store/unclosed.py\n",
        "loom/src/other_line.rs`\n",
        "Keep `src/store/load.py::ignored``suffix` and `loom/src/lib.rs`.\n",
    );
    assert_eq!(
        path_claims(mentions, &top_level),
        ["loom/src/lib.rs", "src/store/load.py"]
    );
}

#[test]
fn a_brief_outside_the_inputs_fails() {
    let tree = FakeTree::new(&[PYTHON[0], "doc/at-base.md"]);
    let units = [
        unit("outside", "doc/at-base.md", &[]),
        unit("input", "doc/checkout-only.md", &[]),
    ];
    let plan = [stage("a", &units)];
    let texts = [
        text("doc/checkout-only.md", ""),
        text("doc/plan.md", "`doc/checkout-only.md`"),
    ];
    assert_eq!(
        resolve_paths(&tree, &plan, None, &texts).unwrap(),
        [
            ClaimFailure {
                kind: ClaimKind::Brief,
                stage_id: "a".into(),
                unit_id: "outside".into(),
                claim: "doc/at-base.md".into(),
                reason: "is not a plan input".into(),
            },
            path_failure("", "", "doc/checkout-only.md"),
        ],
    );
}

#[test]
fn only_stage_limits_the_check() {
    let tree = FakeTree::new(&[GO[0], RUST[0]]);
    let a = [unit("reader", "doc/a.md", &[])];
    let b = [unit("writer", "doc/b.md", &[])];
    let plan = [stage("a", &a), stage("b", &b)];
    let texts = [
        text("doc/plan.md", "`loom/src/plan_file.rs`"),
        text("doc/b.md", "`loom/src/b.rs`"),
        text("doc/a.md", "`internal/store/a.go`"),
    ];
    assert_eq!(
        resolve_paths(&tree, &plan, Some("a"), &texts).unwrap(),
        [path_failure("a", "reader", "internal/store/a.go")]
    );
    assert_eq!(
        resolve_paths(&tree, &plan, None, &texts).unwrap(),
        [
            path_failure("", "", "loom/src/plan_file.rs"),
            path_failure("b", "writer", "loom/src/b.rs"),
            path_failure("a", "reader", "internal/store/a.go"),
        ]
    );
}

#[test]
fn the_first_unit_owns_a_shared_brief() {
    let tree = FakeTree::new(&[PYTHON[0], RUST[0]]);
    let a = [unit("first", "doc/shared.md", &[])];
    let b = [unit("second", "doc/shared.md", &[])];
    let plan = [stage("a", &a), stage("b", &b)];
    let texts = [text(
        "doc/shared.md",
        "`src/store/new.py` `loom/src/new.rs`",
    )];
    assert_eq!(
        resolve_paths(&tree, &plan, None, &texts).unwrap(),
        [
            path_failure("a", "first", "loom/src/new.rs"),
            path_failure("a", "first", "src/store/new.py"),
        ]
    );
    assert!(resolve_paths(&tree, &plan, Some("b"), &texts)
        .unwrap()
        .is_empty());
}

#[test]
fn a_generated_file_under_a_regenerated_glob_resolves() {
    let tree = FakeTree::new(&[
        "web/src/app.ts",
        "web/dist/index.html",
        "api/gen/__init__.py",
    ]);
    let units = [unit("client", "doc/brief.md", &[])];
    let texts = [text(
        "doc/brief.md",
        "`web/dist/app.js` and `api/gen/client.py`",
    )];
    let globs = strings(&["web/dist/**", "api/gen/**"]);
    let exempt = StageUnits {
        exempt_paths: &globs,
        ..stage("generate", &[])
    };
    let owner = stage("read", &units);
    assert!(resolve_paths(&tree, &[owner, exempt], Some("read"), &texts)
        .unwrap()
        .is_empty());
    assert_eq!(
        resolve_paths(&tree, &[owner], Some("read"), &texts).unwrap(),
        [
            path_failure("read", "client", "api/gen/client.py"),
            path_failure("read", "client", "web/dist/app.js"),
        ]
    );
}

#[test]
fn owned_by_matches_globs_directories_and_literals() {
    let glob = strings(&["src/store/*.py"]);
    assert!(owned_by("src/store/load.py", &glob));
    assert!(owned_by("src/store/.load.py", &glob));
    assert!(!owned_by("src/Store/load.py", &glob));
    assert!(!owned_by("src/store/sub/x.py", &glob));
    let file = strings(&["src/store/migrations/0001.py"]);
    assert!(owned_by("src/store/migrations", &file));
    assert!(!owned_by("src/store/migration", &file));
    assert!(owned_by("src/store/load.py", &strings(&["src/store/"])));
    let invalid = strings(&["src/[x"]);
    assert!(owned_by("src/[x", &invalid));
    assert!(!owned_by("src/x", &invalid));
}

#[test]
fn a_missing_path_in_a_new_owned_directory_fails() {
    for (files, owned, typo) in [
        (PYTHON, "src/migrate/run.py", "src/migrate/runn.py"),
        (GO, "internal/migrate/run.go", "internal/migrate/runn.go"),
        (GO, "web/dist/**", "web/app.js"),
        (RUST, "tools/gen/*.rs", "tools/gen/main.py"),
    ] {
        let tree = FakeTree::new(files);
        let units = [unit("writer", "doc/brief.md", &[owned])];
        let plan = [stage("a", &units)];
        let texts = [text("doc/brief.md", &format!("`{typo}`"))];
        assert_eq!(
            resolve_paths(&tree, &plan, None, &texts).unwrap(),
            [path_failure("a", "writer", typo)],
            "{owned}"
        );
    }
}

#[test]
fn a_tracked_file_is_no_parent_directory() {
    let tree = FakeTree::new(&["pyproject.toml", "src/store/load.py", "vendor/lib"]);
    let brief = text(
        "doc/brief.md",
        "`pyproject.toml/project` `src/store/load.py/load_store` `vendor/lib/x.go`",
    );
    assert_eq!(resolve_paths(&tree, &[], None, &[brief]).unwrap(), []);
}

#[test]
fn stacked_suffixes_and_punctuation_are_cut() {
    let top_level = strings(&["src"]).into_iter().collect();
    for mention in [
        "`src/store/load.py:42:7`",
        "`src/store/load.py:1,`",
        "`src/store/load.py:1-2.`",
        "`src/store/load.py:42):`",
    ] {
        assert_eq!(
            path_claims(mention, &top_level),
            ["src/store/load.py"],
            "{mention}"
        );
    }
}

#[test]
fn a_balanced_parenthesis_belongs_to_the_path() {
    let top_level = strings(&["src"]).into_iter().collect();
    let mentions = "`src/app/(auth)` `src/app/(auth)/` `src/app/(shop)/page.tsx)`";
    assert_eq!(
        path_claims(mentions, &top_level),
        ["src/app/(auth)", "src/app/(shop)/page.tsx"]
    );
    let tree = FakeTree::new(&["src/app/(auth)/page.tsx"]);
    let brief = text("doc/brief.md", "`src/app/(auth)` `src/app/(gone)`");
    assert_eq!(
        resolve_paths(&tree, &[], None, &[brief]).unwrap(),
        [path_failure("", "", "src/app/(gone)")]
    );
}

#[test]
fn a_double_star_entry_owns_a_bracketed_directory() {
    for entry in ["web/app/[id]/**", "web/app/[id]/*.tsx", "web/app/[id]"] {
        let owns = strings(&[entry]);
        assert!(owned_by("web/app/[id]/page.tsx", &owns), "{entry}");
        assert!(!owned_by("web/app/about/page.tsx", &owns), "{entry}");
    }
}

const SYMBOL_GO: &[&str] = &[
    "store/store.go",
    "internal/report/report.go",
    "cmd/orders/main.go",
    "go.mod",
];
const SYMBOL_PYTHON: &[&str] = &["src/orders/store.py", "src/orders/service.py"];

fn missing_paths(files: &[&str], owned: &[&str], mentions: &[&str]) -> Vec<String> {
    let tree = FakeTree::new(files);
    let units = [unit("writer", "doc/brief.md", owned)];
    let plan = [stage("a", &units)];
    let body: Vec<String> = mentions.iter().map(|claim| format!("`{claim}`")).collect();
    let texts = [text("doc/brief.md", &body.join(" "))];
    resolve_paths(&tree, &plan, None, &texts)
        .unwrap()
        .into_iter()
        .map(|failure| failure.claim)
        .collect()
}

#[test]
fn a_symbol_reference_under_an_existing_package_or_file_resolves() {
    for mention in [
        "store/store.LoadPage",
        "internal/report.First",
        "internal/report.First()",
        "cmd/orders.main",
        "store/Store.Load",
        "store/LoadOrders",
        "store/count",
        "store/store.go:LoadOrders",
        "store/store.go@main",
    ] {
        assert_eq!(
            missing_paths(SYMBOL_GO, &[], &[mention]),
            [""; 0],
            "{mention}"
        );
    }
    for mention in [
        "src/orders.store",
        "src/orders/store.py:load_orders",
        "src/orders/store.py:load_orders()",
        "src/orders/store.py:Store.load",
        "src/orders/store.py@main",
        "src/orders/store.LoadError",
    ] {
        assert_eq!(
            missing_paths(SYMBOL_PYTHON, &[], &[mention]),
            [""; 0],
            "{mention}"
        );
    }
}

#[test]
fn a_symbol_reference_into_a_planned_package_resolves() {
    let owned = &["internal/audit/audit.go"];
    assert_eq!(
        missing_paths(SYMBOL_GO, owned, &["internal/audit.Record"]),
        [""; 0]
    );
}

#[test]
fn a_missing_file_is_no_symbol_reference() {
    for (files, mention) in [
        (SYMBOL_PYTHON, "src/orders/missing.py"),
        (SYMBOL_PYTHON, "src/orders/service.ts"),
        (SYMBOL_PYTHON, "src/orders/missing.py:load"),
        (SYMBOL_PYTHON, "src/orders/.env"),
        (SYMBOL_PYTHON, "src/orders/load-all"),
        (SYMBOL_GO, "internal/report/missing.go"),
        (SYMBOL_GO, "internal/nothing.missing_fn"),
    ] {
        let found = missing_paths(files, &[], &[mention]);
        let expected = mention.split(':').next().unwrap();
        assert_eq!(found, [expected], "{mention}");
    }
    let owned = &["nodir/a.go"];
    assert_eq!(
        missing_paths(SYMBOL_GO, owned, &["nodir/Name"]),
        ["nodir/Name"]
    );
}
