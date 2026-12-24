use std::{fs, path::PathBuf};

use chrono::{DateTime, Duration};
use tempfile::TempDir;

use super::*;
use crate::models::stage::{
    units::{Lane, UnitSpec},
    Implementers, Stage,
};
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::scheduling_report;
use crate::plan::ExecutionGraph;
use crate::units::decide::fill::entry_for;

fn orchestrator_for(work: &Path) -> Orchestrator {
    fs::create_dir_all(work.join("stages")).unwrap();
    let config = OrchestratorConfig {
        work_dir: work.to_path_buf(),
        repo_root: work.to_path_buf(),
        plan_id: Some("example".into()),
        enable_skill_routing: false,
        max_parallel_sessions: 2,
        ..Default::default()
    };
    Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap()
}

fn unit(id: &str) -> UnitSpec {
    UnitSpec {
        id: id.into(),
        owns: vec!["src/lib.rs".into()],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: "brief.md".into(),
        after: Vec::new(),
        lane: Lane::Sonnet,
        effort: None,
        facts: Default::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

#[test]
fn the_flag_binds_when_given() {
    let work = TempDir::new().unwrap();
    let mut orchestrator = orchestrator_for(work.path());
    orchestrator.config.max_parallel_from_flag = true;
    orchestrator.units.limits.stages_at_once = 5;

    assert_eq!(orchestrator.stages_at_once(), 2);
}

#[test]
fn the_key_binds_without_the_flag() {
    let work = TempDir::new().unwrap();
    let mut orchestrator = orchestrator_for(work.path());
    orchestrator.config.max_parallel_from_flag = false;
    orchestrator.units.limits.stages_at_once = 5;

    assert_eq!(orchestrator.stages_at_once(), 5);
}

#[test]
fn a_stage_held_by_the_bound_records_its_wait() {
    let work = TempDir::new().unwrap();
    let mut orchestrator = orchestrator_for(work.path());
    let since = Utc::now() - Duration::seconds(30);
    for id in ["capped", "uncapped"] {
        orchestrator.queued_since.insert(id.into(), since);
    }
    orchestrator.units.capped_stages.insert("capped".into());
    orchestrator.note_stage_started("uncapped");
    assert!(!work.path().join("units/waits.json").exists());
    orchestrator.note_stage_started("capped");
    orchestrator.note_stage_started("capped");

    let recorded = waits::load(work.path(), "example").unwrap();
    assert_eq!(recorded.stages.count, 1);
    assert!((30..=35).contains(&recorded.stages.secs), "{recorded:?}");
}

#[test]
fn working_limits_and_unbound_entries_reach_the_report() {
    let work = TempDir::new().unwrap();
    let mut orchestrator = orchestrator_for(work.path());
    let since = Utc::now();
    let state = admission::AdmissionState {
        codex: admission::ProviderAdmission {
            limit: Some(3),
            cut_from: Some(6),
            last_throttle_at: Some(since),
            ..Default::default()
        },
        claude: admission::ProviderAdmission {
            ceiling: Some(4),
            ..Default::default()
        },
        ..Default::default()
    };
    admission::save(work.path(), &state).unwrap();
    let agent_type = "loom-software-engineer".to_string();
    for (stage_id, unit_id) in [("beta", "one"), ("alpha", "two"), ("alpha", "one")] {
        seed_unbound(work.path(), stage_id, unit_id, &agent_type, since);
    }

    assert_eq!(orchestrator.start_ready_stages().unwrap(), 0);
    let report = scheduling_report::read(work.path()).unwrap().unwrap();
    assert_eq!(
        report.provider_limits,
        Some(vec![ProviderLimit {
            provider: Implementer::Codex,
            limit: 3,
            cut_from: 6,
            signal_at: since,
        }])
    );
    let expected =
        [("alpha", "one"), ("alpha", "two"), ("beta", "one")].map(|(stage_id, unit_id)| {
            UnboundUnit {
                stage_id: stage_id.into(),
                unit_id: unit_id.into(),
                agent_type: agent_type.clone(),
                since,
            }
        });
    assert_eq!(report.unbound_units, expected);
}

fn seed_unbound(
    work: &Path,
    stage_id: &str,
    unit_id: &str,
    agent_type: &str,
    since: DateTime<Utc>,
) {
    let mut entry = entry_for(&unit(unit_id), &Default::default());
    entry.state = queue::UnitState::Started;
    entry.worker = Some(queue::Worker::Unbound {
        agent_type: agent_type.into(),
        since,
    });
    queue::update(work, stage_id, |queue| {
        queue.units.push(entry);
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_manual_run_fills_no_queue() {
    let work = TempDir::new().unwrap();
    let mut orchestrator = orchestrator_for(work.path());
    let mut stage = Stage::new("alpha".into(), None);
    stage.unit_record.units.push(unit("one"));
    let _admission = crate::fs::stage_admission::lock(work.path(), &stage.id).unwrap();

    orchestrator.config.manual_mode = true;
    orchestrator.fill_stage_queue(&stage).unwrap();
    assert!(queue::load(work.path(), &stage.id).unwrap().is_none());
    orchestrator.config.manual_mode = false;
    orchestrator.fill_stage_queue(&stage).unwrap();
    let queue = queue::load(work.path(), &stage.id).unwrap().unwrap();
    assert_eq!(queue.units[0].id, "one");
}

#[test]
fn native_providers_follow_the_licensing_stages() {
    let work = TempDir::new().unwrap();
    let mut orchestrator = orchestrator_for(work.path());
    let mut stage = Stage::new("alpha".into(), None);
    for (licenses, providers) in [
        (vec![Implementer::Agy], vec![Provider::Agy]),
        (
            vec![Implementer::Agy, Implementer::Codex],
            vec![Provider::Codex, Provider::Agy],
        ),
        (vec![Implementer::Claude], vec![]),
    ] {
        stage.implementers = Implementers::new(licenses);
        let snapshot = StageSnapshot {
            records: [(stage.id.clone(), (stage.clone(), PathBuf::new()))].into(),
        };
        orchestrator.refresh_native_providers(&snapshot);
        assert_eq!(orchestrator.units.native_providers, providers);
    }
}
