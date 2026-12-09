//! One test per ledger rule of `kept`: eligibility, which stored passes hold,
//! what a job records, which kept criteria must still run, and the store's
//! size cap.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::host_verify::store::{load_kept, save_kept};

fn binding() -> KeptBinding {
    KeptBinding {
        session_id: "s1".to_string(),
        policy: "p1".to_string(),
        base: "b1".to_string(),
    }
}

fn digest(contract: &str, execution: Option<&str>) -> CriterionDigest {
    CriterionDigest {
        contract: contract.to_string(),
        execution: execution.map(str::to_string),
    }
}

fn bound(contract: &str) -> Option<CriterionDigest> {
    Some(digest(contract, Some("e")))
}

fn files(entries: &[(&str, &str)]) -> TreeFiles {
    entries
        .iter()
        .map(|(path, value)| (path.to_string(), value.to_string()))
        .collect()
}

fn pass(contract: &str, tree: &str) -> KeptPass {
    KeptPass {
        digest: digest(contract, Some("e")),
        tree: tree.to_string(),
    }
}

/// A ledger whose passes are `(index, contract, tree)` over `trees`.
fn ledger(passes: &[(usize, &str, &str)], trees: &[(&str, TreeFiles)]) -> KeptPasses {
    KeptPasses {
        binding: binding(),
        passes: passes
            .iter()
            .map(|(index, contract, tree)| (*index, pass(contract, tree)))
            .collect(),
        trees: trees
            .iter()
            .map(|(id, files)| (id.to_string(), files.clone()))
            .collect(),
    }
}

fn outcome(index: usize, passed: bool, origin: RunOrigin) -> CriterionOutcome {
    CriterionOutcome {
        label: format!("acceptance-{index}"),
        passed,
        summary: String::new(),
        log: None,
        duration_ms: None,
        origin: Some(origin),
    }
}

fn set(indexes: &[usize]) -> BTreeSet<usize> {
    indexes.iter().copied().collect()
}

fn indexes(record: &KeptPasses) -> Vec<usize> {
    record.passes.keys().copied().collect()
}

fn on<'a>(id: &'a str, files: &'a TreeFiles) -> StageTree<'a> {
    StageTree { id, files }
}

#[test]
fn eligible_compares_kind_and_cache_by_equality() {
    let stage = Stage {
        stage_type: StageType::Standard,
        plan_version: 2,
        ..Default::default()
    };
    assert!(eligible(&stage, JobKind::Check, CachePolicy::Use));
    assert!(eligible(&stage, JobKind::Complete, CachePolicy::Use));
    assert!(!eligible(
        &stage,
        JobKind::VerdictComplete,
        CachePolicy::Use
    ));
    assert!(!eligible(&stage, JobKind::Freeze, CachePolicy::Use));
    assert!(!eligible(&stage, JobKind::Check, CachePolicy::Refresh));
    assert!(!eligible(&stage, JobKind::Complete, CachePolicy::Bypass));
}

#[test]
fn kept_indices_reads_the_contract_and_needs_the_tree_on_record() {
    let t1 = files(&[("a", "h")]);
    let mut stored = ledger(&[(0, "c0", "t1"), (1, "c1", "t1")], &[("t1", t1)]);
    stored.passes.get_mut(&1).unwrap().digest.execution = None;
    let now = [Some(digest("c0", None)), Some(digest("c1", Some("other")))];
    assert_eq!(
        kept_indices(Some(&stored), &binding(), &now),
        set(&[0, 1]),
        "only the contract half decides what is held"
    );

    stored.trees.clear();
    assert_eq!(kept_indices(Some(&stored), &binding(), &now), set(&[]));
}

#[test]
fn a_kept_outcome_keeps_its_original_tree_across_two_records() {
    let (t1, t2, t3) = (
        files(&[("a", "1")]),
        files(&[("a", "2")]),
        files(&[("a", "3")]),
    );
    let stored = ledger(&[(0, "c0", "t1")], &[("t1", t1.clone())]);
    let digests = [bound("c0"), bound("c1")];
    let kept_and_ran = [
        outcome(0, true, RunOrigin::Kept),
        outcome(1, true, RunOrigin::Ran),
    ];

    let first = record_passes(
        Some(stored),
        binding(),
        &digests,
        &kept_and_ran,
        on("t2", &t2),
    );
    let kept_again = [
        outcome(0, true, RunOrigin::Kept),
        outcome(1, true, RunOrigin::Cached),
    ];
    let second = record_passes(Some(first), binding(), &digests, &kept_again, on("t3", &t3));

    assert_eq!(second.passes[&0].tree, "t1");
    assert_eq!(
        second.passes[&1].tree, "t3",
        "a cached pass is stored on its tree"
    );
    let trees: Vec<&String> = second.trees.keys().collect();
    assert_eq!(trees, ["t1", "t3"]);
    assert_eq!(second.trees["t1"], t1);
}

#[test]
fn an_unselected_criterion_survives_a_subset_record() {
    let t1 = files(&[("a", "1")]);
    let t2 = files(&[("a", "2")]);
    let stored = ledger(&[(0, "c0", "t1"), (1, "c1", "t1")], &[("t1", t1)]);
    let digests = [bound("c0"), bound("c1")];

    let record = record_passes(
        Some(stored),
        binding(),
        &digests,
        &[outcome(1, true, RunOrigin::Ran)],
        on("t2", &t2),
    );

    assert_eq!(record.passes[&0].tree, "t1");
    assert_eq!(record.passes[&1].tree, "t2");
}

#[test]
fn a_failed_or_undigested_pass_and_a_changed_contract_are_dropped() {
    let t1 = files(&[("a", "1")]);
    let stored = ledger(
        &[(0, "c0", "t1"), (1, "c1", "t1"), (2, "c2", "t1")],
        &[("t1", t1.clone())],
    );
    let digests = [bound("c0"), None, bound("c2-amended"), bound("c3")];
    let outcomes = [
        outcome(0, false, RunOrigin::Ran),
        outcome(1, true, RunOrigin::Ran),
        outcome(3, true, RunOrigin::Ran),
    ];

    let record = record_passes(Some(stored), binding(), &digests, &outcomes, on("t1", &t1));

    assert_eq!(indexes(&record), [3]);
}

#[test]
fn another_binding_starts_an_empty_record() {
    let t1 = files(&[("a", "1")]);
    let stored = ledger(&[(0, "c0", "t1")], &[("t1", t1.clone())]);
    let other = KeptBinding {
        session_id: "s2".to_string(),
        ..binding()
    };
    let digests = [bound("c0"), bound("c1")];

    let record = record_passes(
        Some(stored),
        other.clone(),
        &digests,
        &[outcome(1, true, RunOrigin::Ran)],
        on("t1", &t1),
    );

    assert_eq!(record.binding, other);
    assert_eq!(indexes(&record), [1]);
}

#[test]
fn unreferenced_trees_are_pruned() {
    let (t1, t2) = (files(&[("a", "1")]), files(&[("a", "2")]));
    let stored = ledger(&[(0, "c0", "t1")], &[("t1", t1), ("t0", files(&[]))]);
    let digests = [bound("c0")];

    let failed = [outcome(0, false, RunOrigin::Ran)];
    let record = record_passes(Some(stored), binding(), &digests, &failed, on("t2", &t2));

    assert!(record.passes.is_empty());
    assert!(record.trees.is_empty(), "{:?}", record.trees);
}

#[test]
fn forget_selected_removes_only_the_selected_passes() {
    let t1 = files(&[("a", "1")]);
    let mut stored = ledger(&[(0, "c0", "t1"), (1, "c1", "t1")], &[("t1", t1)]);
    forget_selected(&mut stored, Some(&[1]));
    assert_eq!(indexes(&stored), [0]);
    forget_selected(&mut stored, None);
    assert!(stored.passes.is_empty() && stored.trees.is_empty());
}

/// Pass 0 and 1 on tree t1 (`a` at `h1`), both bound to execution `e`.
fn two_passes() -> KeptPasses {
    ledger(
        &[(0, "c0", "t1"), (1, "c1", "t1")],
        &[("t1", files(&[("a", "h1")]))],
    )
}

fn must(
    stored: &KeptPasses,
    test_runner: &[bool],
    digests: &[Option<CriterionDigest>],
    now: &TreeFiles,
    vouched: Option<&BTreeSet<String>>,
) -> BTreeSet<usize> {
    let evidence = Evidence {
        test_runner,
        digests,
        now,
        vouched,
    };
    must_run(stored, &set(&[0, 1]), evidence)
}

fn vouch(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

#[test]
fn must_run_returns_a_non_test_index_whatever_vouched_holds() {
    let digests = [bound("c0"), bound("c1")];
    let now = files(&[("a", "h1")]);
    let all = vouch(&["a", "b"]);
    let result = must(&two_passes(), &[false, true], &digests, &now, Some(&all));
    assert_eq!(result, set(&[0]));
}

#[test]
fn must_run_returns_every_kept_index_when_vouched_is_none_even_without_drift() {
    let digests = [bound("c0"), bound("c1")];
    let unchanged = files(&[("a", "h1")]);
    let result = must(&two_passes(), &[true, true], &digests, &unchanged, None);
    assert_eq!(result, set(&[0, 1]));
    let empty = vouch(&[]);
    let result = must(
        &two_passes(),
        &[true, true],
        &digests,
        &unchanged,
        Some(&empty),
    );
    assert_eq!(result, set(&[]), "an empty drift needs no vouching");
}

#[test]
fn an_unbound_or_changed_execution_digest_must_run() {
    let mut stored = two_passes();
    stored.passes.get_mut(&0).unwrap().digest.execution = None;
    let digests = [bound("c0"), Some(digest("c1", Some("e2")))];
    let unchanged = files(&[("a", "h1")]);
    let empty = vouch(&[]);
    let result = must(&stored, &[true, true], &digests, &unchanged, Some(&empty));
    assert_eq!(result, set(&[0, 1]));
}

#[test]
fn a_path_deleted_since_the_pass_is_drift() {
    let digests = [bound("c0"), bound("c1")];
    let gone = files(&[]);
    let result = must(
        &two_passes(),
        &[true, true],
        &digests,
        &gone,
        Some(&vouch(&[])),
    );
    assert_eq!(result, set(&[0, 1]));
    let vouched = vouch(&["a"]);
    let result = must(
        &two_passes(),
        &[true, true],
        &digests,
        &gone,
        Some(&vouched),
    );
    assert_eq!(result, set(&[]));
}

#[test]
fn a_path_differing_only_in_its_mode_prefix_is_drift() {
    let stored = ledger(
        &[(0, "c0", "t1"), (1, "c1", "t1")],
        &[("t1", files(&[("run.sh", "100644:h")]))],
    );
    let digests = [bound("c0"), bound("c1")];
    let executable = files(&[("run.sh", "100755:h")]);
    let result = must(
        &stored,
        &[true, true],
        &digests,
        &executable,
        Some(&vouch(&[])),
    );
    assert_eq!(result, set(&[0, 1]));
}

#[test]
fn the_change_set_value_carries_the_mode_and_the_id_differs_with_it() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    std::fs::write(dir.path().join("run.sh"), "echo\n").unwrap();
    let hashes = files(&[("run.sh", "h"), ("gone.rs", DELETED)]);
    let plain = change_set_files(dir.path(), &hashes).expect("a plain file");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.path().join("run.sh");
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let executable = change_set_files(dir.path(), &hashes).expect("an executable");
        assert_eq!(executable["run.sh"], "100755:h");
        assert_ne!(tree_id("b", &plain), tree_id("b", &executable));
    }
    assert_eq!(plain["run.sh"], "100644:h");
    assert_eq!(plain["gone.rs"], DELETED);
}

#[cfg(unix)]
#[test]
fn a_symlink_among_the_changed_paths_fails_the_change_set() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    std::fs::write(dir.path().join("target.rs"), "fn a() {}\n").unwrap();
    std::os::unix::fs::symlink("target.rs", dir.path().join("link.rs")).unwrap();
    let hashes = files(&[("link.rs", "h"), ("target.rs", "h")]);
    assert!(change_set_files(dir.path(), &hashes).is_err());
}

#[test]
fn save_kept_of_an_oversized_record_leaves_no_file() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let work_dir = dir.path().join(".loom").join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let small = ledger(&[(0, "c0", "t1")], &[("t1", files(&[("a", "h")]))]);
    save_kept(&work_dir, "stage-a", &small).expect("a small record is stored");
    assert!(load_kept(&work_dir, "stage-a").unwrap().is_some());

    let many: TreeFiles = (0..20_000)
        .map(|n| {
            (
                format!("src/file_{n}.rs"),
                format!("100644:{}", "f".repeat(64)),
            )
        })
        .collect();
    let mut oversized = small.clone();
    oversized.trees = BTreeMap::from([("t1".to_string(), many)]);

    assert!(save_kept(&work_dir, "stage-a", &oversized).is_err());
    assert_eq!(load_kept(&work_dir, "stage-a").unwrap(), None);
    let file = work_dir
        .join("verification")
        .join("stage-a")
        .join("kept.json");
    assert!(!file.exists());
}
