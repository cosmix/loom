//! Amending unit claims: validation before the first write, the check over the
//! whole stage and what reaches the record and the note.

use std::fs;

use anyhow::{bail, Result};
use tempfile::TempDir;

use super::super::test_support::{self, STAGE as DRAIN_STAGE};
use super::super::worker_control::apply_worker_control;
use super::super::Settle;
use super::*;
use crate::fs::stage_files::find_stage_file;
use crate::fs::stage_store::{create_stage, update_stage};
use crate::models::session::{SessionStatus, SessionType};
use crate::models::stage::{Lane, StageStatus};
use crate::plan::claims::{
    ClaimFailure, ClaimKind, ClaimText, ClaimWarning, ConsumerReport, StageUnits,
};
use crate::relay::WorkerControlPayload;
use crate::unit_claims::state_path;

const STAGE: &str = "store";
const PLAN: &str = "doc/plans/PLAN-store.md";
const RUST_BRIEF: &str = "doc/briefs/u-rust.md";
const PY_BRIEF: &str = "doc/briefs/u-py.md";
const RUST_FILE: &str = "src/store/load.rs";
const PY_FILE: &str = "src/store/load.py";
const ARGS_FILE: &str = "src/store/args.py";
const CALLER: &str = "src/store/use.rs";
const PY_REASON: &str = "symbol parse_args not found";

struct FakeTree;

impl TreeView for FakeTree {
    fn tracked_files(&self) -> Result<Vec<String>> {
        Ok([RUST_FILE, PY_FILE, CALLER].map(String::from).to_vec())
    }

    fn files_holding_word(&self, _word: &str) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn exists(&self, _path: &str) -> Result<bool> {
        Ok(true)
    }
}

fn find<'a>(plan: &'a [StageUnits<'_>], id: &str) -> &'a UnitSpec {
    let mut units = plan.iter().flat_map(|stage| stage.units);
    units
        .find(|unit| unit.id == id)
        .expect("a unit of the plan")
}

fn failure(unit_id: &str, claim: &str, reason: &str) -> ClaimFailure {
    ClaimFailure {
        kind: ClaimKind::ChangesSymbol,
        stage_id: STAGE.into(),
        unit_id: unit_id.into(),
        claim: claim.into(),
        reason: reason.into(),
    }
}

const RESOLVES: CheckFns = CheckFns {
    resolve: |_, _, _, _| Ok(Vec::new()),
    consumers: |_, _, _, _| Ok(ConsumerReport::default()),
};

const PY_FAILS: CheckFns = CheckFns {
    resolve: |_, _, _, _| Ok(vec![failure("u-py", "parse_args", PY_REASON)]),
    ..RESOLVES
};

const NEVER_CALLED: CheckFns = CheckFns {
    resolve: |_, _, _, _| panic!("a refused amend ran the check"),
    ..RESOLVES
};

/// `u-py` resolves once its claims, as the check is given them, own [`ARGS_FILE`].
fn py_needs_args_file(
    _: &dyn TreeView,
    plan: &[StageUnits<'_>],
    _: Option<&str>,
    _: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    Ok(if find(plan, "u-py").owns == [ARGS_FILE] {
        Vec::new()
    } else {
        vec![failure("u-py", "parse_args", PY_REASON)]
    })
}

/// `u-py` resolves once it changes no symbol.
fn py_must_change_nothing(
    _: &dyn TreeView,
    plan: &[StageUnits<'_>],
    _: Option<&str>,
    _: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    let changes = &find(plan, "u-py").changes;
    Ok(changes
        .iter()
        .map(|symbol| failure("u-py", symbol, PY_REASON))
        .collect())
}

/// `u-rust` resolves only while the check sees the claims amended earlier.
fn rust_needs_its_amended_claims(
    _: &dyn TreeView,
    plan: &[StageUnits<'_>],
    _: Option<&str>,
    _: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    Ok(if find(plan, "u-rust").changes == ["load_all"] {
        Vec::new()
    } else {
        vec![failure("u-rust", "load_store", "amended claims lost")]
    })
}

/// One warning for `u-rust` while no unit's `owns` names [`CALLER`].
fn unowned_caller(
    _: &dyn TreeView,
    plan: &[StageUnits<'_>],
    _: Option<&str>,
    _: &[String],
) -> Result<ConsumerReport> {
    let mut owns = plan
        .iter()
        .flat_map(|stage| stage.units)
        .flat_map(|unit| &unit.owns);
    let mut report = ConsumerReport::default();
    if !owns.any(|entry| entry == CALLER) {
        report.warnings.push(ClaimWarning {
            kind: ClaimKind::Consumer,
            stage_id: STAGE.into(),
            unit_id: "u-rust".into(),
            claim: "load_store".into(),
            reason: format!("{CALLER} holds load_store and no unit owns it"),
        });
    }
    Ok(report)
}

fn unit(id: &str, owns: &str, changes: &str, brief: &str) -> UnitSpec {
    UnitSpec {
        id: id.into(),
        owns: vec![owns.into()],
        creates: Vec::new(),
        changes: vec![changes.into()],
        brief: brief.into(),
        after: Vec::new(),
        lane: Lane::CodexSol,
        effort: None,
        facts: Default::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

fn claim(state: ClaimState, failures: &[&str], brief: &str) -> UnitClaim {
    UnitClaim {
        state,
        failures: strings(failures),
        amended: None,
        brief: brief.into(),
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

/// A stage with a Rust and a Python unit, and a record holding `u-py`.
struct Fixture {
    _tmp: TempDir,
    work: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

impl Fixture {
    fn new() -> Self {
        let fx = Self::without_record();
        fx.save(&UnitClaims {
            stage_id: STAGE.into(),
            units: [
                ("u-rust", claim(ClaimState::Resolved, &[], RUST_BRIEF)),
                ("u-py", claim(ClaimState::Held, &[PY_REASON], PY_BRIEF)),
            ]
            .map(|(id, claim)| (id.to_string(), claim))
            .into(),
            notes: Vec::new(),
        });
        fx
    }

    fn without_record() -> Self {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().canonicalize().unwrap().join("repo");
        let work = repo.join(".loom/work");
        let worktree = repo.join(".worktrees").join(STAGE);
        for root in [&repo, &worktree] {
            write(
                root,
                PLAN,
                &format!("Briefs: `{RUST_BRIEF}`, `{PY_BRIEF}`.\n"),
            );
            write(root, RUST_BRIEF, "Change `load_store`.\n");
            write(root, PY_BRIEF, "Change `parse_args`.\n");
        }
        let config = format!(
            "[plan]\nsource_path = \"{PLAN}\"\nplan_id = \"store\"\nplan_name = \"store\"\nbase_branch = \"main\"\n"
        );
        write(&work, "config.toml", &config);
        let mut stage = Stage::new(STAGE.to_string(), None);
        stage.id = STAGE.to_string();
        stage.status = StageStatus::Executing;
        stage.files = vec!["src/store/**".to_string()];
        stage.unit_record.units = vec![
            unit("u-rust", RUST_FILE, "load_store", RUST_BRIEF),
            unit("u-py", PY_FILE, "parse_args", PY_BRIEF),
        ];
        create_stage(&stage, &work).unwrap();
        Self {
            _tmp: tmp,
            work,
            worktree,
            stage,
        }
    }

    fn save(&self, claims: &UnitClaims) {
        unit_claims::save(&self.work, claims).unwrap();
    }

    fn record(&self) -> UnitClaims {
        unit_claims::load(&self.work, STAGE).unwrap().unwrap()
    }

    fn record_bytes(&self) -> Vec<u8> {
        fs::read(state_path(&self.work, STAGE)).unwrap()
    }

    fn apply(&self, request: AmendRequest<'_>, check: CheckFns) -> Result<String, String> {
        apply_amend_with(
            &self.work,
            &self.stage,
            request,
            &FakeTree,
            &self.worktree,
            check,
        )
    }

    /// Amend `u-py` by its `owns` alone.
    fn owns(&self, owns: &[&str], check: CheckFns) -> Result<String, String> {
        let owns = strings(owns);
        self.apply(
            AmendRequest {
                unit_id: "u-py",
                owns: &owns,
                creates: &[],
                changes: &[],
            },
            check,
        )
    }

    /// Amend `u-py` by its `changes` alone.
    fn changes(&self, changes: &[String], check: CheckFns) -> Result<String, String> {
        self.apply(
            AmendRequest {
                unit_id: "u-py",
                owns: &[],
                creates: &[],
                changes,
            },
            check,
        )
    }

    /// `amend` is refused for `reason` and leaves the record byte for byte.
    fn assert_refused(&self, amend: impl FnOnce() -> Result<String, String>, reason: &str) {
        let before = self.record_bytes();
        let error = amend().unwrap_err();
        assert!(error.contains(reason), "{error}");
        assert_eq!(self.record_bytes(), before);
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn amend_with_resolving_claims_releases_the_unit() {
    let fx = Fixture::new();
    let stage_file = find_stage_file(&fx.work.join("stages"), STAGE)
        .unwrap()
        .unwrap();
    let files = [stage_file, fx.worktree.join(PLAN)];
    let before = files.each_ref().map(|file| fs::read(file).unwrap());
    let rust = fx.record().units["u-rust"].clone();

    let check = CheckFns {
        resolve: py_needs_args_file,
        ..RESOLVES
    };
    assert_eq!(fx.owns(&[ARGS_FILE], check).unwrap(), "unit u-py released");

    let record = fx.record();
    let py = &record.units["u-py"];
    assert_eq!(py.state, ClaimState::Resolved);
    assert!(py.failures.is_empty());
    assert_eq!(py.brief, PY_BRIEF);
    let amended = py.amended.as_ref().unwrap();
    assert_eq!(amended.owns, [ARGS_FILE]);
    assert_eq!(amended.changes, ["parse_args"], "an absent flag keeps");
    assert_eq!(record.units["u-rust"], rust);
    let after = files.each_ref().map(|file| fs::read(file).unwrap());
    assert!(before == after, "an amend wrote the stage or plan file");
}

#[test]
fn amend_that_still_fails_stays_held() {
    let fx = Fixture::new();
    let note = fx.owns(&[ARGS_FILE], PY_FAILS).unwrap();
    assert_eq!(note, format!("unit u-py still held: {PY_REASON}"));
    let py = &fx.record().units["u-py"];
    assert_eq!(py.state, ClaimState::Held);
    assert_eq!(py.failures, [PY_REASON]);
    assert_eq!(py.amended.as_ref().unwrap().owns, [ARGS_FILE]);
}

#[test]
fn a_check_error_leaves_the_other_units_alone() {
    let fx = Fixture::new();
    let mut record = fx.record();
    record.units.get_mut("u-rust").unwrap().state = ClaimState::Held;
    fx.save(&record);
    let check = CheckFns {
        resolve: |_, _, _, _| bail!("index unavailable"),
        ..RESOLVES
    };
    let note = fx.owns(&[ARGS_FILE], check).unwrap();
    assert_eq!(note, "unit u-py unchecked: index unavailable");
    let after = fx.record();
    assert_eq!(after.units["u-py"].state, ClaimState::Unchecked);
    assert_eq!(after.units["u-rust"], record.units["u-rust"]);
}

#[test]
fn amend_refuses_owns_outside_the_stage_files() {
    let fx = Fixture::new();
    for path in [
        "docs/readme.md",
        "/src/store/args.py",
        "src/store/../../docs/readme.md",
        "src/store/..\\args.py",
        "src/storefront/args.ts",
        ".",
    ] {
        fx.assert_refused(|| fx.owns(&[path], NEVER_CALLED), "outside the files");
    }
}

#[test]
fn amend_refuses_owns_of_another_unit() {
    let mut fx = Fixture::new();
    let taken = "already owned by unit 'u-rust'";
    for path in [RUST_FILE, "src/store/*.rs", "./src/store//./load.rs"] {
        fx.assert_refused(|| fx.owns(&[path], NEVER_CALLED), taken);
    }

    // The other unit's entry is the glob.
    fx.stage.unit_record.units[0].owns = strings(&["src/store/*.rs"]);
    fx.assert_refused(|| fx.owns(&["src/store/new.rs"], NEVER_CALLED), taken);
}

#[test]
fn an_ordered_unit_hands_its_path_over() {
    let mut fx = Fixture::new();
    fx.stage.unit_record.units[1].after = strings(&["u-rust"]);
    for path in [RUST_FILE, "src/store/*.rs"] {
        assert_eq!(fx.owns(&[path], RESOLVES).unwrap(), "unit u-py released");
    }

    // Ordered through a third unit, in the other direction, beside a cycle.
    let mut middle = unit("u-ts", "src/store/load.ts", "loadStore", RUST_BRIEF);
    middle.after = strings(&["u-py", "u-rust"]);
    fx.stage.unit_record.units.push(middle);
    fx.stage.unit_record.units[0].after = strings(&["u-ts"]);
    fx.stage.unit_record.units[1].after = Vec::new();
    fx.owns(&[RUST_FILE], RESOLVES).unwrap();
}

#[test]
fn an_amend_that_uncovers_a_caller_holds_the_other_unit() {
    let mut fx = Fixture::new();
    fx.stage.unit_record.units[1].owns = strings(&[PY_FILE, CALLER]);
    let check = CheckFns {
        consumers: unowned_caller,
        ..RESOLVES
    };

    let note = fx.owns(&[PY_FILE], check).unwrap();
    assert!(note.starts_with("unit u-py released"), "{note}");
    assert!(note.contains("; now held: u-rust: "), "{note}");
    let record = fx.record();
    assert!(record.is_held("u-rust"));
    assert!(record.units["u-rust"].failures[0].contains(CALLER));
    assert_eq!(record.units["u-rust"].amended, None);

    let note = fx.owns(&[PY_FILE, CALLER], check).unwrap();
    assert_eq!(note, "unit u-py released; also released: u-rust");
    let rust = &fx.record().units["u-rust"];
    assert_eq!(rust, &claim(ClaimState::Resolved, &[], RUST_BRIEF));
}

#[test]
fn an_amend_keeps_the_claims_amended_before() {
    let fx = Fixture::new();
    let mut record = fx.record();
    let rust = record.units.get_mut("u-rust").unwrap();
    rust.amended = Some(AmendedClaims {
        owns: strings(&[RUST_FILE]),
        creates: Vec::new(),
        changes: strings(&["load_all"]),
    });
    let rust = rust.clone();
    fx.save(&record);

    let check = CheckFns {
        resolve: rust_needs_its_amended_claims,
        ..RESOLVES
    };
    let note = fx.owns(&[ARGS_FILE], check).unwrap();
    assert_eq!(note, "unit u-py released");
    assert_eq!(fx.record().units["u-rust"], rust);
}

#[test]
fn the_amended_worktree_is_found_under_the_repository_root() {
    let mut fx = Fixture::new();
    fx.stage.worktree = Some("store-two".to_string());
    let error = amend_worktree(&fx.work, &fx.stage).unwrap_err();
    assert!(error.contains("cannot find the worktree"), "{error}");

    let expected = fx.worktree.with_file_name("store-two");
    fs::create_dir_all(&expected).unwrap();
    assert_eq!(amend_worktree(&fx.work, &fx.stage).unwrap(), expected);
}

#[test]
fn amend_strips_control_characters() {
    let fx = Fixture::new();
    let raw = "parse\u{1b}[31m\n_args\u{202e}".to_string();
    fx.changes(&[raw], RESOLVES).unwrap();
    let record = fx.record();
    let amended = record.units["u-py"].amended.as_ref().unwrap();
    assert_eq!(amended.changes, ["parse [31m _args"]);

    let twice = strings(&["b_two", "a_one", "b_two"]);
    fx.changes(&twice, RESOLVES).unwrap();
    let record = fx.record();
    let amended = record.units["u-py"].amended.as_ref().unwrap();
    assert_eq!(amended.changes, ["b_two", "a_one"]);

    let long = ["x".repeat(600)];
    fx.assert_refused(|| fx.changes(&long, NEVER_CALLED), "longer than 512");
    let many: Vec<String> = (0..65).map(|n| format!("symbol_{n}")).collect();
    fx.assert_refused(|| fx.changes(&many, NEVER_CALLED), "more than 64");
}

#[test]
fn amend_without_a_record_is_refused() {
    let fx = Fixture::without_record();
    let error = fx.owns(&[ARGS_FILE], NEVER_CALLED).unwrap_err();
    assert!(error.contains("no unit claims record"), "{error}");
    assert!(!fx.work.join("unit-claims").exists());

    let fx = Fixture::new();
    let owns = strings(&[ARGS_FILE]);
    let request = AmendRequest {
        unit_id: "u-\u{1b}go",
        owns: &owns,
        creates: &[],
        changes: &[],
    };
    fx.assert_refused(
        || fx.apply(request, NEVER_CALLED),
        "unit 'u- go' is not a unit of stage 'store'",
    );
}

#[test]
fn amend_with_no_claims_is_refused() {
    let fx = Fixture::new();
    fx.assert_refused(|| fx.owns(&[], NEVER_CALLED), "names no claim");
}

#[test]
fn an_empty_value_clears_a_claim_list() {
    let fx = Fixture::new();
    fx.assert_refused(
        || fx.changes(&strings(&["", "x"]), NEVER_CALLED),
        "empty entry",
    );

    let check = CheckFns {
        resolve: py_must_change_nothing,
        ..RESOLVES
    };
    let note = fx.changes(&strings(&[""]), check).unwrap();
    assert_eq!(note, "unit u-py released");
    let record = fx.record();
    let amended = record.units["u-py"].amended.as_ref().unwrap();
    assert!(amended.changes.is_empty());
    assert_eq!(amended.owns, [PY_FILE]);
}

#[test]
fn a_long_note_is_cut_on_a_char_boundary() {
    let failures = vec!["é".repeat(300); 4];
    let note = settle_note("u-py", ClaimState::Held, &failures, &[]);
    assert!(note.len() <= MAX_NOTE_BYTES && note.len() > MAX_NOTE_BYTES - 4);
}

/// The dispatch in `worker_control.rs`: an amend needs a running stage, names
/// the session's own stage and reaches [`apply_amend`].
#[test]
fn a_relayed_amend_needs_its_own_running_stage() {
    let fx = test_support::fixture();
    let session = fx.record(SessionType::Stage, SessionStatus::Running);
    fx.stage(StageStatus::Executing, Some(&session.id));
    let refused = |stage_id: &str| {
        let payload = WorkerControlPayload::AmendUnit {
            stage_id: stage_id.into(),
            unit_id: "u-py".into(),
            owns: strings(&[ARGS_FILE]),
            creates: Vec::new(),
            changes: Vec::new(),
        };
        match apply_worker_control(&fx.host(true), DRAIN_STAGE, &session, payload) {
            Settle::Refused(reason) => reason,
            other => panic!("expected a refusal, got {other:?}"),
        }
    };
    assert_eq!(refused("another"), "the amend names another stage");
    let reason = refused(DRAIN_STAGE);
    assert!(reason.contains("cannot find the worktree"), "{reason}");

    update_stage(DRAIN_STAGE, &fx.work_dir, |stage| {
        stage.status = StageStatus::NeedsHumanReview;
        Ok(())
    })
    .unwrap();
    let reason = refused(DRAIN_STAGE);
    assert!(
        reason.contains("amended only while the stage runs"),
        "{reason}"
    );
}

const RESOLVE_THROUGH_TREE: CheckFns = CheckFns {
    resolve: |tree, _, _, _| tree.tracked_files().map(|_| Vec::new()),
    ..RESOLVES
};

/// A fixture whose stage declares `files` and whose `u-rust` owns `rust_owns`.
fn owning(files: &str, rust_owns: &str) -> Fixture {
    let mut fx = Fixture::new();
    fx.stage.files = strings(&[files]);
    fx.stage.unit_record.units[0].owns = strings(&[rust_owns]);
    fx
}

#[test]
fn amend_may_not_take_a_directory_holding_another_units_path() {
    let fx = owning("src/**", RUST_FILE);
    fx.assert_refused(
        || fx.owns(&["src/store"], RESOLVES),
        "already owned by unit 'u-rust'",
    );
}

#[test]
fn amend_may_not_take_a_glob_that_intersects_another_units_glob() {
    let fx = owning("src/**", "src/store/*.rs");
    fx.assert_refused(
        || fx.owns(&["src/store/l*"], RESOLVES),
        "already owned by unit 'u-rust'",
    );
}

#[test]
fn amend_may_take_a_file_another_units_glob_does_not_match() {
    let fx = owning("src/**", "src/store/*.rs");
    for path in [ARGS_FILE, "src/storefront"] {
        assert_eq!(fx.owns(&[path], RESOLVES).unwrap(), "unit u-py released");
    }
}

#[test]
fn amend_may_restate_the_owns_its_unit_already_holds() {
    let mut fx = owning("src/**", "src/store/*.rs");
    fx.stage.unit_record.units[1].owns = strings(&["src/store/*.py"]);
    let owns = ["./src/store/*.py", "src/api/cli.py"];
    assert_eq!(fx.owns(&owns, RESOLVES).unwrap(), "unit u-py released");

    // Held through an earlier amend rather than through the plan.
    let fx = owning("src/**", "src/store/*.rs");
    let mut record = fx.record();
    record.units.get_mut("u-py").unwrap().amended = Some(AmendedClaims {
        owns: strings(&["src/store/*.py"]),
        creates: Vec::new(),
        changes: strings(&["parse_args"]),
    });
    fx.save(&record);
    let owns = ["src/store/*.py", "src/api/cli.py"];
    assert_eq!(fx.owns(&owns, RESOLVES).unwrap(), "unit u-py released");
}

#[test]
fn amend_may_not_take_a_glob_whose_partial_component_reaches_another_units_glob() {
    let fx = owning("src/**", "src/store/*.rs");
    for path in ["src/s*/load.rs", "src/st?re/*.rs", "src/**/*.py"] {
        fx.assert_refused(
            || fx.owns(&[path], NEVER_CALLED),
            "already owned by unit 'u-rust'",
        );
    }
}

#[test]
fn an_amended_glob_is_inside_only_when_files_name_it_or_a_directory_holds_it() {
    let fx = owning("src/store/a*b.rs", RUST_FILE);
    fx.assert_refused(
        || fx.owns(&["src/store/a?b.rs"], RESOLVES),
        "outside the files",
    );
    fx.owns(&["src/store/a*b.rs"], RESOLVES).unwrap();

    let fx = owning("src/store/**", RUST_FILE);
    fx.owns(&["src/store/x*"], RESOLVES).unwrap();
}

#[test]
fn a_panicking_recheck_records_the_unit_unchecked() {
    let fx = Fixture::new();
    let check = CheckFns {
        resolve: |_, _, _, _| panic!("claim check"),
        ..RESOLVES
    };
    let note = fx.owns(&[ARGS_FILE], check).unwrap();
    assert!(note.starts_with("unit u-py unchecked:"), "{note}");
    assert_eq!(fx.record().units["u-py"].state, ClaimState::Unchecked);
}

#[test]
fn a_recheck_past_its_budget_is_unchecked() {
    let fx = Fixture::new();
    let plan = read_plan_context(&fx.work).unwrap();
    let units = &fx.stage.unit_record.units;
    let record = super::recheck::bounded_check(
        &FakeTree,
        &plan,
        &fx.stage,
        units,
        &[],
        RESOLVE_THROUGH_TREE,
        std::time::Duration::ZERO,
    );
    let py = &record.units["u-py"];
    assert_eq!(py.state, ClaimState::Unchecked);
    assert!(py.failures[0].contains("timed out"), "{:?}", py.failures);
}

/// Notes the busy operation the daemon tick shows while the tree is read.
struct TickTree {
    work: PathBuf,
    seen: std::cell::Cell<bool>,
}

impl TreeView for TickTree {
    fn tracked_files(&self) -> Result<Vec<String>> {
        let tick = crate::orchestrator::tick::read(&self.work)?;
        let busy = tick.and_then(|tick| tick.busy);
        self.seen
            .set(busy.is_some_and(|busy| busy.op == BusyOp::UnitClaims));
        Ok(Vec::new())
    }

    fn files_holding_word(&self, _word: &str) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn exists(&self, _path: &str) -> Result<bool> {
        Ok(true)
    }
}

#[test]
fn the_recheck_stamps_the_daemon_tick_busy() {
    let fx = Fixture::new();
    let tree = TickTree {
        work: fx.work.clone(),
        seen: Default::default(),
    };
    let owns = strings(&[ARGS_FILE]);
    let request = AmendRequest {
        unit_id: "u-py",
        owns: &owns,
        creates: &[],
        changes: &[],
    };
    apply_amend_with(
        &fx.work,
        &fx.stage,
        request,
        &tree,
        &fx.worktree,
        RESOLVE_THROUGH_TREE,
    )
    .unwrap();
    assert!(tree.seen.get());
}

#[test]
fn amend_keeps_an_entry_verify_accepted_and_adds_a_path() {
    for (files, held, added) in [
        ("src/**/*.py", "src/store/*.py", "src/store/cli.py"),
        (
            "web/app/**/*.tsx",
            "web/app/[id]/page.tsx",
            "web/app/[id]/layout.tsx",
        ),
        ("../web/x.json", "../web/x.json", "../web/x.json"),
    ] {
        let mut fx = owning(files, RUST_FILE);
        fx.stage.unit_record.units[1].owns = strings(&[held]);
        let note = fx.owns(&[held, added], RESOLVES);
        assert_eq!(note.as_deref(), Ok("unit u-py released"), "{held}");
    }
}

#[test]
fn amend_takes_bracketed_files_another_unit_does_not_own() {
    let fx = owning("web/app/**", "web/app/[id]/page.tsx");
    for path in ["web/app/[id]/layout.tsx", "web/app/about/page.tsx"] {
        assert_eq!(fx.owns(&[path], RESOLVES).unwrap(), "unit u-py released");
    }
    fx.assert_refused(
        || fx.owns(&["web/app/[id]/page.tsx"], NEVER_CALLED),
        "already owned by unit 'u-rust'",
    );
    fx.assert_refused(
        || fx.owns(&["web/app/[id]/*.tsx"], NEVER_CALLED),
        "already owned by unit 'u-rust'",
    );

    let fx = owning("web/app/**", "web/app/[id]/*.tsx");
    fx.owns(&["web/app/[slug]/page.tsx"], RESOLVES).unwrap();
    fx.assert_refused(
        || fx.owns(&["web/app/[id]/page.tsx"], NEVER_CALLED),
        "already owned by unit 'u-rust'",
    );
}

#[test]
fn amend_normalizes_the_other_units_entries() {
    let fx = owning("src/**", "lib/../src/x.py");
    fx.assert_refused(
        || fx.owns(&["src/x.py"], NEVER_CALLED),
        "already owned by unit 'u-rust'",
    );
}

#[test]
fn amend_may_not_take_a_file_a_character_class_of_another_unit_matches() {
    let fx = owning("src/**", "src/store/f[0-9].rs");
    let taken = "already owned by unit 'u-rust'";
    fx.assert_refused(|| fx.owns(&["src/store/f1.rs"], NEVER_CALLED), taken);
    fx.owns(&["src/store/fx.rs"], RESOLVES).unwrap();
}

#[test]
fn amend_may_not_take_a_regenerated_path() {
    let mut fx = owning("src/**", RUST_FILE);
    fx.stage.working_dir = Some("svc".to_string());
    let entry = crate::plan::schema::RegeneratedPath {
        paths: strings(&["svc/src/gen/**"]),
        command: "make gen".to_string(),
        working_dir: ".".to_string(),
    };
    crate::plan::regenerated::write_snapshot(&fx.work, &[entry]).unwrap();
    for path in ["src/gen/api.py", "src/gen", "./src/gen/**"] {
        fx.assert_refused(|| fx.owns(&[path], NEVER_CALLED), "regenerated path");
    }

    // An entry the unit already holds stays.
    fx.stage.unit_record.units[1].owns = strings(&["src/gen/api.py"]);
    fx.owns(&["src/gen/api.py", ARGS_FILE], RESOLVES).unwrap();
}
