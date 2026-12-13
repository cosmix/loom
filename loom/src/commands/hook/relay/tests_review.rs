//! A relayed check or completion records, before its request is written, the
//! review round of a reviewer whose `SubagentStop` was dropped: the session
//! that asked cannot write the round store, and this helper can.

use super::*;
use crate::commands::hook::review_harvest::HarvestInput;
use crate::commands::hook::review_start;
use crate::fs::stage_store::create_stage;
use crate::models::stage::{Stage, StageStatus};
use crate::verify::contracts::test_support::contract_worktree;
use crate::verify::review::gate::REVIEWER_AGENT_TYPE;
use crate::verify::review::store::load_rounds;

const PARENT: &str = "parent-session";
const AGENT: &str = "a1b2c3";
const CALL: &str = "toolu_1";
const REVIEW: &str = "No finding.\n\n```loom-review\n\
    {\"findings\":[],\"suggestions\":[],\"resolved\":[],\"unresolved\":[]}\n```\n";

/// A v2 stage with a worktree, its Running session, and a reviewer that handed
/// back with no stop record.
struct Reviewed {
    _temp: TempDir,
    project: PathBuf,
    work_dir: PathBuf,
    env: RelayEnv,
}

impl Reviewed {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let project = root.join("project");
        contract_worktree(&project, STAGE);
        let work_dir = project.join(".loom").join("work");
        std::fs::create_dir_all(work_dir.join("sessions")).unwrap();
        let mut session = Session::new();
        session.assign_to_stage(STAGE.to_string());
        session.status = SessionStatus::Running;
        save_session(&session, &work_dir).unwrap();
        write_test_pid_identity(&work_dir, &session, std::process::id()).unwrap();
        let stage = Stage {
            id: STAGE.to_string(),
            name: STAGE.to_string(),
            worktree: Some(STAGE.to_string()),
            status: StageStatus::Executing,
            session: Some(session.id.clone()),
            plan_version: 2,
            ..Stage::default()
        };
        create_stage(&stage, &work_dir).unwrap();
        hand_back(&root, &work_dir, &session.id);
        let env = env_for(&root, &session.id);
        Reviewed {
            _temp: temp,
            project,
            work_dir,
            env,
        }
    }

    fn relay(&self, stdout: &str, allowed: &[RequestKind]) -> String {
        let payload = bash_payload(stdout, None);
        relay_payload(&payload, &self.env, &self.work_dir, allowed).unwrap()
    }

    fn rounds(&self) -> usize {
        load_rounds(&self.work_dir, STAGE).unwrap().len()
    }
}

/// The reviewer's start evidence, its handback transcript and its start row.
fn hand_back(root: &Path, work_dir: &Path, loom_session_id: &str) {
    let transcript = root
        .join("claude")
        .join(PARENT)
        .join("subagents")
        .join(format!("agent-{AGENT}.jsonl"));
    let input = HarvestInput {
        stage_id: STAGE.to_string(),
        session_id: PARENT.to_string(),
        agent_id: AGENT.to_string(),
        transcript_path: transcript.clone(),
    };
    review_start::capture(work_dir, &input.invocation()).unwrap();
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use",
        "id": "toolu_review", "name": "SubagentHandback", "input": {"message": REVIEW}}]}});
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result",
        "tool_use_id": "toolu_review", "content": "delivered"}]}});
    std::fs::create_dir_all(transcript.parent().unwrap()).unwrap();
    std::fs::write(&transcript, format!("{call}\n{result}\n")).unwrap();
    let row = json!({"agent_id": AGENT, "agent_type": REVIEWER_AGENT_TYPE, "stage_id": STAGE,
        "parent_session_id": PARENT, "loom_session_id": loom_session_id,
        "ts": Utc::now().to_rfc3339(), "worker_transcript_path": transcript});
    let ledger = work_dir.join("subagents").join(STAGE);
    std::fs::create_dir_all(&ledger).unwrap();
    std::fs::write(ledger.join("starts.jsonl"), format!("{row}\n")).unwrap();
}

#[test]
fn a_relayed_completion_records_the_handed_back_round_once() {
    let fx = Reviewed::new();
    let marker = admission::marker_path(&fx.env.scratch_dir, CALL).unwrap();
    std::fs::write(marker, b"").unwrap();
    let (line, _) = write_ticket(&fx.env.scratch_dir, RequestKind::Complete);
    assert_eq!(fx.rounds(), 0);

    let reply = fx.relay(&line.format(), &[RequestKind::Complete]);

    assert!(reply.contains("received complete"), "{reply}");
    assert_eq!(fx.rounds(), 1);
}

#[test]
fn a_relayed_check_records_the_handed_back_round_once() {
    let fx = Reviewed::new();
    let (first, _) = write_ticket(&fx.env.scratch_dir, RequestKind::Check);
    fx.relay(&first.format(), &[RequestKind::Check]);
    let (second, _) = write_ticket(&fx.env.scratch_dir, RequestKind::Check);
    fx.relay(&second.format(), &[RequestKind::Check]);

    assert_eq!(fx.rounds(), 1);
}

#[test]
fn a_check_recovered_without_its_line_records_the_round() {
    let fx = Reviewed::new();
    write_ticket(&fx.env.scratch_dir, RequestKind::Check);

    let reply = fx.relay("output cut off", &[RequestKind::Check]);

    assert!(reply.contains("recovered"), "{reply}");
    assert_eq!(fx.rounds(), 1);
}

/// The helper runs under a time limit, so the slow part runs after the request
/// is on disk.
#[test]
fn a_relayed_entry_is_written_before_the_sweep() {
    let fx = Reviewed::new();
    let (line, _) = write_ticket(&fx.env.scratch_dir, RequestKind::Check);

    fx.relay(&line.format(), &[RequestKind::Check]);

    let inbox = fx.work_dir.join("inbox").join(&fx.env.session_id);
    let stored = std::fs::read(inbox.join(format!("{}.json", line.id))).unwrap();
    let entry = InboxEntry::decode(&stored).unwrap();
    let round = load_rounds(&fx.work_dir, STAGE).unwrap().remove(0);
    assert!(
        round.harvested_at >= entry.relayed_at,
        "the sweep ran before the entry was written"
    );
}

#[test]
fn a_relayed_entry_is_written_when_the_sweep_fails() {
    let fx = Reviewed::new();
    std::fs::remove_dir_all(fx.project.join(".worktrees").join(STAGE)).unwrap();
    let (line, _) = write_ticket(&fx.env.scratch_dir, RequestKind::Check);

    let reply = fx.relay(&line.format(), &[RequestKind::Check]);

    assert!(reply.contains("received check"), "{reply}");
    assert_eq!(fx.rounds(), 0);
}

#[test]
fn a_relayed_memory_note_records_no_round() {
    let fx = Reviewed::new();
    let (line, _) = write_ticket(&fx.env.scratch_dir, RequestKind::Memory);

    fx.relay(&line.format(), &[RequestKind::Memory, RequestKind::Check]);

    assert_eq!(fx.rounds(), 0);
}
