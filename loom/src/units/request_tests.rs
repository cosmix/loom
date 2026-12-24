use std::fs;

use chrono::Duration;
use tempfile::TempDir;

use super::*;
use crate::models::stage::units::UnitSpec;
use crate::units::decide::fill::entry_for;
use crate::units::queue::{AttemptEnd, AttemptRecord, StartRefusal, UnitQueue, Worker};
use crate::utils::sha256_hex;

const STAGE: &str = "parser";
const UNIT: &str = "fix-parser";
const BRIEF: &[u8] = b"Fix the parser.\n";

struct Fixture {
    _temp: TempDir,
    work: PathBuf,
    stage: Stage,
    request: FixRequest,
}

impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let repo = temp.path().canonicalize().unwrap().join("repo");
        let work = repo.join(".loom/work");
        let worktree = repo.join(".worktrees").join(STAGE);
        fs::create_dir_all(&work).unwrap();
        fs::create_dir_all(&worktree).unwrap();
        let brief_path = worktree.join("brief.md");
        fs::write(&brief_path, BRIEF).unwrap();
        Self {
            _temp: temp,
            work,
            stage: Stage {
                id: STAGE.into(),
                worktree: Some(STAGE.into()),
                ..Stage::default()
            },
            request: FixRequest {
                unit_id: UNIT.into(),
                brief_path,
                brief_sha256: sha256_hex(BRIEF),
                mechanical: false,
                check: vec!["cargo test parser".into()],
            },
        }
    }

    fn seed(&self, entries: Vec<QueueEntry>, drained: bool) {
        queue::update(&self.work, STAGE, |queue| {
            queue.units = entries;
            queue.unscoped_review_queued = drained;
            queue.drained_at = drained.then(Utc::now);
            Ok(())
        })
        .unwrap();
    }

    fn call(&self) -> Result<String, String> {
        request_unit(&self.work, &self.stage, "session-lead", &self.request)
    }

    fn saved_queue(&self) -> UnitQueue {
        queue::load(&self.work, STAGE).unwrap().unwrap()
    }

    fn queue_dir(&self) -> PathBuf {
        queue::stage_dir(&self.work, STAGE).unwrap()
    }

    fn refused(&self) -> String {
        let queue_path = self.queue_dir().join("queue.json");
        let before = fs::read(&queue_path).unwrap();
        let error = self.call().unwrap_err();
        assert_eq!(fs::read(queue_path).unwrap(), before);
        assert!(!self.queue_dir().join("attempts").exists());
        error
    }
}

fn existing_entry() -> QueueEntry {
    entry_for(
        &UnitSpec {
            id: UNIT.into(),
            owns: vec!["src/parser.rs".into()],
            creates: Vec::new(),
            changes: Vec::new(),
            brief: "original.md".into(),
            after: vec!["setup".into()],
            lane: Lane::CodexSol,
            effort: None,
            facts: Default::default(),
            check: vec![AcceptanceCriterion::Simple("cargo test old".into())],
            why: String::new(),
        },
        &Default::default(),
    )
}

#[test]
fn a_fix_request_queues_a_fix_entry_on_claude() {
    for (mechanical, lane, agent) in [
        (false, Lane::Sonnet, "loom-software-engineer"),
        (true, Lane::Haiku, "loom-software-developer"),
    ] {
        let mut fixture = Fixture::new();
        fixture.seed(Vec::new(), false);
        fixture.request.mechanical = mechanical;

        assert_eq!(fixture.call().unwrap(), UNIT);
        let queue = fixture.saved_queue();
        let entry = &queue.units[0];
        assert_eq!(entry.kind, UnitKind::Fix);
        assert_eq!(entry.lane, lane);
        assert_eq!(entry.agent_type.as_deref(), Some(agent));
        assert_eq!(entry.mechanical, mechanical);
        assert_eq!(entry.attempt, 1);
        assert_eq!(entry.state, UnitState::Waiting);
        assert_eq!(entry.brief, entry.plan_brief);
        assert!(Path::new(&entry.brief).starts_with(fixture.queue_dir()));
        assert_eq!(fs::read(&entry.brief).unwrap(), BRIEF);
        assert_eq!(
            entry.check,
            [AcceptanceCriterion::Simple("cargo test parser".into())]
        );
        assert!(entry.owns.is_empty());
        assert!(entry.after.is_empty());
        assert!(entry.refused.is_none());
    }
}

#[test]
fn a_request_naming_an_exhausted_unit_takes_it_over() {
    for verdict in [Verdict::Exhausted, Verdict::Undecided] {
        let fixture = Fixture::new();
        let mut old = existing_entry();
        let now = Utc::now();
        old.state = UnitState::Ended;
        old.verdict = Some(verdict);
        old.attempt = 3;
        old.same_rung_requeues = 2;
        old.started_at = Some(now);
        old.ready_since = Some(now);
        old.worker = Some(Worker::Native {
            invocation_id: "native-id".into(),
        });
        old.attempts.push(AttemptRecord {
            attempt: 2,
            lane: "codex sol".into(),
            started_at: Some(now),
            ended_at: now,
            end: AttemptEnd::OwnFailure,
            evidence: None,
        });
        fixture.seed(vec![old.clone()], false);

        fixture.call().unwrap();
        let queue = fixture.saved_queue();
        assert_eq!(queue.units.len(), 1);
        let entry = &queue.units[0];
        assert_eq!(
            (entry.kind, entry.state, entry.lane),
            (UnitKind::Fix, UnitState::Waiting, Lane::Sonnet)
        );
        assert_eq!(entry.attempt, 4);
        assert_eq!(entry.same_rung_requeues, 0);
        assert_eq!(entry.owns, old.owns);
        assert_eq!(entry.after, old.after);
        assert_eq!(entry.attempts, old.attempts);
        assert_eq!(entry.plan_brief, entry.brief);
        assert_eq!(fs::read(&entry.plan_brief).unwrap(), BRIEF);
        assert_eq!(
            entry.check,
            [AcceptanceCriterion::Simple("cargo test parser".into())]
        );
        assert!(entry.verdict.is_none());
        assert!(entry.worker.is_none());
        assert!(entry.started_at.is_none());
        assert!(entry.ready_since.is_none());
    }
}

#[test]
fn a_unit_whose_start_keeps_being_refused_is_taken_over() {
    for secs in [10, 61] {
        let fixture = Fixture::new();
        let mut old = existing_entry();
        old.refused = Some(StartRefusal {
            since: Utc::now() - Duration::seconds(secs),
            text: "cannot start".into(),
        });
        fixture.seed(vec![old], false);

        if secs == 10 {
            assert!(fixture.refused().contains("is already queued"));
        } else {
            fixture.call().unwrap();
            let queue = fixture.saved_queue();
            assert_eq!(queue.units[0].kind, UnitKind::Fix);
            assert_eq!(queue.units[0].attempt, 2);
            assert!(queue.units[0].refused.is_none());
        }
    }
}

#[test]
fn a_request_naming_a_review_is_refused() {
    for state in [UnitState::Waiting, UnitState::Ended] {
        let fixture = Fixture::new();
        let mut old = existing_entry();
        old.kind = UnitKind::Review;
        old.state = state;
        old.verdict = (state == UnitState::Ended).then_some(Verdict::Passed);
        fixture.seed(vec![old], false);

        assert!(fixture.refused().contains("'fix-parser' is a review"));
    }
}

#[test]
fn a_request_after_the_drain_clears_drained_at() {
    let fixture = Fixture::new();
    fixture.seed(Vec::new(), true);
    assert!(fixture.saved_queue().drained_at.is_some());

    fixture.call().unwrap();
    let queue = fixture.saved_queue();
    assert!(queue.drained_at.is_none());
    assert!(queue.unscoped_review_queued);
}

#[test]
fn a_request_naming_any_other_unit_is_refused() {
    for (state, verdict) in [
        (UnitState::Waiting, None),
        (UnitState::Admitted, None),
        (UnitState::Started, None),
        (UnitState::Ended, Some(Verdict::Passed)),
        (UnitState::Ended, Some(Verdict::Unconfirmed)),
    ] {
        let fixture = Fixture::new();
        let mut old = existing_entry();
        old.state = state;
        old.verdict = verdict;
        fixture.seed(vec![old], false);

        assert!(fixture.refused().contains("is already queued"));
    }
}

#[test]
fn a_stage_without_a_queue_refuses_a_fix_request() {
    let fixture = Fixture::new();

    assert!(fixture
        .call()
        .unwrap_err()
        .contains("spawn the fix worker yourself"));
    assert!(!fixture.queue_dir().exists());
}

#[test]
fn a_bad_unit_id_a_bad_check_or_a_changed_brief_is_refused() {
    let mut fixture = Fixture::new();
    fixture.seed(Vec::new(), false);
    fixture.request.unit_id = "A/b".into();
    assert!(fixture.refused().contains("must match"));
    fixture.request.unit_id = UNIT.into();

    fixture.request.check = vec!["cargo test".into(); MAX_FIX_CHECKS + 1];
    assert!(fixture.refused().contains("at most 8 --check"));
    fixture.request.check.clear();

    fs::write(&fixture.request.brief_path, b"changed").unwrap();
    assert!(fixture.refused().contains("brief_sha256 does not match"));
}
