//! Tests for `refuse_held_unit`: refusing held units by id, brief path, or `--after`.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use super::refuse_held_unit;
use crate::models::stage::{Lane, Stage, UnitFacts, UnitSpec};
use crate::unit_claims::{save, state_path, ClaimState, UnitClaim, UnitClaims};

const STAGE_ID: &str = "held-stage";
const PY_BRIEF: &str = "briefs/u-py.md";
const RUST_BRIEF: &str = "briefs/u-rust.md";
const PY_FAILURE: &str = "symbol parse_args not found";

struct HeldFx {
    _tmp: tempfile::TempDir,
    work: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

fn make_unit(id: &str, owns: &str, brief: &str, lane: Lane) -> UnitSpec {
    UnitSpec {
        id: id.to_string(),
        owns: vec![owns.to_string()],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: brief.to_string(),
        after: Vec::new(),
        lane,
        facts: UnitFacts::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

fn held_fx() -> HeldFx {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let root = tmp.path().canonicalize().expect("canonical");
    let work = root.join("work");
    let worktree = root.join("worktree");
    fs::create_dir_all(&work).expect("work dir");
    fs::create_dir_all(&worktree).expect("worktree dir");
    let mut stage = Stage {
        id: STAGE_ID.to_string(),
        ..Stage::default()
    };
    stage.unit_record.units = vec![
        make_unit("u-py", "src/args.py", PY_BRIEF, Lane::CodexTerra),
        make_unit("u-rust", "src/load.rs", RUST_BRIEF, Lane::CodexTerra),
    ];
    HeldFx {
        _tmp: tmp,
        work,
        worktree,
        stage,
    }
}

fn claim(state: ClaimState, failures: &[&str], brief: &str) -> UnitClaim {
    UnitClaim {
        state,
        failures: failures.iter().map(|s| s.to_string()).collect(),
        amended: None,
        brief: brief.to_string(),
    }
}

fn save_record(fx: &HeldFx, py_state: ClaimState, py_failures: &[&str], py_brief: &str) {
    let mut units = BTreeMap::new();
    units.insert("u-py".to_string(), claim(py_state, py_failures, py_brief));
    units.insert(
        "u-rust".to_string(),
        claim(ClaimState::Resolved, &[], RUST_BRIEF),
    );
    let record = UnitClaims {
        stage_id: STAGE_ID.to_string(),
        units,
        notes: Vec::new(),
    };
    save(&fx.work, &record).expect("save unit claims");
}

#[test]
fn a_held_unit_is_refused_with_the_amend_command() {
    let mut fx = held_fx();
    save_record(&fx, ClaimState::Held, &[PY_FAILURE], PY_BRIEF);

    let err = refuse_held_unit(
        &fx.work,
        &fx.stage,
        "u-py",
        &fx.worktree.join(PY_BRIEF),
        &[],
    )
    .expect_err("held unit id must be refused");
    assert!(
        err.contains("unit u-py is held: symbol parse_args not found"),
        "{err}"
    );
    assert!(
        err.contains("loom stage units amend held-stage u-py"),
        "{err}"
    );

    let err = refuse_held_unit(
        &fx.work,
        &fx.stage,
        "other",
        &fx.worktree.join(PY_BRIEF),
        &[],
    )
    .expect_err("brief path of held unit must be refused under another id");
    assert!(err.contains("unit u-py is held"), "{err}");

    fx.stage.unit_record.units[0].brief = "other/u-py.md".to_string();
    let err = refuse_held_unit(
        &fx.work,
        &fx.stage,
        "other",
        &fx.worktree.join(PY_BRIEF),
        &[],
    )
    .expect_err("record brief must match even when UnitSpec.brief differs");
    assert!(err.contains("unit u-py is held"), "{err}");
}

#[test]
fn a_released_unit_is_admitted() {
    let fx = held_fx();
    let py_brief = fx.worktree.join(PY_BRIEF);
    let rust_brief = fx.worktree.join(RUST_BRIEF);

    assert_eq!(
        refuse_held_unit(&fx.work, &fx.stage, "u-py", &py_brief, &[]),
        Ok(())
    );

    save_record(&fx, ClaimState::Held, &[PY_FAILURE], PY_BRIEF);
    assert_eq!(
        refuse_held_unit(&fx.work, &fx.stage, "u-rust", &rust_brief, &[]),
        Ok(())
    );

    save_record(&fx, ClaimState::Resolved, &[], PY_BRIEF);
    assert_eq!(
        refuse_held_unit(&fx.work, &fx.stage, "u-py", &py_brief, &[]),
        Ok(())
    );
}

#[test]
fn a_start_after_a_held_unit_is_refused() {
    let fx = held_fx();
    save_record(&fx, ClaimState::Held, &[PY_FAILURE], PY_BRIEF);
    let rust_brief = fx.worktree.join(RUST_BRIEF);

    for selector in ["codex:u-py", "agy:u-py"] {
        let after = vec![selector.to_string()];
        let err = refuse_held_unit(&fx.work, &fx.stage, "u-rust", &rust_brief, &after)
            .expect_err("waiting on a held unit must be refused");
        assert!(err.contains("unit u-py is held"), "{selector}: {err}");
    }
}

#[test]
fn unreadable_claims_and_empty_record_brief_behave_safely() {
    let fx = held_fx();
    save_record(&fx, ClaimState::Held, &[], "");
    assert_eq!(
        refuse_held_unit(
            &fx.work,
            &fx.stage,
            "other",
            &fx.worktree.join(PY_BRIEF),
            &[]
        ),
        Ok(())
    );
    let err = refuse_held_unit(
        &fx.work,
        &fx.stage,
        "u-py",
        &fx.worktree.join(PY_BRIEF),
        &[],
    )
    .expect_err("held unit without failure text still refuses");
    assert!(err.contains("no reason recorded"), "{err}");

    let path = state_path(&fx.work, STAGE_ID);
    fs::write(&path, "{not valid json").expect("corrupt state.json");
    assert_eq!(
        refuse_held_unit(
            &fx.work,
            &fx.stage,
            "u-py",
            &fx.worktree.join(PY_BRIEF),
            &[]
        ),
        Ok(())
    );
}

#[test]
fn a_unit_that_waits_on_a_held_unit_is_refused() {
    let mut fx = held_fx();
    let mut last = make_unit("u-last", "src/last.rs", "briefs/u-last.md", Lane::Haiku);
    last.after = vec!["u-rust".to_string()];
    fx.stage.unit_record.units[1].after = vec!["u-py".to_string()];
    fx.stage.unit_record.units.push(last);
    save_record(&fx, ClaimState::Held, &[PY_FAILURE], PY_BRIEF);

    for (id, brief) in [("u-rust", RUST_BRIEF), ("u-last", "briefs/u-last.md")] {
        let brief = fx.worktree.join(brief);
        let err = refuse_held_unit(&fx.work, &fx.stage, id, &brief, &[])
            .expect_err("a unit waiting on a held one must be refused");
        assert!(err.contains("unit u-py is held"), "{id}: {err}");
    }
}

#[test]
fn the_unreadable_record_warning_carries_no_control_character() {
    let error = anyhow::anyhow!("unknown field `a\u{1b}[31m\nb`");
    let line = super::unreadable_claims(STAGE_ID, &error);
    assert!(!line.contains(char::is_control), "{line:?}");
}
