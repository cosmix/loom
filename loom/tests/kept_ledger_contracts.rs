//! Contracts of the kept-pass ledger: `must_run` decides which kept criteria
//! still run from the change set each pass ran on, and `record_passes` keeps
//! the change set of the run that proved a pass.

use std::collections::{BTreeMap, BTreeSet};

use loom::host_verify::kept::{
    must_run, record_passes, CriterionDigest, Evidence, KeptBinding, KeptPass, KeptPasses,
    StageTree, TreeFiles,
};
use loom::host_verify::{CriterionOutcome, RunOrigin};

fn binding() -> KeptBinding {
    KeptBinding {
        session_id: "session-a".to_string(),
        policy: "policy-1".to_string(),
        base: "base-1".to_string(),
    }
}

fn digest(contract: &str, execution: Option<&str>) -> CriterionDigest {
    CriterionDigest {
        contract: contract.to_string(),
        execution: execution.map(str::to_string),
    }
}

fn files(entries: &[(&str, &str)]) -> TreeFiles {
    entries
        .iter()
        .map(|(path, value)| (path.to_string(), value.to_string()))
        .collect()
}

/// A record whose pass `n` ran on the tree `tree` of `trees`.
fn record(passes: Vec<(usize, CriterionDigest, &str)>, trees: &[(&str, TreeFiles)]) -> KeptPasses {
    KeptPasses {
        binding: binding(),
        passes: passes
            .into_iter()
            .map(|(index, digest, tree)| {
                let tree = tree.to_string();
                (index, KeptPass { digest, tree })
            })
            .collect(),
        trees: trees
            .iter()
            .map(|(id, files)| (id.to_string(), files.clone()))
            .collect(),
    }
}

/// Pass 0 (contract c0, execution e0) on tree t1, which holds src/a.rs at h1.
fn one_pass() -> KeptPasses {
    record(
        vec![(0, digest("c0", Some("e0")), "t1")],
        &[("t1", files(&[("src/a.rs", "h1")]))],
    )
}

fn set(indexes: &[usize]) -> BTreeSet<usize> {
    indexes.iter().copied().collect()
}

fn paths(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

/// `must_run` over `stored` and `kept` for a job whose change set is `now`.
fn run(
    stored: &KeptPasses,
    kept: &[usize],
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
    must_run(stored, &set(kept), evidence)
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

#[test]
fn must_run_reruns_a_test_criterion_whose_change_set_moved_unvouched() {
    let stored = one_pass();
    let digests = [Some(digest("c0", Some("e0")))];
    let none = paths(&[]);
    let drifts = [
        files(&[("src/a.rs", "h2")]),
        files(&[]),
        files(&[("src/a.rs", "h1"), ("src/b.rs", "h3")]),
    ];
    for now in &drifts {
        let result = run(&stored, &[0], &[true], &digests, now, Some(&none));
        assert_eq!(result, set(&[0]), "an unvouched drift to {now:?}");
    }

    let unchanged = files(&[("src/a.rs", "h1")]);
    let mut treeless = one_pass();
    treeless.trees.clear();
    let result = run(&treeless, &[0], &[true], &digests, &unchanged, Some(&none));
    assert_eq!(result, set(&[0]), "a pass whose tree is missing");

    let two = [digests[0].clone(), digests[0].clone()];
    let result = run(&stored, &[1], &[true, true], &two, &unchanged, Some(&none));
    assert_eq!(result, set(&[1]), "a kept index with no stored pass");

    let result = run(&stored, &[0], &[true], &digests, &unchanged, None);
    assert_eq!(
        result,
        set(&[0]),
        "an inconclusive gate is not an empty set"
    );
}

#[test]
fn must_run_keeps_a_test_criterion_whose_drift_is_vouched_for() {
    let stored = one_pass();
    let digests = [Some(digest("c0", Some("e0")))];
    let now = files(&[("src/a.rs", "h2")]);
    let vouched = paths(&["src/a.rs"]);
    let result = run(&stored, &[0], &[true], &digests, &now, Some(&vouched));
    assert!(result.is_empty(), "a vouched drift reruns {result:?}");

    let two_drifts = files(&[("src/a.rs", "h2"), ("src/b.rs", "h3")]);
    let result = run(
        &stored,
        &[0],
        &[true],
        &digests,
        &two_drifts,
        Some(&vouched),
    );
    assert_eq!(result, set(&[0]), "src/b.rs is not vouched for");

    let other_executions = [
        vec![Some(digest("c0", Some("e1")))],
        vec![Some(digest("c0", None))],
        vec![],
    ];
    for digests in &other_executions {
        let result = run(&stored, &[0], &[true], digests, &now, Some(&vouched));
        assert_eq!(result, set(&[0]), "execution evidence {digests:?}");
    }

    let unbound = record(
        vec![(0, digest("c0", None), "t1")],
        &[("t1", files(&[("src/a.rs", "h1")]))],
    );
    let result = run(&unbound, &[0], &[true], &digests, &now, Some(&vouched));
    assert_eq!(result, set(&[0]), "a pass with no execution digest");
}

#[test]
fn must_run_always_runs_a_kept_criterion_that_is_not_a_test_runner() {
    let stored = record(
        vec![
            (0, digest("c0", Some("e0")), "t1"),
            (1, digest("c1", Some("e1")), "t1"),
        ],
        &[("t1", files(&[("src/a.rs", "h1")]))],
    );
    let digests = [
        Some(digest("c0", Some("e0"))),
        Some(digest("c1", Some("e1"))),
    ];
    let now = files(&[("src/a.rs", "h2")]);
    let vouched = paths(&["src/a.rs"]);

    let result = run(
        &stored,
        &[0, 1],
        &[false, true],
        &digests,
        &now,
        Some(&vouched),
    );
    assert_eq!(result, set(&[0]), "a formatter pass is not vouched for");

    let result = run(&stored, &[0, 1], &[], &digests, &now, Some(&vouched));
    assert_eq!(result, set(&[0, 1]), "no test-runner flag is known");
}

#[test]
fn record_passes_keeps_the_tree_a_kept_pass_ran_on() {
    let t1 = files(&[("src/a.rs", "h1")]);
    let stored = record(
        vec![(0, digest("c0", Some("e0")), "t1")],
        &[("t1", t1.clone())],
    );
    let digests = [
        Some(digest("c0", Some("e0"))),
        Some(digest("c1", Some("e1"))),
    ];
    let t2 = files(&[("src/a.rs", "h2")]);
    let outcomes = [
        outcome(0, true, RunOrigin::Kept),
        outcome(1, true, RunOrigin::Ran),
    ];
    let tree = StageTree {
        id: "t2",
        files: &t2,
    };
    let first = record_passes(Some(stored), binding(), &digests, &outcomes, tree);

    assert_eq!(first.passes[&0].tree, "t1", "a kept pass was restamped");
    assert_eq!(first.passes[&1].tree, "t2");
    let expected: BTreeMap<String, TreeFiles> =
        [("t1".to_string(), t1), ("t2".to_string(), t2.clone())].into();
    assert_eq!(first.trees, expected);

    let t3 = files(&[("src/a.rs", "h3")]);
    let failed = [outcome(0, false, RunOrigin::Ran)];
    let tree = StageTree {
        id: "t3",
        files: &t3,
    };
    let second = record_passes(Some(first), binding(), &digests, &failed, tree);

    assert_eq!(second.passes.keys().copied().collect::<Vec<_>>(), [1]);
    assert_eq!(second.passes[&1].tree, "t2");
    assert_eq!(second.trees.keys().collect::<Vec<_>>(), ["t2"]);
}
