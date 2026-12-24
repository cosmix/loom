use anyhow::Result;
use std::cell::RefCell;

use super::symbols::{holders, segments, too_common};
use super::{
    resolve_claims, unowned_consumers, ClaimFailure, ClaimKind, ClaimText, ClaimWarning,
    ConsumerReport, StageUnits, TreeView,
};
use crate::plan::schema::{Lane, UnitFacts, UnitSpec, WaivedPath};

struct FakeTree {
    files: Vec<(String, String)>,
    searches: RefCell<Vec<String>>,
}

impl FakeTree {
    fn new(files: &[(&str, &str)]) -> Self {
        Self {
            files: files
                .iter()
                .map(|(path, body)| ((*path).to_string(), (*body).to_string()))
                .collect(),
            searches: RefCell::default(),
        }
    }
}

fn is_ascii_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn contains_whole_word(text: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let bytes = text.as_bytes();
    bytes
        .windows(word.len())
        .enumerate()
        .any(|(start, window)| {
            let end = start + word.len();
            let before_ok = start == 0 || !is_ascii_word(bytes[start - 1]);
            let after_ok = end == bytes.len() || !is_ascii_word(bytes[end]);
            window == word.as_bytes() && before_ok && after_ok
        })
}

impl TreeView for FakeTree {
    fn tracked_files(&self) -> Result<Vec<String>> {
        let mut paths: Vec<String> = self.files.iter().map(|(p, _)| p.clone()).collect();
        paths.sort();
        Ok(paths)
    }

    fn files_holding_word(&self, word: &str) -> Result<Vec<String>> {
        anyhow::ensure!(
            !word.chars().any(|ch| ch.is_whitespace() || ch.is_control()),
            "unsearchable word"
        );
        self.searches.borrow_mut().push(word.to_string());
        let mut hits: Vec<String> = self
            .files
            .iter()
            .filter(|(_, body)| contains_whole_word(body, word))
            .map(|(p, _)| p.clone())
            .collect();
        hits.sort();
        hits.dedup();
        Ok(hits)
    }

    fn exists(&self, path: &str) -> Result<bool> {
        let trimmed = path.trim_end_matches('/');
        let prefix = format!("{trimmed}/");
        Ok(self
            .files
            .iter()
            .any(|(file, _)| file == trimmed || file.starts_with(&prefix)))
    }
}

fn inspect_tree(
    tree: &dyn TreeView,
    dir: &str,
    missing: &str,
) -> Result<(Vec<String>, bool, bool)> {
    Ok((
        tree.tracked_files()?,
        tree.exists(dir)?,
        tree.exists(missing)?,
    ))
}

#[test]
fn findings_carry_the_unit_the_stage_the_claim_and_the_reason() {
    let failure = ClaimFailure {
        kind: ClaimKind::Path,
        stage_id: "store".to_string(),
        unit_id: "w1-store".to_string(),
        claim: "src/missing.py".to_string(),
        reason: "path is neither tracked nor owned".to_string(),
    };
    assert_eq!(failure.clone(), failure);
    assert_eq!(failure.kind, ClaimKind::Path);
    assert_eq!(failure.stage_id, "store");
    assert_eq!(failure.unit_id, "w1-store");
    assert_eq!(failure.claim, "src/missing.py");
    assert_eq!(failure.reason, "path is neither tracked nor owned");

    let warning = ClaimWarning {
        kind: ClaimKind::Consumer,
        stage_id: "store".to_string(),
        unit_id: "w1-store".to_string(),
        claim: "load_store".to_string(),
        reason: "src/app.py is not owned or waived".to_string(),
    };
    assert_eq!(warning.clone(), warning);
    assert_eq!(warning.kind, ClaimKind::Consumer);
    assert_eq!(warning.stage_id, "store");
    assert_eq!(warning.unit_id, "w1-store");
    assert_eq!(warning.claim, "load_store");
    assert_eq!(warning.reason, "src/app.py is not owned or waived");

    let report = ConsumerReport::default();
    assert!(report.warnings.is_empty());
    assert!(report.notes.is_empty());
}

#[test]
fn the_trait_is_object_safe_and_takes_a_fake() {
    let tree = FakeTree::new(&[
        ("src/store/load.py", "def load_store(): pass"),
        ("src/app.py", "load_store(); load_store_v2()"),
    ]);

    let (tracked, dir_exists, missing_exists) =
        inspect_tree(&tree, "src/store", "src/other").expect("fake tree answers");
    assert_eq!(tracked, vec!["src/app.py", "src/store/load.py"]);
    assert!(dir_exists);
    assert!(!missing_exists);
    assert!(tree.exists("src/store/load.py").expect("file exists"));
    assert_eq!(
        tree.files_holding_word("load_store").expect("word search"),
        vec!["src/app.py", "src/store/load.py"]
    );
    assert_eq!(
        tree.files_holding_word("load_store_v2")
            .expect("distinct whole word"),
        vec!["src/app.py"]
    );
}

fn python_tree() -> FakeTree {
    FakeTree::new(&[
        ("src/store/load.py", "def load_store(path):"),
        ("src/app/main.py", "from store.load import load_store"),
        ("tests/test_load.py", "load_store"),
    ])
}

fn go_tree() -> FakeTree {
    FakeTree::new(&[
        (
            "internal/store/load.go",
            "package store\nfunc LoadStoreV8() {}",
        ),
        ("cmd/app/main.go", "LoadStoreV8()"),
    ])
}

fn rust_tree() -> FakeTree {
    FakeTree::new(&[
        (
            "loom/src/store.rs",
            "impl Store { pub fn load_all(&self) {} }",
        ),
        ("loom/src/report.rs", "fn load_all() {}"),
        ("loom/src/app.rs", "Store::load_all"),
    ])
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn unit(id: &str, owns: &[&str], changes: &[&str], creates: &[&str]) -> UnitSpec {
    UnitSpec {
        id: id.into(),
        owns: strings(owns),
        creates: strings(creates),
        changes: strings(changes),
        brief: format!("docs/{id}.md"),
        after: Vec::new(),
        lane: Lane::Haiku,
        effort: None,
        facts: UnitFacts::default(),
        check: Vec::new(),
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

fn input(source: &str, text: &str) -> ClaimText {
    ClaimText {
        source: source.into(),
        text: text.into(),
    }
}

fn failures(
    tree: &FakeTree,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
) -> Vec<ClaimFailure> {
    let texts: Vec<ClaimText> = plan
        .iter()
        .flat_map(|stage| stage.units)
        .map(|unit| input(&unit.brief, ""))
        .collect();
    resolve_claims(tree, plan, only_stage, &texts).unwrap()
}

fn waiver(path: &str) -> WaivedPath {
    WaivedPath {
        path: path.into(),
        reason: "Historical reference".into(),
    }
}

#[test]
fn segments_split_on_every_separator() {
    for sym in [
        "Store::load_all",
        "Store.load_all",
        "Store#load_all",
        "Store/load_all",
    ] {
        assert_eq!(segments(sym), ["Store", "load_all"]);
    }
    assert_eq!(segments("a::"), ["a"]);
    assert!(segments("").is_empty());
}

#[test]
fn the_too_common_rule_is_length_underscore_and_inner_capital() {
    for sym in ["load", "Store", "id"] {
        assert!(too_common(sym), "{sym}");
    }
    for sym in ["load_x", "LoadX", "dispatch"] {
        assert!(!too_common(sym), "{sym}");
    }
}

#[test]
fn a_changes_symbol_without_a_hit_fails() {
    for (tree, sym) in [
        (go_tree(), "LoadStoreV9"),
        (python_tree(), "load_stor"),
        (rust_tree(), "Store::load_none"),
    ] {
        let units = [unit("u1", &[], &[sym], &[])];
        assert_eq!(
            failures(&tree, &[stage("s1", &units)], None),
            [ClaimFailure {
                kind: ClaimKind::ChangesSymbol,
                stage_id: "s1".into(),
                unit_id: "u1".into(),
                claim: sym.into(),
                reason: format!("no tracked file holds {sym} as a whole word"),
            }]
        );
    }
}

#[test]
fn a_creates_symbol_outside_owns_fails() {
    let tree = python_tree();
    let mut units = [unit(
        "u1",
        &["src/app/main.py"],
        &[],
        &["load_store", "save_store"],
    )];
    assert_eq!(
        failures(&tree, &[stage("s1", &units)], None),
        [ClaimFailure {
            kind: ClaimKind::CreatesSymbol,
            stage_id: "s1".into(),
            unit_id: "u1".into(),
            claim: "load_store".into(),
            reason:
                "load_store already exists in src/store/load.py (+1 more) outside the unit's owns"
                    .into(),
        }]
    );

    units[0].owns = strings(&["src/**/*.py", "tests/*.py"]);
    assert!(failures(&tree, &[stage("s1", &units)], None).is_empty());
}

#[test]
fn a_qualified_symbol_needs_both_segments() {
    let tree = rust_tree();
    assert_eq!(
        holders(&tree, "Store::load_all").unwrap(),
        ["loom/src/app.rs", "loom/src/store.rs"]
    );
    let units = [unit(
        "u1",
        &[],
        &["Store::load_all", "Report::load_all"],
        &[],
    )];
    let unresolved = failures(&tree, &[stage("s1", &units)], None);
    assert_eq!(unresolved.len(), 1);
    assert_eq!(unresolved[0].claim, "Report::load_all");

    for (tree, sym, path) in [
        (python_tree(), "store.load_store", "src/app/main.py"),
        (go_tree(), "store.LoadStoreV8", "internal/store/load.go"),
    ] {
        assert_eq!(holders(&tree, sym).unwrap(), [path]);
        let units = [unit("u1", &[], &[sym], &[])];
        assert!(failures(&tree, &[stage("s1", &units)], None).is_empty());
    }

    let units = [unit("u1", &[], &["store.load", "other.load"], &[])];
    let unresolved = failures(&python_tree(), &[stage("s1", &units)], None);
    assert_eq!(unresolved.len(), 1);
    assert_eq!(unresolved[0].claim, "other.load");
}

#[test]
fn a_too_common_name_draws_a_note_only() {
    let tree = go_tree();
    let units = [unit("u1", &[], &["load", "Store"], &[])];
    let plan = [stage("s1", &units)];
    assert!(failures(&tree, &plan, None).is_empty());
    let report = unowned_consumers(&tree, &plan, None, &[]).unwrap();
    assert!(report.warnings.is_empty());
    assert_eq!(report.notes, [
        "s1/u1: 'load' is too common to check; qualify it with its type, module or package (Type::load, module.load, pkg/load)",
        "s1/u1: 'Store' is too common to check; qualify it with its type, module or package (Type::Store, module.Store, pkg/Store)",
    ]);

    for changes in [&[][..], &["run"][..]] {
        let units = [unit("u1", &[], changes, &["run"])];
        let plan = [stage("s1", &units)];
        assert!(failures(&tree, &plan, None).is_empty());
        let report = unowned_consumers(&tree, &plan, None, &[]).unwrap();
        assert!(report.warnings.is_empty());
        assert_eq!(report.notes, [
            "s1/u1: 'run' is too common to check; qualify it with its type, module or package (Type::run, module.run, pkg/run)",
        ]);
    }
    assert!(tree.searches.borrow().is_empty());
}

#[test]
fn an_unowned_consumer_warns_and_owning_or_waiving_clears_it() {
    let tree = python_tree();
    let source_units = [unit("u1", &["src/store/load.py"], &["load_store"], &[])];
    let owner_units = [unit("u2", &["src/app/*.py"], &["dispatch"], &[])];
    let source = stage("s1", &source_units);
    let owner = stage("s2", &owner_units);
    let waive = [waiver("tests/test_load.py")];
    let waived = StageUnits {
        waive: &waive,
        ..stage("s3", &[])
    };

    let report = unowned_consumers(&tree, &[source], Some("s1"), &[]).unwrap();
    assert_eq!(report.warnings.len(), 2);
    assert_eq!(
        report.warnings[0],
        ClaimWarning {
            kind: ClaimKind::Consumer,
            stage_id: "s1".into(),
            unit_id: "u1".into(),
            claim: "load_store".into(),
            reason: "src/app/main.py holds load_store; no unit owns it and no waive lists it"
                .into(),
        }
    );
    let missing_test = &report.warnings[1];
    assert_eq!(
        missing_test.reason,
        "tests/test_load.py holds load_store; no unit owns it and no waive lists it"
    );

    for (other, remaining) in [(owner, missing_test), (waived, &report.warnings[0])] {
        let report = unowned_consumers(&tree, &[source, other], Some("s1"), &[]).unwrap();
        assert_eq!(report.warnings, std::slice::from_ref(remaining));
    }
    tree.searches.borrow_mut().clear();
    let report = unowned_consumers(&tree, &[source, owner, waived], Some("s1"), &[]).unwrap();
    assert!(report.warnings.is_empty());
    assert_eq!(*tree.searches.borrow(), ["load_store"]);
}

#[test]
fn over_fifty_consumers_make_one_line() {
    let units = [unit("u1", &[], &["LoadStoreV8"], &[])];
    let plan = [stage("s1", &units)];
    let mut tree = FakeTree::new(&[]);
    tree.files = (0..50)
        .rev()
        .map(|index| (format!("cmd/app/file{index:02}.go"), "LoadStoreV8()".into()))
        .collect();
    let report = unowned_consumers(&tree, &plan, None, &[]).unwrap();
    assert_eq!(report.warnings.len(), 50);

    tree.files
        .push(("cmd/app/file50.go".into(), "LoadStoreV8()".into()));
    let report = unowned_consumers(&tree, &plan, None, &[]).unwrap();
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].reason, concat!(
        "51 files hold LoadStoreV8 and no unit owns them, e.g. ",
        "cmd/app/file00.go, cmd/app/file01.go, cmd/app/file02.go, cmd/app/file03.go, cmd/app/file04.go",
    ));
}

#[test]
fn the_plan_and_its_briefs_are_no_hits() {
    let body = "load_stor migrate_store";
    let tree = FakeTree::new(&[("docs/plan.md", body), ("docs/extra.md", body)]);
    let units = [unit("u1", &[], &["load_stor"], &["migrate_store"])];
    let plan = [stage("s1", &units)];
    let texts = [
        input(&units[0].brief, ""),
        input("docs/plan.md", body),
        input("docs/extra.md", body),
    ];
    let unresolved = resolve_claims(&tree, &plan, None, &texts).unwrap();
    assert_eq!(unresolved.len(), 1);
    assert_eq!(unresolved[0].kind, ClaimKind::ChangesSymbol);
    assert_eq!(unresolved[0].claim, "load_stor");

    let unresolved = resolve_claims(&tree, &plan, None, &texts[..2]).unwrap();
    assert_eq!(unresolved.len(), 1);
    assert_eq!(unresolved[0].kind, ClaimKind::CreatesSymbol);
    assert_eq!(
        unresolved[0].reason,
        "migrate_store already exists in docs/extra.md outside the unit's owns"
    );
}

#[test]
fn a_symbol_another_unit_creates_may_be_changed() {
    let tree = go_tree();
    let creator = unit("u1", &[], &[], &["store/LoadStoreV9"]);
    let changer = unit("u2", &[], &["store.LoadStoreV9"], &[]);
    let plan = [
        stage("skeleton", std::slice::from_ref(&creator)),
        stage("later", std::slice::from_ref(&changer)),
    ];
    assert!(failures(&tree, &plan, None).is_empty());
    let unresolved = failures(&tree, &plan, Some("later"));
    assert_eq!(unresolved.len(), 1);
    assert_eq!(unresolved[0].claim, "store.LoadStoreV9");

    let units = [creator, changer];
    assert!(failures(&tree, &[stage("combined", &units)], Some("combined")).is_empty());
}

#[test]
fn a_different_qualifier_or_the_same_unit_cannot_resolve_a_missing_change() {
    let tree = go_tree();
    let mut units = [
        unit("u1", &[], &["store.LoadStoreV9"], &["store.LoadStoreV9"]),
        unit("u2", &[], &[], &["other.LoadStoreV9"]),
    ];
    let unresolved = failures(&tree, &[stage("s1", &units)], None);
    assert_eq!(unresolved.len(), 1);
    assert_eq!(unresolved[0].kind, ClaimKind::ChangesSymbol);

    units[1].creates = strings(&["LoadStoreV9"]);
    assert!(failures(&tree, &[stage("s1", &units)], None).is_empty());
}

#[test]
fn generated_and_contract_files_are_no_hits() {
    let tree = FakeTree::new(&[
        ("web/dist/app.js", "load_store"),
        ("tests/test_contract.py", "load_store"),
        ("docs/design.md", "load_store"),
    ]);
    let exemptions = strings(&["web/dist/**", "tests/test_contract.py"]);
    let waive = [waiver("docs/design.md")];
    let other = StageUnits {
        exempt_paths: &exemptions,
        ..stage("s2", &[])
    };
    let creator = [unit("u1", &[], &[], &["load_store"])];
    let unresolved = failures(&tree, &[stage("s1", &creator), other], Some("s1"));
    assert_eq!(unresolved.len(), 1);
    assert_eq!(
        unresolved[0].reason,
        "load_store already exists in docs/design.md outside the unit's owns"
    );

    let other = StageUnits {
        waive: &waive,
        ..other
    };
    assert!(failures(&tree, &[stage("s1", &creator), other], Some("s1")).is_empty());

    let changer = [unit("u1", &[], &["load_store"], &[])];
    let plan = [stage("s1", &changer), other];
    let report = unowned_consumers(&tree, &plan, Some("s1"), &[]).unwrap();
    assert!(report.warnings.is_empty());
}

#[test]
fn the_plan_and_its_briefs_are_never_consumers() {
    let tree = FakeTree::new(&[("docs/plan.md", "load_store"), ("docs/u1.md", "load_store")]);
    let units = [unit("u1", &[], &["load_store"], &[])];
    let plan = [stage("s1", &units)];
    let excluded = strings(&["docs/plan.md", "docs/u1.md"]);
    assert!(unowned_consumers(&tree, &plan, None, &excluded)
        .unwrap()
        .warnings
        .is_empty());
    assert_eq!(
        unowned_consumers(&tree, &plan, None, &[])
            .unwrap()
            .warnings
            .len(),
        2
    );
}

#[test]
fn unsearchable_symbols_report_failures_without_aborting_the_scan() {
    let tree = go_tree();
    let units = [unit(
        "u1",
        &[],
        &["bad id", "store.LoadStoreV8"],
        &["store\n.LoadStoreV8"],
    )];
    let plan = [stage("s1", &units)];
    let unresolved = failures(&tree, &plan, None);
    assert_eq!(unresolved.len(), 2);
    assert_eq!(unresolved[0].kind, ClaimKind::ChangesSymbol);
    assert_eq!(unresolved[1].kind, ClaimKind::CreatesSymbol);
    for failure in unresolved {
        assert_eq!(
            failure.reason,
            "symbol holds whitespace or a control character"
        );
    }
    let report = unowned_consumers(&tree, &plan, None, &[]).unwrap();
    assert!(report.notes.is_empty());
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].claim, "store.LoadStoreV8");
}

#[test]
fn each_entry_point_searches_a_repeated_symbol_once() {
    let tree = go_tree();
    let units = [
        unit("u1", &[], &["store.LoadStoreV8"], &[]),
        unit("u2", &[], &["store.LoadStoreV8"], &[]),
    ];
    let plan = [stage("s1", &units)];
    assert!(failures(&tree, &plan, None).is_empty());
    assert_eq!(*tree.searches.borrow(), ["LoadStoreV8", "store"]);

    tree.searches.borrow_mut().clear();
    let report = unowned_consumers(&tree, &plan, None, &[]).unwrap();
    assert_eq!(report.warnings.len(), 2);
    assert_eq!(*tree.searches.borrow(), ["LoadStoreV8", "store"]);
}

#[test]
fn the_too_common_length_counts_characters() {
    assert!(too_common("größen"));
    assert!(!too_common("überprüf"));
    assert!(!too_common("maxÜber"));
    let tree = FakeTree::new(&[("src/sizes.py", "x = 1\n")]);
    let units = [unit("u1", &[], &["größen"], &[])];
    let plan = [stage("s1", &units)];
    assert!(failures(&tree, &plan, None).is_empty());
    let report = unowned_consumers(&tree, &plan, None, &[]).unwrap();
    assert_eq!(report.notes.len(), 1);
}

#[test]
fn a_waived_directory_or_glob_covers_a_creates_hit() {
    let tree = FakeTree::new(&[("docs/design/store.md", "migrate_store is new\n")]);
    let units = [unit("u1", &["src/store.py"], &[], &["migrate_store"])];
    for path in ["docs/**", "docs/design", "docs/design/store.md"] {
        let waive = [waiver(path)];
        let plan = [StageUnits {
            waive: &waive,
            ..stage("s1", &units)
        }];
        assert!(failures(&tree, &plan, None).is_empty(), "{path}");
    }
    assert_eq!(failures(&tree, &[stage("s1", &units)], None).len(), 1);
}

#[test]
fn at_stage_start_a_sibling_units_file_may_use_the_created_symbol() {
    let tree = FakeTree::new(&[
        ("src/orders/store.py", "def load_orders(): pass"),
        ("src/orders/api.py", "load_orders()"),
        ("src/legacy/dump.py", "def save_orders(): pass"),
    ]);
    let units = [
        unit("w1", &["src/orders/store.py"], &[], &["load_orders"]),
        unit("w2", &["src/orders/api.py"], &[], &["save_orders"]),
    ];
    let plan = [stage("s1", &units)];
    let at_start: Vec<String> = failures(&tree, &plan, Some("s1"))
        .into_iter()
        .map(|failure| failure.claim)
        .collect();
    assert_eq!(at_start, ["save_orders"]);
    let at_verify = failures(&tree, &plan, None);
    assert_eq!(at_verify.len(), 2, "{at_verify:?}");
}

#[test]
fn a_module_qualified_symbol_resolves_in_the_module_file() {
    for (path, body, sym) in [
        ("src/payments.py", "def refund(): pass", "payments.refund"),
        (
            "web/src/payments/api.ts",
            "export function refund() {}",
            "payments.refund",
        ),
        (
            "internal/payments/charge.go",
            "func Refunded() {}",
            "payments/Refunded",
        ),
    ] {
        let tree = FakeTree::new(&[(path, body), ("src/app.py", "noop()")]);
        let units = [unit("u1", &[], &[sym], &[])];
        assert_eq!(failures(&tree, &[stage("s1", &units)], None), [], "{sym}");
    }
}

#[test]
fn a_module_path_adds_no_creates_hit_and_no_consumer() {
    let tree = FakeTree::new(&[("src/payments.py", "def refund(): pass")]);
    let creating = [unit("u1", &[], &[], &["payments.refund"])];
    assert_eq!(failures(&tree, &[stage("s1", &creating)], None), []);

    let changing = [unit("u1", &[], &["payments.refund"], &[])];
    let report = unowned_consumers(&tree, &[stage("s1", &changing)], None, &[]).unwrap();
    assert_eq!(report.warnings, []);
}
