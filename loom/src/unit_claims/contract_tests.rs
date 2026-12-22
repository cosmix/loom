//! Contracts of the unit claim record: the check at stage start, the amend, the refusal of a held
//! unit and the signal section. Every test injects a fake tree and fake claim functions.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Result};

use super::{forget, load, save, state_path, ClaimState, UnitClaim, UnitClaims};
use crate::fs::stage_store::create_stage;
use crate::models::stage::{
    Implementer, Implementers, Lane, Stage, StageStatus, UnitFacts, UnitSpec,
};
use crate::native_worker::admission::refuse_held_unit;
use crate::orchestrator::core::inbox_drain::unit_amend::{apply_amend_with, AmendRequest};
use crate::orchestrator::core::unit_claims_check::{run_with, CheckFns};
use crate::orchestrator::signals::units_section::append_units_section;
use crate::plan::claims::{
    ClaimFailure, ClaimKind, ClaimText, ConsumerReport, StageUnits, TreeView,
};

const STAGE: &str = "store";
const PLAN: &str = "doc/plans/IN_PROGRESS-PLAN-store.md";
const RUST_BRIEF: &str = "doc/plans/briefs/store/w1-rust.md";
const PY_BRIEF: &str = "doc/plans/briefs/store/w2-py.md";
const RUST_FILE: &str = "src/store/load.rs";
const PY_FILE: &str = "src/store/load.py";
const AMENDED_FILE: &str = "src/store/args.py";
const PY_REASON: &str = "symbol parse_args not found";
const TIMEOUT: Duration = Duration::from_secs(10);

/// Tracked paths and nothing else: the injected claim functions never search it.
struct FakeTree(Vec<String>);

impl TreeView for FakeTree {
    fn tracked_files(&self) -> Result<Vec<String>> {
        Ok(self.0.clone())
    }

    fn files_holding_word(&self, _word: &str) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn exists(&self, path: &str) -> Result<bool> {
        let dir = format!("{}/", path.trim_end_matches('/'));
        Ok(self
            .0
            .iter()
            .any(|file| file == path || file.starts_with(&dir)))
    }
}

fn fake_tree() -> FakeTree {
    FakeTree(vec![
        PLAN.to_string(),
        RUST_BRIEF.to_string(),
        PY_BRIEF.to_string(),
        PY_FILE.to_string(),
        RUST_FILE.to_string(),
    ])
}

fn py_failure() -> ClaimFailure {
    ClaimFailure {
        kind: ClaimKind::ChangesSymbol,
        stage_id: STAGE.to_string(),
        unit_id: "u-py".to_string(),
        claim: "parse_args".to_string(),
        reason: PY_REASON.to_string(),
    }
}

fn resolve_all(
    _tree: &dyn TreeView,
    _plan: &[StageUnits<'_>],
    _only_stage: Option<&str>,
    _texts: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    Ok(Vec::new())
}

fn resolve_fails_u_py(
    _tree: &dyn TreeView,
    _plan: &[StageUnits<'_>],
    _only_stage: Option<&str>,
    _texts: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    Ok(vec![py_failure()])
}

/// `u-py` fails until the claims it is given own [`AMENDED_FILE`].
fn resolve_reads_the_amended_owns(
    _tree: &dyn TreeView,
    plan: &[StageUnits<'_>],
    _only_stage: Option<&str>,
    _texts: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    let released = plan
        .iter()
        .flat_map(|stage| stage.units)
        .any(|unit| unit.id == "u-py" && unit.owns.iter().any(|path| path == AMENDED_FILE));
    Ok(if released {
        Vec::new()
    } else {
        vec![py_failure()]
    })
}

fn no_consumers(
    _tree: &dyn TreeView,
    _plan: &[StageUnits<'_>],
    _only_stage: Option<&str>,
    _excluded: &[String],
) -> Result<ConsumerReport> {
    Ok(ConsumerReport::default())
}

fn consumers_unavailable(
    _tree: &dyn TreeView,
    _plan: &[StageUnits<'_>],
    _only_stage: Option<&str>,
    _excluded: &[String],
) -> Result<ConsumerReport> {
    bail!("index unavailable")
}

fn unit(id: &str, owns: &str, changes: &str, brief: &str, lane: Lane) -> UnitSpec {
    UnitSpec {
        id: id.to_string(),
        owns: vec![owns.to_string()],
        creates: Vec::new(),
        changes: vec![changes.to_string()],
        brief: brief.to_string(),
        after: Vec::new(),
        lane,
        facts: UnitFacts::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

/// `<tmp>/repo/.loom/work` is the work directory, `<tmp>/repo/.worktrees/store` the worktree.
struct Fixture {
    _tmp: tempfile::TempDir,
    repo: PathBuf,
    work: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn fixture() -> Fixture {
    let tmp = tempfile::TempDir::new().unwrap();
    let repo = tmp.path().canonicalize().unwrap().join("repo");
    let work = repo.join(".loom/work");
    let worktree = repo.join(".worktrees").join(STAGE);
    let plan = format!("# Store\n\nBriefs: `{RUST_BRIEF}` and `{PY_BRIEF}`.\n");
    for root in [&repo, &worktree] {
        write(root, PLAN, &plan);
        write(root, RUST_BRIEF, "Change `load_store`.\n");
        write(root, PY_BRIEF, "Change `parse_args`.\n");
        write(root, RUST_FILE, "pub fn load_store() {}\n");
        write(root, PY_FILE, "def load():\n    return None\n");
    }
    let config = format!(
        "[plan]\nsource_path = \"{PLAN}\"\nplan_id = \"store\"\nplan_name = \"store\"\nbase_branch = \"main\"\n"
    );
    write(&work, "config.toml", &config);

    let mut stage = Stage {
        id: STAGE.to_string(),
        name: "Store".to_string(),
        status: StageStatus::Executing,
        worktree: Some(STAGE.to_string()),
        plan_version: 2,
        files: vec!["src/store/**".to_string()],
        implementers: Implementers::new(vec![Implementer::Claude, Implementer::Codex]),
        ..Stage::default()
    };
    stage.unit_record.units = vec![
        unit("u-rust", RUST_FILE, "load_store", RUST_BRIEF, Lane::Haiku),
        unit("u-py", PY_FILE, "parse_args", PY_BRIEF, Lane::CodexTerra),
    ];
    create_stage(&stage, &work).unwrap();
    Fixture {
        _tmp: tmp,
        repo,
        work,
        worktree,
        stage,
    }
}

fn claim(state: ClaimState, failures: &[&str], brief: &str) -> UnitClaim {
    UnitClaim {
        state,
        failures: failures.iter().map(|text| text.to_string()).collect(),
        amended: None,
        brief: brief.to_string(),
    }
}

/// `u-rust` resolved beside `u-py` in the given state.
fn record(py_state: ClaimState, py_failures: &[&str]) -> UnitClaims {
    UnitClaims {
        stage_id: STAGE.to_string(),
        units: [
            (
                "u-rust".to_string(),
                claim(ClaimState::Resolved, &[], RUST_BRIEF),
            ),
            ("u-py".to_string(), claim(py_state, py_failures, PY_BRIEF)),
        ]
        .into_iter()
        .collect(),
        notes: Vec::new(),
    }
}

impl Fixture {
    fn check(&self, check: CheckFns) -> UnitClaims {
        let tree = Arc::new(fake_tree());
        run_with(
            &self.work,
            &self.stage,
            &self.worktree,
            tree,
            check,
            TIMEOUT,
        );
        self.record()
    }

    fn record(&self) -> UnitClaims {
        load(&self.work, STAGE)
            .unwrap()
            .expect("a claims record on disk")
    }

    fn amend_owns(&self, owns: &str) -> Result<String, String> {
        let owns = [owns.to_string()];
        let request = AmendRequest {
            unit_id: "u-py",
            owns: &owns,
            creates: &[],
            changes: &[],
        };
        let check = CheckFns {
            resolve: resolve_reads_the_amended_owns,
            consumers: no_consumers,
        };
        apply_amend_with(
            &self.work,
            &self.stage,
            request,
            &fake_tree(),
            &self.worktree,
            check,
        )
    }

    fn start(&self, unit_id: &str, brief: &str, after: &[&str]) -> Result<(), String> {
        let after: Vec<String> = after.iter().map(|unit| unit.to_string()).collect();
        let brief = self.worktree.join(brief);
        refuse_held_unit(&self.work, &self.stage, unit_id, &brief, &after)
    }
}

/// Rejects: holding every unit on any failure; dropping the reason.
#[test]
fn held_at_start_names_the_removed_symbol() {
    let fx = fixture();
    assert!(load(&fx.work, STAGE).unwrap().is_none());

    let claims = fx.check(CheckFns {
        resolve: resolve_fails_u_py,
        consumers: no_consumers,
    });

    assert_eq!(claims.stage_id, STAGE);
    assert_eq!(claims.units.len(), 2);
    let py = &claims.units["u-py"];
    assert!(matches!(py.state, ClaimState::Held));
    assert_eq!(py.failures, [PY_REASON]);
    assert_eq!(py.brief, PY_BRIEF);
    assert!(claims.is_held("u-py"));
    let rust = &claims.units["u-rust"];
    assert!(matches!(rust.state, ClaimState::Resolved));
    assert!(rust.failures.is_empty());
    assert_eq!(rust.brief, RUST_BRIEF);
    assert!(!claims.is_held("u-rust"));
    assert!(!claims.is_held("no-such-unit"));
}

/// Rejects: propagating the error; leaving no record.
#[test]
fn check_error_records_unchecked_and_the_stage_starts() {
    let fx = fixture();

    let claims = fx.check(CheckFns {
        resolve: resolve_all,
        consumers: consumers_unavailable,
    });

    for id in ["u-rust", "u-py"] {
        let claim = &claims.units[id];
        assert!(matches!(claim.state, ClaimState::Unchecked), "{id}");
        assert_eq!(claim.failures, ["index unavailable"], "{id}");
        assert!(!claims.is_held(id), "{id}");
    }
}

/// Rejects: writing the plan; releasing without the re-check.
#[test]
fn amend_releases_and_leaves_the_plan_untouched() {
    let fx = fixture();
    save(&fx.work, &record(ClaimState::Held, &[PY_REASON])).unwrap();
    let plans = [fx.repo.join(PLAN), fx.worktree.join(PLAN)];
    let before = plans.each_ref().map(|plan| fs::read(plan).unwrap());

    // Claims that still fail the check keep the unit held.
    let note = fx.amend_owns("src/store/other.py").unwrap();
    assert!(note.contains("unit u-py still held"), "{note}");
    assert!(note.contains(PY_REASON), "{note}");
    assert!(fx.record().is_held("u-py"));

    let note = fx.amend_owns(AMENDED_FILE).unwrap();
    assert_eq!(note, "unit u-py released");
    let claims = fx.record();
    let py = &claims.units["u-py"];
    assert!(matches!(py.state, ClaimState::Resolved));
    assert!(py.failures.is_empty());
    assert_eq!(py.brief, PY_BRIEF);
    let amended = py.amended.as_ref().expect("the amended claims");
    assert_eq!(amended.owns, [AMENDED_FILE]);
    assert!(matches!(claims.units["u-rust"].state, ClaimState::Resolved));

    let after = plans.each_ref().map(|plan| fs::read(plan).unwrap());
    assert!(before == after, "an amend rewrote the plan file");
}

/// Rejects: checking only the unit id and ignoring `after`; refusing a released unit.
#[test]
fn held_native_unit_refused_released_admitted() {
    let fx = fixture();
    save(&fx.work, &record(ClaimState::Held, &[PY_REASON])).unwrap();

    let held = fx.start("u-py", PY_BRIEF, &[]);
    let waiting = fx.start("u-rust", RUST_BRIEF, &["codex:u-py"]);
    for refusal in [held.unwrap_err(), waiting.unwrap_err()] {
        assert!(refusal.contains("unit u-py is held:"), "{refusal}");
        assert!(refusal.contains(PY_REASON), "{refusal}");
        assert!(
            refusal.contains("loom stage units amend store u-py"),
            "{refusal}"
        );
    }
    assert_eq!(fx.start("u-rust", RUST_BRIEF, &[]), Ok(()));

    save(&fx.work, &record(ClaimState::Resolved, &[])).unwrap();
    assert_eq!(fx.start("u-py", PY_BRIEF, &[]), Ok(()));
    assert_eq!(fx.start("u-rust", RUST_BRIEF, &["codex:u-py"]), Ok(()));
}

/// Rejects: an in-memory record; a forget that leaves `state.json`.
#[test]
fn record_survives_restart_cleared_by_reset() {
    let fx = fixture();
    let saved = record(ClaimState::Held, &[PY_REASON]);
    save(&fx.work, &saved).unwrap();
    assert_eq!(load(&fx.work, STAGE).unwrap().as_ref(), Some(&saved));

    // Another work directory holding only the file: the record is read from disk.
    let path = state_path(&fx.work, STAGE);
    assert_eq!(path, fx.work.join("unit-claims/store/state.json"));
    let other = fixture();
    let copy = state_path(&other.work, STAGE);
    fs::create_dir_all(copy.parent().unwrap()).unwrap();
    fs::copy(&path, &copy).unwrap();
    assert_eq!(load(&other.work, STAGE).unwrap().as_ref(), Some(&saved));

    forget(&fx.work, STAGE).unwrap();
    assert!(load(&fx.work, STAGE).unwrap().is_none());
    assert!(!path.parent().unwrap().exists());
}

/// Rejects: printing plan text raw; omitting the amend command.
#[test]
fn signal_lists_a_held_unit() {
    let fx = fixture();
    let raw = "bad\u{1b}[31m symbol\nsecond part";
    save(&fx.work, &record(ClaimState::Held, &[raw])).unwrap();

    let mut content = String::new();
    append_units_section(&mut content, &fx.stage, &fx.work);

    assert!(content.contains("u-rust"), "{content}");
    assert!(
        content.contains("loom stage units amend store u-py"),
        "{content}"
    );
    assert!(!content.contains('\u{1b}'), "{content:?}");
    let held: Vec<&str> = content
        .lines()
        .filter(|line| line.contains("is held:"))
        .collect();
    assert_eq!(held.len(), 1, "{content}");
    assert!(held[0].contains("u-py"), "{content}");
    assert!(held[0].contains("bad"), "{content}");
    assert!(held[0].contains("second part"), "{content}");
}
