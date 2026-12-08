//! Contract `past-runs-import-on-load`: the planner server imports the run reviews of a
//! feature's past runs into its ledger once, and never on a read-only server (common.md D5).

use std::path::Path;
use std::sync::Arc;

use tempfile::TempDir;

use super::findings_import::import_feature;
use super::route_tests::put;
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::wire::server::{MissingPrereq, PrereqKind};
use crate::planning::findings::parse;
use crate::planning::watch::OwnWrites;

const LEDGER: &str = "doc/plans/alpha/findings.md";

const REVIEW: &str = "# Code Review: One\n\n## Open Questions\n\nNo open questions.\n\n\
     ## Open Findings\n\n\
     - **Build** (`build`): Close the socket when the client exits\n\
     - **Build** (`build`): Rename the retry flag to match the docs\n";

/// Feature alpha with one archived Done plan and its run review, and no ledger.
fn project() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(
        root,
        "doc/product/alpha/index.md",
        "# Alpha\n\nA feature.\n",
    );
    put(
        root,
        "doc/plans/alpha/archive/DONE-PLAN-one.md",
        "# One\n\nThe first plan.\n",
    );
    put(root, "doc/plans/alpha/archive/REVIEW-PLAN-one.md", REVIEW);
    dir
}

fn read_only(root: &Path) -> Arc<PlanContext> {
    let problem = MissingPrereq {
        what: PrereqKind::Tmux,
        message: "tmux is missing".into(),
        fix: "install tmux".into(),
    };
    let bind = BindInfo::new("127.0.0.1:7272".parse().unwrap(), &"ab".repeat(32));
    let ctx = PlanContext::new(
        root.to_path_buf(),
        ReadOnly::from_problems(vec![problem]),
        bind,
        OwnWrites::default(),
    );
    Arc::new(ctx.unwrap())
}

#[test]
fn past_runs_import_on_load() {
    let dir = project();
    let ctx = PlanContext::for_test(dir.path());
    assert_eq!(import_feature(&ctx, "alpha").unwrap(), 2);
    let text = std::fs::read_to_string(dir.path().join(LEDGER)).unwrap();
    let ledger = parse(&text);
    assert_eq!(ledger.findings.len(), 2, "{text}");
    assert!(ledger.findings.iter().all(|f| f.status.is_open()), "{text}");

    assert_eq!(import_feature(&ctx, "alpha").unwrap(), 0);
    let again = std::fs::read_to_string(dir.path().join(LEDGER)).unwrap();
    assert_eq!(again, text, "a second pass wrote the ledger");

    let locked = project();
    let ctx = read_only(locked.path());
    assert!(ctx.read_only().is_read_only());
    assert_eq!(import_feature(&ctx, "alpha").unwrap(), 0);
    assert!(
        !locked.path().join(LEDGER).exists(),
        "a read-only server wrote"
    );
}
