use anyhow::Result;
use tempfile::TempDir;

use super::{
    resolve_claims, unowned_consumers, ClaimFailure, ClaimKind, ClaimText, ClaimWarning,
    ConsumerReport, GitTree, StageUnits, TreeView,
};
use crate::plan::schema::{Lane, UnitFacts, UnitSpec};

const STUB_MARKER: &str = "replaced by stage plan-claims";

struct FakeTree {
    files: Vec<(String, String)>,
}

impl FakeTree {
    fn new(files: &[(&str, &str)]) -> Self {
        Self {
            files: files
                .iter()
                .map(|(path, body)| ((*path).to_string(), (*body).to_string()))
                .collect(),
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
    text.match_indices(word).any(|(start, _)| {
        let end = start + word.len();
        let before_ok = start == 0 || !is_ascii_word(bytes[start - 1]);
        let after_ok = end == bytes.len() || !is_ascii_word(bytes[end]);
        before_ok && after_ok
    })
}

impl TreeView for FakeTree {
    fn tracked_files(&self) -> Result<Vec<String>> {
        let mut paths: Vec<String> = self.files.iter().map(|(p, _)| p.clone()).collect();
        paths.sort();
        Ok(paths)
    }

    fn files_holding_word(&self, word: &str) -> Result<Vec<String>> {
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

fn sample_unit() -> UnitSpec {
    UnitSpec {
        id: "w1-store".to_string(),
        owns: vec!["src/store/load.py".to_string()],
        creates: Vec::new(),
        changes: vec!["load_store".to_string()],
        brief: "doc/plans/briefs/store/w1-store.md".to_string(),
        after: Vec::new(),
        lane: Lane::Haiku,
        facts: UnitFacts::default(),
        check: Vec::new(),
        why: String::new(),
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

// Stage `plan-claims` deletes `both_entry_points_fail_loudly_until_plan_claims_fills_them`
// and `the_git_tree_view_fails_loudly_too` when it fills the bodies.

#[test]
fn both_entry_points_fail_loudly_until_plan_claims_fills_them() {
    let tree = FakeTree::new(&[
        ("src/store/load.py", "def load_store(): pass"),
        ("src/app.py", "load_store()"),
    ]);
    let view: &dyn TreeView = &tree;
    let unit = sample_unit();
    let plan = [StageUnits {
        stage_id: "store",
        units: std::slice::from_ref(&unit),
        waive: &[],
        exempt_paths: &[],
    }];
    let texts = [ClaimText {
        source: "doc/plans/briefs/store/w1-store.md".to_string(),
        text: "Touch `src/store/load.py`.".to_string(),
    }];

    let resolve_err = resolve_claims(view, &plan, None, &texts)
        .expect_err("resolve_claims stub must fail loudly")
        .to_string();
    assert!(resolve_err.contains(STUB_MARKER), "{resolve_err}");
    assert!(resolve_err.contains("resolve_claims"), "{resolve_err}");

    let consumers_err = unowned_consumers(view, &plan, None, &[])
        .expect_err("unowned_consumers stub must fail loudly")
        .to_string();
    assert!(consumers_err.contains(STUB_MARKER), "{consumers_err}");
    assert!(
        consumers_err.contains("unowned_consumers"),
        "{consumers_err}"
    );
}

// Stage `plan-claims` deletes this test together with
// `both_entry_points_fail_loudly_until_plan_claims_fills_them` when it fills the bodies.
#[test]
fn the_git_tree_view_fails_loudly_too() {
    let dir = TempDir::new().expect("create temp dir");
    let tree = GitTree::at_head(dir.path()).expect("at_head must succeed without running git");

    let tracked_err = tree
        .tracked_files()
        .expect_err("tracked_files stub must fail loudly")
        .to_string();
    assert!(tracked_err.contains(STUB_MARKER), "{tracked_err}");
    assert!(
        tracked_err.contains("GitTree::tracked_files"),
        "{tracked_err}"
    );

    let word_err = tree
        .files_holding_word("load_store")
        .expect_err("files_holding_word stub must fail loudly")
        .to_string();
    assert!(word_err.contains(STUB_MARKER), "{word_err}");
    assert!(
        word_err.contains("GitTree::files_holding_word"),
        "{word_err}"
    );

    let exists_err = tree
        .exists("src/store/load.py")
        .expect_err("exists stub must fail loudly")
        .to_string();
    assert!(exists_err.contains(STUB_MARKER), "{exists_err}");
    assert!(exists_err.contains("GitTree::exists"), "{exists_err}");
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
