use tempfile::TempDir;

use super::*;
use crate::models::stage::units::{Lane, UnitRecord, UnitSpec};
use crate::models::stage::StageType;
use crate::unit_claims::{AmendedClaims, ClaimState, UnitClaim, UnitClaims};
use crate::units::queue::UnitState;

fn unit(id: &str, owns: &str) -> UnitSpec {
    UnitSpec {
        id: id.into(),
        owns: vec![owns.into()],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: "brief.md".into(),
        after: Vec::new(),
        lane: Lane::CodexTerra,
        effort: None,
        facts: Default::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

fn stage(units: Vec<UnitSpec>) -> Stage {
    Stage {
        id: "stage-a".into(),
        unit_record: UnitRecord {
            units,
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn the_queue_exists_before_the_first_spawn() {
    let work = TempDir::new().unwrap();
    let stage = stage(vec![unit("first", "a"), unit("second", "b")]);

    assert!(fill_queue(work.path(), &stage).unwrap());
    let queue = queue::load(work.path(), &stage.id).unwrap().unwrap();
    let entries: Vec<_> = queue
        .units
        .iter()
        .map(|entry| (entry.id.as_str(), entry.state))
        .collect();
    assert_eq!(
        entries,
        [
            ("first", UnitState::Waiting),
            ("second", UnitState::Waiting)
        ]
    );
}

#[test]
fn the_fill_takes_the_amended_owns() {
    let work = TempDir::new().unwrap();
    let stage = stage(vec![unit("first", "a")]);
    unit_claims::save(
        work.path(),
        &UnitClaims {
            stage_id: stage.id.clone(),
            units: [(
                "first".into(),
                UnitClaim {
                    state: ClaimState::Resolved,
                    failures: Vec::new(),
                    amended: Some(AmendedClaims {
                        owns: vec!["b".into()],
                        creates: Vec::new(),
                        changes: Vec::new(),
                    }),
                    brief: "brief.md".into(),
                },
            )]
            .into(),
            notes: Vec::new(),
        },
    )
    .unwrap();

    assert!(fill_queue(work.path(), &stage).unwrap());
    let queue = queue::load(work.path(), &stage.id).unwrap().unwrap();
    assert_eq!(queue.units[0].owns, ["b"]);
}

#[test]
fn the_fill_maps_owns_from_the_working_directory() {
    let work = TempDir::new().unwrap();
    let mut stage = stage(vec![unit("first", "src/cart/**")]);
    stage.working_dir = Some("web".into());

    assert!(fill_queue(work.path(), &stage).unwrap());
    let queue = queue::load(work.path(), &stage.id).unwrap().unwrap();
    assert_eq!(queue.units[0].owns, ["web/src/cart/**"]);
}

#[test]
fn a_second_fill_changes_nothing() {
    let work = TempDir::new().unwrap();
    let stage = stage(vec![unit("first", "a")]);
    assert!(fill_queue(work.path(), &stage).unwrap());
    let started = queue::update(work.path(), &stage.id, |queue| {
        queue.units[0].state = UnitState::Started;
        Ok(queue.clone())
    })
    .unwrap();

    assert!(!fill_queue(work.path(), &stage).unwrap());
    assert_eq!(queue::load(work.path(), &stage.id).unwrap(), Some(started));
}

#[test]
fn a_stage_without_units_gets_no_queue() {
    let work = TempDir::new().unwrap();
    let stage = stage(Vec::new());

    assert!(!fill_queue(work.path(), &stage).unwrap());
    assert_eq!(queue::load(work.path(), &stage.id).unwrap(), None);
}

#[test]
fn a_stage_nobody_ticks_gets_no_queue() {
    for stage_type in [
        StageType::Knowledge,
        StageType::IntegrationVerify,
        StageType::KnowledgeDistill,
    ] {
        let work = TempDir::new().unwrap();
        let mut stage = stage(vec![unit("first", "a")]);
        stage.stage_type = stage_type;

        assert!(!fill_queue(work.path(), &stage).unwrap(), "{stage_type:?}");
        assert_eq!(queue::load(work.path(), &stage.id).unwrap(), None);
    }
}
