use super::{completion_note, forget};
use std::fs;
use std::os::unix::fs::symlink;
use tempfile::TempDir;

#[test]
fn forget_removes_the_stage_directory() {
    let work = TempDir::new().unwrap();
    let claims = work.path().join("unit-claims");
    fs::create_dir_all(claims.join("s1")).unwrap();
    fs::create_dir_all(claims.join("s2")).unwrap();
    fs::write(claims.join("s1/a.json"), "{}").unwrap();
    fs::write(claims.join("s1/b.json"), "{}").unwrap();
    fs::write(claims.join("s2/c.json"), "{}").unwrap();

    forget(work.path(), "s1").unwrap();

    assert!(!claims.join("s1").exists());
    assert!(claims.join("s2/c.json").is_file());
}

#[test]
fn completion_note_is_none_without_a_record() {
    let work = TempDir::new().unwrap();
    assert_eq!(completion_note(work.path(), "s1"), None);
}

#[test]
fn forget_is_quiet_when_nothing_exists() {
    let work = TempDir::new().unwrap();
    forget(work.path(), "s1").unwrap();
    fs::create_dir(work.path().join("unit-claims")).unwrap();
    forget(work.path(), "s1").unwrap();
}

#[test]
fn a_stage_id_that_climbs_out_is_refused() {
    let work = TempDir::new().unwrap();
    fs::create_dir(work.path().join("unit-claims")).unwrap();
    let outside = work.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("keep.txt"), "keep").unwrap();

    for stage_id in ["../outside", "a/b", "", ".."] {
        assert!(forget(work.path(), stage_id).is_err(), "{stage_id:?}");
    }
    assert!(outside.join("keep.txt").is_file());
}

#[test]
fn a_symlinked_stage_directory_is_not_followed() {
    let work = TempDir::new().unwrap();
    let claims = work.path().join("unit-claims");
    let target = work.path().join("target");
    fs::create_dir(&claims).unwrap();
    fs::create_dir(&target).unwrap();
    fs::write(target.join("keep.txt"), "keep").unwrap();
    symlink(&target, claims.join("s1")).unwrap();
    fs::create_dir(claims.join("s3")).unwrap();
    symlink(&target, claims.join("s3/link")).unwrap();

    assert!(forget(work.path(), "s1").is_err());
    assert!(target.join("keep.txt").is_file());

    forget(work.path(), "s3").unwrap();
    assert!(!claims.join("s3").exists());
    assert!(target.join("keep.txt").is_file());
}

#[test]
fn a_nested_directory_is_refused() {
    let work = TempDir::new().unwrap();
    let nested = work.path().join("unit-claims/s1/nested");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("keep.txt"), "keep").unwrap();

    assert!(forget(work.path(), "s1").is_err());
    assert!(nested.join("keep.txt").is_file());
}

mod store_tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use tempfile::TempDir;

    use crate::models::stage::{AcceptanceCriterion, Lane, Stage, UnitFacts, UnitSpec};
    use crate::unit_claims::{
        completion_note, effective_units, forget, load, save, state_path, AmendedClaims,
        ClaimState, UnitClaim, UnitClaims,
    };

    const RUST_FAILURE: &str = "symbol load_store not found in src/store.rs";
    const PY_FAILURE: &str = "path src/store/load.py is not tracked";

    fn claims(stage: &str, rows: &[(&str, ClaimState)]) -> UnitClaims {
        let units = rows
            .iter()
            .map(|(id, state)| {
                let failures = match state {
                    ClaimState::Held if id.contains("py") => vec![PY_FAILURE.to_string()],
                    ClaimState::Held => vec![RUST_FAILURE.to_string()],
                    _ => Vec::new(),
                };
                (
                    (*id).to_string(),
                    UnitClaim {
                        state: *state,
                        failures,
                        amended: None,
                        brief: format!("doc/briefs/{id}.md"),
                    },
                )
            })
            .collect();
        UnitClaims {
            stage_id: stage.to_string(),
            units,
            notes: Vec::new(),
        }
    }

    fn sample_stage() -> Stage {
        let mut stage = Stage {
            id: "s1".to_string(),
            ..Stage::default()
        };
        stage.unit_record.units = vec![
            UnitSpec {
                id: "u-rust".to_string(),
                owns: vec!["src/store.rs".to_string()],
                creates: vec!["NewStore".to_string()],
                changes: vec!["load_store".to_string()],
                brief: "doc/briefs/u-rust.md".to_string(),
                after: Vec::new(),
                lane: Lane::Haiku,
                effort: None,
                facts: UnitFacts::default(),
                check: vec![AcceptanceCriterion::Simple(
                    "cargo test --lib store".to_string(),
                )],
                why: String::new(),
            },
            UnitSpec {
                id: "u-py".to_string(),
                owns: vec!["src/store/load.py".to_string()],
                creates: vec!["PyStore".to_string()],
                changes: vec!["parse_args".to_string()],
                brief: "doc/briefs/u-py.md".to_string(),
                after: vec!["u-rust".to_string()],
                lane: Lane::CodexTerra,
                effort: None,
                facts: UnitFacts::default(),
                check: vec![AcceptanceCriterion::Simple(
                    "pytest tests/test_load.py".to_string(),
                )],
                why: String::new(),
            },
        ];
        stage
    }

    #[test]
    fn a_record_survives_reload_and_is_cleared() {
        let work = TempDir::new().unwrap();
        assert_eq!(load(work.path(), "never-saved").unwrap(), None);

        let saved = claims(
            "s1",
            &[("u-rust", ClaimState::Held), ("u-py", ClaimState::Held)],
        );
        save(work.path(), &saved).unwrap();
        assert_eq!(load(work.path(), "s1").unwrap(), Some(saved));

        forget(work.path(), "s1").unwrap();
        assert_eq!(load(work.path(), "s1").unwrap(), None);
        assert!(!work.path().join("unit-claims/s1").exists());
    }

    #[test]
    fn a_symlinked_state_file_is_refused() {
        let work = TempDir::new().unwrap();
        fs::create_dir_all(work.path().join("unit-claims/s1")).unwrap();
        let target = work.path().join("target.json");
        fs::write(&target, "{}").unwrap();
        symlink(&target, state_path(work.path(), "s1")).unwrap();

        let record = claims(
            "s1",
            &[("u-rust", ClaimState::Held), ("u-py", ClaimState::Held)],
        );
        assert!(load(work.path(), "s1").is_err());
        assert!(save(work.path(), &record).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "{}");

        let real_dir = work.path().join("real-stage");
        fs::create_dir(&real_dir).unwrap();
        symlink(&real_dir, work.path().join("unit-claims/s2")).unwrap();
        let record2 = claims(
            "s2",
            &[("u-rust", ClaimState::Held), ("u-py", ClaimState::Held)],
        );
        assert!(save(work.path(), &record2).is_err());
        assert!(!real_dir.join("state.json").exists());
    }

    #[test]
    fn an_oversized_record_is_refused() {
        let work = TempDir::new().unwrap();
        let path = state_path(work.path(), "s1");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![b' '; 1024 * 1024 + 1]).unwrap();
        assert!(load(work.path(), "s1").is_err());

        let mut big = claims(
            "s2",
            &[("u-rust", ClaimState::Held), ("u-py", ClaimState::Held)],
        );
        big.units
            .get_mut("u-py")
            .unwrap()
            .failures
            .push("x".repeat(1_258_292));
        assert!(save(work.path(), &big).is_err());
        assert!(!state_path(work.path(), "s2").exists());
    }

    #[test]
    fn is_held_is_false_for_an_unknown_unit() {
        let record = claims(
            "s1",
            &[
                ("u-rust", ClaimState::Held),
                ("u-py", ClaimState::Resolved),
                ("u-go", ClaimState::Unchecked),
            ],
        );
        assert!(!record.is_held("nope"));
        assert!(record.is_held("u-rust"));
        assert!(!record.is_held("u-py"));
        assert!(!record.is_held("u-go"));
    }

    #[test]
    fn a_stage_id_that_climbs_out_is_refused() {
        let outer = TempDir::new().unwrap();
        let work = outer.path().join("work");
        fs::create_dir(&work).unwrap();

        for stage_id in ["../x", "a/b", ""] {
            assert!(load(&work, stage_id).is_err(), "{stage_id:?}");
            let record = claims(
                stage_id,
                &[("u-rust", ClaimState::Held), ("u-py", ClaimState::Held)],
            );
            assert!(save(&work, &record).is_err(), "{stage_id:?}");
        }
        assert!(!outer.path().join("x").exists());
        assert!(!work.join("unit-claims").exists());
    }

    #[test]
    fn effective_units_apply_the_amended_claims() {
        let work = TempDir::new().unwrap();
        let stage = sample_stage();
        assert_eq!(
            effective_units(work.path(), &stage).unwrap(),
            stage.unit_record.units
        );

        let mut record = claims(
            "s1",
            &[("u-rust", ClaimState::Held), ("u-py", ClaimState::Held)],
        );
        record.units.get_mut("u-py").unwrap().amended = Some(AmendedClaims {
            owns: vec!["src/store/new_load.py".to_string()],
            creates: vec!["NewPyStore".to_string()],
            changes: Vec::new(),
        });
        save(work.path(), &record).unwrap();

        let units = effective_units(work.path(), &stage).unwrap();
        assert_eq!(units[0], stage.unit_record.units[0]);
        assert_eq!(units[1].owns, ["src/store/new_load.py"]);
        assert_eq!(units[1].creates, ["NewPyStore"]);
        assert!(units[1].changes.is_empty());
        assert_eq!(units[1].lane, stage.unit_record.units[1].lane);
        assert_eq!(units[1].after, stage.unit_record.units[1].after);
        assert_eq!(units[1].check, stage.unit_record.units[1].check);
        assert_eq!(units[1].brief, stage.unit_record.units[1].brief);

        fs::write(state_path(work.path(), "s1"), "{bad}").unwrap();
        assert!(effective_units(work.path(), &stage).is_err());
    }

    #[test]
    fn completion_note_names_each_held_unit_once() {
        let work = TempDir::new().unwrap();
        assert_eq!(completion_note(work.path(), "s1"), None);

        let mixed = claims(
            "s1",
            &[
                ("u-rust", ClaimState::Held),
                ("u-py", ClaimState::Held),
                ("u-go", ClaimState::Resolved),
                ("u-ts", ClaimState::Unchecked),
            ],
        );
        save(work.path(), &mixed).unwrap();
        let line = completion_note(work.path(), "s1").expect("held units note");
        assert_eq!(line.matches("u-rust").count(), 1, "{line}");
        assert_eq!(line.matches("u-py").count(), 1, "{line}");
        assert!(!line.contains("u-go"), "{line}");
        assert!(!line.contains("u-ts"), "{line}");
        assert!(line.contains("loom stage units show s1"), "{line}");

        let none_held = claims(
            "s1",
            &[
                ("u-rust", ClaimState::Resolved),
                ("u-py", ClaimState::Unchecked),
            ],
        );
        save(work.path(), &none_held).unwrap();
        assert_eq!(completion_note(work.path(), "s1"), None);

        fs::write(state_path(work.path(), "s1"), "{bad}").unwrap();
        assert_eq!(completion_note(work.path(), "s1"), None);
    }

    #[test]
    fn save_leaves_no_temp_file() {
        let work = TempDir::new().unwrap();
        let record = claims(
            "s1",
            &[("u-rust", ClaimState::Held), ("u-py", ClaimState::Held)],
        );
        save(work.path(), &record).unwrap();

        let entries: Vec<String> = fs::read_dir(work.path().join("unit-claims/s1"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["state.json"]);
    }
}
