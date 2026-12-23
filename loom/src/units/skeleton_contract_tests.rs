//! Contracts of the unit scheduler's shared types: what the queue file reader
//! accepts and refuses, which ids may enter a path, that the lane table covers
//! every lane, and that a written claim token is read back with its exact head.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use chrono::{DateTime, TimeZone, Utc};
use serde_json::Value;
use tempfile::TempDir;

use crate::models::stage::units::Lane;
use crate::models::stage::{AcceptanceCriterion, Implementer};
use crate::units::lane;
use crate::units::queue::{
    self, AttemptEnd, AttemptRecord, QueueEntry, StartRefusal, UnitKind, UnitState, Verdict, Worker,
};
use crate::units::token::{self, ClaimToken};

const STAGE: &str = "queue-skeleton";
const UNREADABLE: &str = "<unreadable queue>";

fn at(minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 4, 5, minute, 6)
        .single()
        .expect("fixed test time")
}

fn entry(id: &str, kind: UnitKind) -> QueueEntry {
    QueueEntry {
        id: id.to_string(),
        kind,
        lane: Lane::Sonnet,
        agent_type: None,
        model: None,
        effort: None,
        brief: format!("briefs/{id}.md"),
        plan_brief: format!("briefs/{id}.md"),
        after: Vec::new(),
        owns: Vec::new(),
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Waiting,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    }
}

/// A waiting implement entry with every optional field filled.
fn full_entry() -> QueueEntry {
    let mut full = entry("w1", UnitKind::Implement);
    full.agent_type = Some("loom-software-engineer".to_string());
    full.model = Some("sonnet".to_string());
    full.effort = Some("medium".to_string());
    full.after = vec!["w0".to_string()];
    full.owns = vec!["src/a.rs".to_string()];
    full.check = vec![AcceptanceCriterion::Simple("true".to_string())];
    full.scope = Some(vec!["src/a.rs".to_string()]);
    full.attempt = 2;
    full.ready_since = Some(at(1));
    full.refused = Some(StartRefusal {
        since: at(2),
        text: "start refused".to_string(),
    });
    full.started_at = Some(at(3));
    full.worker = Some(Worker::Claude {
        agent_id: "agent-1".to_string(),
    });
    full.verdict = Some(Verdict::Unconfirmed);
    full.attempts = vec![AttemptRecord {
        attempt: 1,
        lane: "haiku".to_string(),
        started_at: Some(at(4)),
        ended_at: at(5),
        end: AttemptEnd::OwnFailure,
        evidence: Some("units/evidence/w1-1.log".to_string()),
    }];
    full
}

/// A temporary directory holding a work directory with a valid two-entry queue.
struct Written {
    tmp: TempDir,
    work: PathBuf,
}

impl Written {
    fn new() -> Self {
        let tmp = TempDir::new().expect("temp dir");
        let work = tmp.path().join("work");
        fs::create_dir(&work).expect("work dir");
        queue::update(&work, STAGE, |q| {
            q.units.push(full_entry());
            q.units.push(entry("r1", UnitKind::Review));
            Ok(())
        })
        .expect("write the valid queue");
        Self { tmp, work }
    }

    fn queue_path(&self) -> PathBuf {
        self.work.join("units").join(STAGE).join("queue.json")
    }

    fn edit_json(&self, edit: impl FnOnce(&mut Value)) {
        let bytes = fs::read(self.queue_path()).expect("read queue file");
        let mut doc: Value = serde_json::from_slice(&bytes).expect("queue file is JSON");
        edit(&mut doc);
        let out = serde_json::to_vec(&doc).expect("serialize edited queue");
        fs::write(self.queue_path(), out).expect("write edited queue");
    }

    fn pad_to(&self, len: usize) {
        let mut bytes = fs::read(self.queue_path()).expect("read queue file");
        assert!(
            bytes.len() < len,
            "padding: valid queue is already too long"
        );
        bytes.resize(len, b' ');
        fs::write(self.queue_path(), bytes).expect("write padded queue");
    }

    fn assert_refused(&self, case: &str) {
        let loaded = queue::load(&self.work, STAGE);
        assert!(loaded.is_err(), "{case}: load must be Err, got {loaded:?}");
        assert_eq!(
            queue::pending_writers(&self.work, STAGE),
            vec![UNREADABLE.to_string()],
            "{case}: an unreadable queue must hold the gate"
        );
    }
}

fn assert_round_trip(written: &Written) {
    let loaded = queue::load(&written.work, STAGE)
        .expect("round trip: load")
        .expect("round trip: queue file present");
    assert_eq!(loaded.v, 1, "round trip: version");
    assert_eq!(loaded.stage_id, STAGE, "round trip: stage id");
    assert_eq!(
        loaded.units,
        vec![full_entry(), entry("r1", UnitKind::Review)],
        "round trip: units"
    );
    assert_eq!(
        queue::pending_writers(&written.work, STAGE),
        vec!["w1".to_string()],
        "round trip: only the writer entry is a pending writer"
    );
}

fn refuses_edited_documents() {
    let case = Written::new();
    case.edit_json(|doc| doc["surprise"] = Value::from(1));
    case.assert_refused("(a) unknown top-level field");

    let case = Written::new();
    case.edit_json(|doc| doc["units"][0]["surprise"] = Value::from(1));
    case.assert_refused("(b) unknown entry field");

    let case = Written::new();
    case.pad_to(1_048_577);
    case.assert_refused("(e) one byte over the size limit");

    let case = Written::new();
    case.edit_json(|doc| doc["v"] = Value::from(2));
    case.assert_refused("(f) unknown version");
}

fn refuses_links() {
    let case = Written::new();
    let moved = case.queue_path().with_file_name("moved.json");
    fs::rename(case.queue_path(), &moved).expect("move queue file");
    symlink("moved.json", case.queue_path()).expect("link queue file");
    case.assert_refused("(c) queue.json is a symlink");

    let case = Written::new();
    let outside = case.tmp.path().join("moved-units");
    fs::rename(case.work.join("units"), &outside).expect("move units dir");
    symlink(&outside, case.work.join("units")).expect("link units dir");
    case.assert_refused("(d) units is a symlink leaving the work dir");
}

#[test]
fn queue_file_round_trips_and_refuses_unsafe_input() {
    let written = Written::new();
    assert_round_trip(&written);

    written.pad_to(1_048_576);
    let at_limit = queue::load(&written.work, STAGE);
    assert!(
        matches!(at_limit, Ok(Some(_))),
        "control for (e): a file of exactly the limit must load, got {at_limit:?}"
    );

    refuses_edited_documents();
    refuses_links();
}

/// Every path below `root`, sorted, without following links.
fn listing(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut open = vec![root.to_path_buf()];
    while let Some(dir) = open.pop() {
        for item in fs::read_dir(&dir).expect("read dir") {
            let path = item.expect("dir entry").path();
            let meta = fs::symlink_metadata(&path).expect("metadata");
            if meta.is_dir() {
                open.push(path.clone());
            }
            found.push(path);
        }
    }
    found.sort();
    found
}

fn claim(unit_id: &str, attempt: u32, head: String) -> ClaimToken {
    ClaimToken {
        unit_id: unit_id.to_string(),
        attempt,
        kind: UnitKind::Implement,
        agent_type: "loom-software-engineer".to_string(),
        model: Some("sonnet".to_string()),
        effort: Some("medium".to_string()),
        prompt_head: head,
        scope: Some(vec!["src/a.rs".to_string()]),
        admitted_at: at(7),
    }
}

#[test]
fn a_unit_id_that_is_no_id_never_enters_a_path() {
    let tmp = TempDir::new().expect("temp dir");
    let work = tmp.path().join("state").join("work");
    fs::create_dir_all(&work).expect("work dir");
    let before = listing(tmp.path());

    for bad in ["../x", "A", "a_b"] {
        let wrote = token::write(&work, STAGE, &claim(bad, 1, "head".to_string()));
        assert!(wrote.is_err(), "unit id {bad:?}: token::write must be Err");
        assert_eq!(
            listing(tmp.path()),
            before,
            "unit id {bad:?}: nothing may be created"
        );
    }

    let loaded = queue::load(&work, "../x");
    assert!(
        loaded.is_err(),
        "stage id ../x: load must be Err, got {loaded:?}"
    );
    assert_eq!(
        listing(tmp.path()),
        before,
        "stage id ../x: nothing may be created"
    );

    assert!(queue::is_unit_id("w1"), "w1 is a unit id");
    assert!(queue::is_unit_id(&"a".repeat(64)), "64 bytes is a unit id");
    assert!(!queue::is_unit_id(&"a".repeat(65)), "65 bytes is too long");
}

fn assert_one_row(entry: Lane) {
    let spec = lane::spec(entry);
    assert!(!spec.effort.is_empty(), "{entry:?}: effort is empty");
    assert_ne!(spec.effort, "xhigh", "{entry:?}: table effort");

    for provider in [Implementer::Claude, Implementer::Codex, Implementer::Agy] {
        let expected = usize::from(provider == entry.provider());
        let held = lane::ladder(provider)
            .iter()
            .filter(|l| **l == entry)
            .count();
        assert_eq!(held, expected, "{entry:?}: rows on the {provider:?} ladder");
    }
}

fn assert_moves(from: Lane, mechanical: bool) {
    assert_ne!(
        lane::effort(from, mechanical),
        "xhigh",
        "{from:?} mechanical={mechanical}: effort"
    );
    for to in [Implementer::Claude, Implementer::Codex, Implementer::Agy] {
        let entered = lane::entry_lane(from, to, mechanical);
        let case = format!("{from:?} to {to:?} mechanical={mechanical}");
        assert_ne!(
            entered,
            Lane::CodexAstra,
            "{case}: entered the top Codex rung"
        );
        assert!(
            lane::ladder(to).contains(&entered),
            "{case}: {entered:?} is not on the target ladder"
        );
    }
}

#[test]
fn the_lane_table_has_a_row_for_every_lane() {
    assert_eq!(Lane::ALL.len(), 10, "lane count");
    for each in Lane::ALL {
        assert_one_row(each);
        assert_moves(each, false);
        assert_moves(each, true);
    }
}

#[test]
fn a_written_token_is_admitted_and_its_prompt_head_is_exact() {
    let tmp = TempDir::new().expect("temp dir");
    let brief = "doc/plans/briefs/sample/w1.md";
    let head = token::prompt_head(STAGE, "w1", 2, brief);
    assert_eq!(
        head,
        "Unit w1, attempt 2, stage queue-skeleton. Your brief: doc/plans/briefs/sample/w1.md. Read it in full before anything else.",
        "prompt head of w1 attempt 2"
    );

    let written = claim("w1", 2, head);
    token::write(tmp.path(), STAGE, &written).expect("write token");

    assert_eq!(
        token::admitted(tmp.path(), STAGE).expect("read admitted"),
        vec![written],
        "admitted tokens after one write"
    );
    let claimed = token::claimed(tmp.path(), STAGE).expect("read claimed");
    assert!(claimed.is_empty(), "claimed after one write: {claimed:?}");
}
