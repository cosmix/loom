//! Which features a watcher batch makes the import revisit.

use std::collections::BTreeSet;

use super::{import_all, touched};
use crate::plan_server::context::PlanContext;
use crate::plan_server::trace::route_tests::put;
use crate::planning::watch::Batch;

#[test]
fn a_batch_names_the_features_it_touches() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(
        root,
        "doc/product/alpha/index.md",
        "# Alpha\n\nA feature.\n",
    );
    put(root, "doc/plans/alpha/archive/DONE-PLAN-one.md", "# One\n");
    put(root, "doc/plans/REVIEW-PLAN-one.md", "# Review\n");
    put(root, "doc/plans/beta/PLAN-two.md", "# Two\n");
    let ctx = PlanContext::for_test(root);
    let batch = Batch {
        added: vec![
            "doc/plans/REVIEW-PLAN-one.md".into(),
            "doc/product/alpha/index.md".into(),
        ],
        changed: vec!["doc/plans/beta/PLAN-two.md".into()],
        ..Batch::default()
    };

    let features = touched(&ctx.project(), &batch);

    assert_eq!(features, BTreeSet::from(["alpha".into(), "beta".into()]));
}

#[test]
fn a_top_level_review_is_imported_into_its_plans_feature() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(root, "doc/plans/alpha/archive/DONE-PLAN-one.md", "# One\n");
    put(
        root,
        "doc/plans/REVIEW-PLAN-one.md",
        "# Code Review: One\n\n## Open Findings\n\n- **Build** (`build`): Close the socket\n",
    );
    let ctx = PlanContext::for_test(root);

    import_all(&ctx, BTreeSet::from(["alpha".into()]));

    let ledger = std::fs::read_to_string(root.join("doc/plans/alpha/findings.md")).unwrap();
    assert!(ledger.contains("Close the socket"), "{ledger}");
}
