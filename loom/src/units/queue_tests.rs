//! Tests of the unit queue file: what is written, what is refused, and that
//! nothing outside the work directory is read or written.

use std::os::unix::fs::symlink;
use std::path::PathBuf;

use anyhow::bail;
use tempfile::TempDir;

use super::*;

const STAGE: &str = "orders-api";

fn entry(id: &str, kind: UnitKind, state: UnitState, verdict: Option<Verdict>) -> QueueEntry {
    QueueEntry {
        id: id.to_owned(),
        kind,
        lane: Lane::Haiku,
        agent_type: None,
        model: None,
        effort: None,
        brief: format!("docs/briefs/{id}.md"),
        plan_brief: format!("docs/briefs/{id}.md"),
        after: Vec::new(),
        owns: vec![format!("src/{id}.py")],
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict,
        attempts: Vec::new(),
    }
}

fn waiting(id: &str) -> QueueEntry {
    entry(id, UnitKind::Implement, UnitState::Waiting, None)
}

fn time(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_700_000_000 + secs, 0).unwrap()
}

/// An entry with every optional field set.
fn full_entry(id: &str, worker: Worker) -> QueueEntry {
    QueueEntry {
        agent_type: Some("loom-software-developer".to_owned()),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        after: vec!["w0".to_owned()],
        check: vec![AcceptanceCriterion::Simple("pytest tests".to_owned())],
        scope: Some(vec!["src/a.py".to_owned()]),
        ready_since: Some(time(1)),
        refused: Some(StartRefusal {
            since: time(2),
            text: "no lane".to_owned(),
        }),
        started_at: Some(time(3)),
        worker: Some(worker),
        attempts: vec![AttemptRecord {
            attempt: 1,
            lane: "codex terra".to_owned(),
            started_at: Some(time(4)),
            ended_at: time(5),
            end: AttemptEnd::OwnFailure,
            evidence: Some("units/orders-api/evidence/w1-1.txt".to_owned()),
        }],
        ..entry(
            id,
            UnitKind::Implement,
            UnitState::Ended,
            Some(Verdict::Unconfirmed),
        )
    }
}

fn add(work_dir: &Path, stage_id: &str, entries: Vec<QueueEntry>) -> Result<()> {
    update(work_dir, stage_id, |queue| {
        queue.units.extend(entries);
        Ok(())
    })
}

fn queue_path(work_dir: &Path, stage_id: &str) -> PathBuf {
    stage_dir(work_dir, stage_id).unwrap().join(fs::QUEUE_FILE)
}

/// Writes `bytes` as the stage's queue file, past `update`.
fn plant(work_dir: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(stage_dir(work_dir, STAGE).unwrap()).unwrap();
    std::fs::write(queue_path(work_dir, STAGE), bytes).unwrap();
}

fn queue_json(work_dir: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(queue_path(work_dir, STAGE)).unwrap()).unwrap()
}

/// Every reader and writer refuses the stage's queue, and the gate is held.
fn assert_refused(work_dir: &Path) {
    let error = format!("{:#}", load(work_dir, STAGE).unwrap_err());
    assert!(error.contains("units/orders-api/queue.json"), "{error}");
    assert!(add(work_dir, STAGE, vec![waiting("w9")]).is_err());
    assert_eq!(pending_writers(work_dir, STAGE), ["<unreadable queue>"]);
}

#[test]
fn a_queue_round_trips_through_update_and_load() {
    let work = TempDir::new().unwrap();
    let units = vec![
        full_entry(
            "w1",
            Worker::Unbound {
                agent_type: "loom-software-developer".to_owned(),
                since: time(6),
            },
        ),
        full_entry(
            "w2",
            Worker::Claude {
                agent_id: "a1".to_owned(),
            },
        ),
    ];
    update(work.path(), STAGE, |queue| {
        queue.unscoped_review_queued = true;
        queue.drained_at = Some(time(7));
        queue.units = units.clone();
        Ok(())
    })
    .unwrap();

    let expected = UnitQueue {
        v: QUEUE_VERSION,
        stage_id: STAGE.to_owned(),
        unscoped_review_queued: true,
        drained_at: Some(time(7)),
        units,
    };
    assert_eq!(load(work.path(), STAGE).unwrap(), Some(expected));
    let json = queue_json(work.path());
    assert_eq!(json["units"][0]["lane"], "haiku");
    assert_eq!(json["units"][0]["attempts"][0]["end"], "own-failure");
}

#[test]
fn an_absent_queue_loads_as_none_and_updates_from_empty() {
    let work = TempDir::new().unwrap();
    assert_eq!(load(work.path(), STAGE).unwrap(), None);
    assert!(pending_writers(work.path(), STAGE).is_empty());
    assert!(!units_dir(work.path()).exists(), "a read creates nothing");

    let seen = update(work.path(), STAGE, |queue| Ok(queue.clone())).unwrap();
    assert_eq!(seen, UnitQueue::empty(STAGE));
    assert_eq!(load(work.path(), STAGE).unwrap(), Some(seen));
    let json = queue_json(work.path());
    assert!(
        json.get("drained_at").is_none(),
        "an empty option is left out"
    );
}

#[test]
fn a_queue_naming_an_unknown_field_is_refused() {
    let work = TempDir::new().unwrap();
    add(work.path(), STAGE, vec![waiting("w1")]).unwrap();
    let mut json = queue_json(work.path());
    json["units"][0]["x"] = 1.into();
    plant(work.path(), json.to_string().as_bytes());
    assert_refused(work.path());
}

#[test]
fn a_symlinked_queue_file_is_refused() {
    let work = TempDir::new().unwrap();
    let elsewhere = TempDir::new().unwrap();
    add(elsewhere.path(), STAGE, vec![waiting("w1")]).unwrap();
    let target = queue_path(elsewhere.path(), STAGE);
    let before = std::fs::read(&target).unwrap();
    std::fs::create_dir_all(stage_dir(work.path(), STAGE).unwrap()).unwrap();
    symlink(&target, queue_path(work.path(), STAGE)).unwrap();

    assert_refused(work.path());
    assert!(stages(work.path()).is_empty());
    assert_eq!(std::fs::read(&target).unwrap(), before);
}

#[test]
fn a_symlinked_units_directory_is_refused() {
    let work = TempDir::new().unwrap();
    let elsewhere = TempDir::new().unwrap();
    add(elsewhere.path(), STAGE, vec![waiting("w1")]).unwrap();
    let target = queue_path(elsewhere.path(), STAGE);
    let before = std::fs::read(&target).unwrap();
    symlink(units_dir(elsewhere.path()), units_dir(work.path())).unwrap();

    assert_refused(work.path());
    assert!(discard(work.path(), STAGE).is_err());
    assert!(stages(work.path()).is_empty());
    assert_eq!(std::fs::read(&target).unwrap(), before);
}

#[test]
fn a_queue_file_above_the_bound_is_refused() {
    let work = TempDir::new().unwrap();
    add(work.path(), STAGE, vec![waiting("w1")]).unwrap();
    let mut bytes = std::fs::read(queue_path(work.path(), STAGE)).unwrap();
    // Trailing blanks keep the JSON valid, so only the size can refuse it.
    bytes.resize(MAX_QUEUE_BYTES as usize, b' ');
    plant(work.path(), &bytes);
    assert!(load(work.path(), STAGE).unwrap().is_some());

    bytes.push(b' ');
    plant(work.path(), &bytes);
    assert_refused(work.path());
}

#[test]
fn an_update_past_the_bound_writes_nothing() {
    let work = TempDir::new().unwrap();
    add(work.path(), STAGE, vec![waiting("w1")]).unwrap();
    let before = std::fs::read(queue_path(work.path(), STAGE)).unwrap();
    let result = update(work.path(), STAGE, |queue| {
        queue.units[0].brief = "x".repeat(MAX_QUEUE_BYTES as usize);
        Ok(())
    });
    assert!(result.is_err());
    assert_eq!(
        std::fs::read(queue_path(work.path(), STAGE)).unwrap(),
        before
    );
}

#[test]
fn a_queue_of_another_version_or_stage_is_refused() {
    for (field, value) in [
        ("v", serde_json::json!(QUEUE_VERSION + 1)),
        ("stage_id", serde_json::json!("billing")),
    ] {
        let work = TempDir::new().unwrap();
        add(work.path(), STAGE, vec![waiting("w1")]).unwrap();
        let mut json = queue_json(work.path());
        json[field] = value;
        plant(work.path(), json.to_string().as_bytes());
        assert_refused(work.path());
    }
}

#[test]
fn a_file_that_is_no_queue_is_refused() {
    let work = TempDir::new().unwrap();
    plant(work.path(), b"");
    assert_refused(work.path());
    std::fs::remove_file(queue_path(work.path(), STAGE)).unwrap();
    std::fs::create_dir(queue_path(work.path(), STAGE)).unwrap();
    assert_refused(work.path());
}

#[test]
fn a_failed_update_leaves_the_file_unchanged() {
    let work = TempDir::new().unwrap();
    add(work.path(), STAGE, vec![waiting("w1")]).unwrap();
    let before = std::fs::read(queue_path(work.path(), STAGE)).unwrap();
    let result: Result<()> = update(work.path(), STAGE, |queue| {
        queue.units.clear();
        bail!("stop")
    });
    assert_eq!(result.unwrap_err().to_string(), "stop");
    assert_eq!(
        std::fs::read(queue_path(work.path(), STAGE)).unwrap(),
        before
    );
}

#[test]
fn concurrent_updates_lose_no_entry() {
    let work = TempDir::new().unwrap();
    std::thread::scope(|scope| {
        for writer in 0..8 {
            let work_dir = work.path();
            scope.spawn(move || add(work_dir, STAGE, vec![waiting(&format!("w{writer}"))]));
        }
    });
    let mut ids = pending_writers(work.path(), STAGE);
    ids.sort();
    assert_eq!(ids, ["w0", "w1", "w2", "w3", "w4", "w5", "w6", "w7"]);
}

#[test]
fn unit_ids_follow_one_rule() {
    let longest = "a".repeat(64);
    for id in ["w1", "0x", "a-b-c", longest.as_str()] {
        assert!(is_unit_id(id), "{id}");
    }
    let too_long = "a".repeat(65);
    for id in ["", "-a", "A1", "a_b", "a/b", "..", "a.b", too_long.as_str()] {
        assert!(!is_unit_id(id), "{id}");
    }
}

#[test]
fn a_stage_id_that_is_no_id_never_enters_a_path() {
    let parent = TempDir::new().unwrap();
    let work_dir = parent.path().join("work");
    std::fs::create_dir(&work_dir).unwrap();
    for id in ["../x", "../../x", "/x", ""] {
        assert!(stage_dir(&work_dir, id).is_err(), "{id}");
        assert!(load(&work_dir, id).is_err(), "{id}");
        assert!(update(&work_dir, id, |_| Ok(())).is_err(), "{id}");
        assert!(discard(&work_dir, id).is_err(), "{id}");
    }
    assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 1);
    assert_eq!(std::fs::read_dir(&work_dir).unwrap().count(), 0);
}

#[test]
fn pending_writers_lists_pending_writer_entries_only() {
    use UnitKind::{Fix, Implement, Review};
    use UnitState::{Ended, Started, Waiting};
    let work = TempDir::new().unwrap();
    let entries = vec![
        entry("w1", Implement, Waiting, None),
        entry("f1", Fix, Ended, Some(Verdict::Checking)),
        entry("w2", Implement, Ended, Some(Verdict::Passed)),
        entry("r1", Review, Started, None),
        entry("w3", Implement, Ended, Some(Verdict::Undecided)),
        entry("w4", Implement, Ended, Some(Verdict::Exhausted)),
    ];
    add(work.path(), STAGE, entries).unwrap();
    assert_eq!(pending_writers(work.path(), STAGE), ["w1", "f1", "w3"]);
}

#[test]
fn only_an_admitted_or_started_entry_holds_a_slot() {
    for (state, expected) in [
        (UnitState::Waiting, false),
        (UnitState::Admitted, true),
        (UnitState::Started, true),
        (UnitState::Ended, false),
    ] {
        let review = entry("r1", UnitKind::Review, state, None);
        assert_eq!(review.holds_slot(), expected, "{state:?}");
    }
}

#[test]
fn stages_lists_the_stage_directories_holding_a_queue() {
    let work = TempDir::new().unwrap();
    assert!(stages(work.path()).is_empty());
    for stage in ["orders-api", "billing"] {
        add(work.path(), stage, Vec::new()).unwrap();
    }
    let units = units_dir(work.path());
    std::fs::create_dir(units.join("no-queue")).unwrap();
    std::fs::create_dir(units.join("not.an.id")).unwrap();
    std::fs::write(units.join("not.an.id").join(fs::QUEUE_FILE), "{}").unwrap();
    std::fs::write(units.join("admission.json"), "{}").unwrap();
    symlink(units.join("billing"), units.join("linked")).unwrap();
    assert_eq!(stages(work.path()), ["billing", "orders-api"]);
}

#[test]
fn discard_removes_the_queue_and_its_records() {
    let work = TempDir::new().unwrap();
    discard(work.path(), STAGE).unwrap();
    assert!(
        !units_dir(work.path()).exists(),
        "nothing to drop, nothing created"
    );

    add(work.path(), STAGE, vec![waiting("w1")]).unwrap();
    add(work.path(), "billing", vec![waiting("b1")]).unwrap();
    let stage = stage_dir(work.path(), STAGE).unwrap();
    std::fs::write(stage.join(STRAY_FILE), "[]").unwrap();
    for name in ["admitted", "claimed", "attempts", "checks", "evidence"] {
        std::fs::create_dir(stage.join(name)).unwrap();
        std::fs::write(stage.join(name).join("w1.json"), "{}").unwrap();
    }

    for _ in 0..2 {
        discard(work.path(), STAGE).unwrap();
        let left: Vec<_> = std::fs::read_dir(&stage)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["queue.lock"]);
        assert_eq!(stages(work.path()), ["billing"]);
        assert_eq!(pending_writers(work.path(), "billing"), ["b1"]);
    }
}

#[test]
fn discard_drops_a_planted_link_and_leaves_its_target() {
    let work = TempDir::new().unwrap();
    let target = work.path().join("kept.json");
    std::fs::write(&target, "kept").unwrap();
    std::fs::create_dir_all(stage_dir(work.path(), STAGE).unwrap()).unwrap();
    symlink(&target, queue_path(work.path(), STAGE)).unwrap();
    discard(work.path(), STAGE).unwrap();
    assert_eq!(load(work.path(), STAGE).unwrap(), None);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "kept");
}
