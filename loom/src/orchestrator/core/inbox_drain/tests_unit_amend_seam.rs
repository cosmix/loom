//! An amend of unit claims over a real repository, with the real claim functions.

use super::unit_amend::{apply_amend, AmendRequest};
use crate::fs::stage_store::create_stage;
use crate::git::target_guard::test_support::{commit_file, git, repo, Repo};
use crate::models::stage::{Lane, Stage, UnitSpec};
use crate::orchestrator::core::unit_claims_check;
use crate::unit_claims::{self, ClaimState, UnitClaim};

const STAGE: &str = "orders";
const WORKTREE: &str = "orders-tree";
const UNIT: &str = "u-load";
const PLAN: &str = "doc/plans/PLAN-orders.md";
const BRIEF: &str = "doc/plans/briefs/orders/u-load.md";
const SOURCE: &str = "src/orders.py";

fn orders_stage() -> Stage {
    let mut stage = Stage::new(STAGE.to_string(), None);
    // `Stage::new` appends a timestamp to the name.
    stage.id = STAGE.into();
    stage.worktree = Some(WORKTREE.into());
    stage.unit_record.units = vec![UnitSpec {
        id: UNIT.into(),
        owns: vec![SOURCE.into()],
        creates: Vec::new(),
        changes: vec!["load_order".into()],
        brief: BRIEF.into(),
        after: Vec::new(),
        lane: Lane::CodexSol,
        effort: None,
        facts: Default::default(),
        check: Vec::new(),
        why: String::new(),
    }];
    stage
}

/// A repository with the plan, the brief and the source committed, the stage
/// recorded and its worktree registered. The plan and the brief both name
/// `load_order`, so the symbol resolves unless they are read and left out.
fn fixture() -> (Repo, Stage) {
    let repo = repo();
    let plan = format!("# Orders\n\nChange `load_order`. Brief: `{BRIEF}`.\n");
    commit_file(&repo.root, PLAN, &plan);
    commit_file(&repo.root, BRIEF, "Change `load_order`.\n");
    let code = "def load_orders(path):\n    return []\n";
    commit_file(&repo.root, SOURCE, code);
    let config = format!("[plan]\nsource_path = \"{PLAN}\"\n");
    std::fs::write(repo.work.join("config.toml"), config).unwrap();
    let path = format!(".worktrees/{WORKTREE}");
    let branch = format!("loom/{STAGE}");
    git(&repo.root, &["worktree", "add", "-b", &branch, &path]);
    let stage = orders_stage();
    create_stage(&stage, &repo.work).unwrap();
    (repo, stage)
}

fn claim(repo: &Repo) -> UnitClaim {
    let record = unit_claims::load(&repo.work, STAGE).unwrap();
    record.expect("a claims record").units[UNIT].clone()
}

fn amend(repo: &Repo, stage: &Stage, symbol: &str) -> String {
    let changes = [symbol.to_string()];
    let request = AmendRequest {
        unit_id: UNIT,
        owns: &[],
        creates: &[],
        changes: &changes,
    };
    apply_amend(&repo.work, stage, request).unwrap()
}

fn assert_held_on(repo: &Repo, symbol: &str) {
    let held = claim(repo);
    assert_eq!(held.state, ClaimState::Held);
    let expected = format!("no tracked file holds {symbol} as a whole word");
    assert_eq!(held.failures, [expected]);
}

#[test]
fn an_amend_over_a_real_repository_releases_the_unit() {
    let (repo, stage) = fixture();
    let worktree = repo.root.join(".worktrees").join(WORKTREE);

    unit_claims_check::run_once(&repo.work, &stage, &worktree);
    assert_held_on(&repo, "load_order");

    let note = amend(&repo, &stage, "load_orderz");
    assert!(
        note.contains(&format!("unit {UNIT} still held")),
        "{note:?}"
    );
    assert_held_on(&repo, "load_orderz");

    let note = amend(&repo, &stage, "load_orders");
    assert!(note.contains(&format!("unit {UNIT} released")), "{note:?}");
    let released = claim(&repo);
    assert_eq!(released.state, ClaimState::Resolved);
    assert!(released.failures.is_empty(), "{:?}", released.failures);
}
