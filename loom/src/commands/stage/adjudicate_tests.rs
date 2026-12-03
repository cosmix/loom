use super::*;
use crate::fs::safe_read::OverLimit;
use crate::relay::Ticket;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;

#[derive(Default)]
struct BufferSink {
    out: Vec<u8>,
    err: Vec<u8>,
}

impl RelaySink for BufferSink {
    fn stdout(&mut self) -> &mut dyn Write {
        &mut self.out
    }
    fn stderr(&mut self) -> &mut dyn Write {
        &mut self.err
    }
}

struct Judge {
    _tmp: tempfile::TempDir,
    project: PathBuf,
    context: RelayContext,
}

fn judge(session_type: &str) -> Judge {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("project");
    std::fs::create_dir_all(project.join(".loom").join("work")).unwrap();
    let scratch = tmp.path().join("scratch").join("session-judge");
    std::fs::create_dir_all(&scratch).unwrap();
    std::fs::set_permissions(&scratch, std::fs::Permissions::from_mode(0o700)).unwrap();
    let context = RelayContext {
        session_id: "session-judge".to_string(),
        scratch_dir: scratch,
        stage_id: Some("s1".to_string()),
        session_type: Some(session_type.to_string()),
        worktree_path: None,
        work_dir: Some(project.join(".loom").join("work")),
    };
    Judge {
        _tmp: tmp,
        project,
        context,
    }
}

fn uid() -> u32 {
    // SAFETY: `getuid` has no preconditions and cannot fail.
    unsafe { libc::getuid() }
}

fn write_draft(judge: &Judge, body: &str) -> PathBuf {
    let draft = scratch_verdict_draft(&judge.context.scratch_dir, 1);
    std::fs::write(&draft, body).unwrap();
    draft
}

fn tickets(judge: &Judge) -> Vec<Ticket> {
    std::fs::read_dir(&judge.context.scratch_dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "req"))
        .map(|path| Ticket::decode(&std::fs::read(path).unwrap()).unwrap())
        .collect()
}

const REJECT: &str = r#"{"verdict":"reject","reasoning":"right","citations":[{"file":"a","excerpt":"b","claim":"c"}]}"#;

#[test]
fn relay_mode_relays_the_scratch_draft_as_a_verdict_ticket() {
    let judge = judge("adjudication");
    let draft = write_draft(&judge, REJECT);
    let mut sink = BufferSink::default();

    relay_verdict(
        &judge.context,
        "s1",
        1,
        &draft,
        &judge.project,
        uid(),
        &mut sink,
    )
    .unwrap();

    let tickets = tickets(&judge);
    assert_eq!(tickets.len(), 1);
    assert_eq!(tickets[0].kind, RequestKind::Verdict);
    let request: VerdictRequest = serde_json::from_value(tickets[0].payload.clone()).unwrap();
    assert_eq!(
        request,
        VerdictRequest {
            dispute_id: 1,
            verdict: REJECT.to_string()
        }
    );
    let stdout = String::from_utf8(sink.out).unwrap();
    assert!(stdout
        .lines()
        .last()
        .unwrap()
        .starts_with("LOOM_RELAY_V1 kind=verdict "));
    assert!(!judge.project.join(".loom/work/disputes").exists());
}

#[test]
fn relay_mode_refuses_a_verdict_file_outside_the_scratch_directory() {
    let judge = judge("adjudication");
    write_draft(&judge, REJECT);
    let elsewhere = judge.project.join("verdict.json");
    std::fs::write(&elsewhere, REJECT).unwrap();

    let err = relay_verdict(
        &judge.context,
        "s1",
        1,
        &elsewhere,
        &judge.project,
        uid(),
        &mut BufferSink::default(),
    )
    .unwrap_err();

    assert!(format!("{err:#}").contains("verdict draft is"));
    assert!(tickets(&judge).is_empty());
}

#[test]
fn relay_mode_refuses_a_symlinked_draft_without_writing_a_ticket() {
    let judge = judge("adjudication");
    let target = judge.project.join("valid.json");
    std::fs::write(&target, REJECT).unwrap();
    let draft = scratch_verdict_draft(&judge.context.scratch_dir, 1);
    std::os::unix::fs::symlink(&target, &draft).unwrap();

    let error = relay_verdict(
        &judge.context,
        "s1",
        1,
        &draft,
        &judge.project,
        uid(),
        &mut BufferSink::default(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("Failed to read verdict file"));
    assert!(tickets(&judge).is_empty());
}

#[test]
fn relay_mode_refuses_an_oversized_draft_without_writing_a_ticket() {
    let judge = judge("adjudication");
    let mut body = REJECT.as_bytes().to_vec();
    body.resize(MAX_LOG_BYTES + 1, b' ');
    let draft = scratch_verdict_draft(&judge.context.scratch_dir, 1);
    std::fs::write(&draft, body).unwrap();

    let error = relay_verdict(
        &judge.context,
        "s1",
        1,
        &draft,
        &judge.project,
        uid(),
        &mut BufferSink::default(),
    )
    .unwrap_err();
    assert!(error.downcast_ref::<OverLimit>().is_some(), "{error:#}");
    assert!(tickets(&judge).is_empty());
}

#[test]
fn relay_mode_refuses_a_session_kind_that_may_not_relay_a_verdict() {
    let judge = judge("knowledge");
    let draft = write_draft(&judge, REJECT);

    let err = relay_verdict(
        &judge.context,
        "s1",
        1,
        &draft,
        &judge.project,
        uid(),
        &mut BufferSink::default(),
    )
    .unwrap_err();

    assert!(format!("{err:#}").contains("may not relay"));
    assert!(tickets(&judge).is_empty());
}

#[test]
fn a_degenerate_verdict_is_relayed_with_an_escalation_notice() {
    let judge = judge("adjudication");
    let draft = write_draft(
        &judge,
        r#"{"verdict":"needs-more-evidence","questions":[]}"#,
    );
    let mut sink = BufferSink::default();

    relay_verdict(
        &judge.context,
        "s1",
        1,
        &draft,
        &judge.project,
        uid(),
        &mut sink,
    )
    .unwrap();

    assert_eq!(tickets(&judge).len(), 1);
    let notice = String::from_utf8(sink.err).unwrap();
    assert!(notice.contains("NeedsHumanReview"), "{notice}");
    assert!(
        notice.contains("a freeze-refusal dispute refuses it"),
        "{notice}"
    );
    assert!(
        notice.contains("needs-more-evidence verdict") && notice.contains("one question"),
        "{notice}"
    );
}

#[test]
fn a_reject_without_grounding_is_not_told_to_write_a_question() {
    let judge = judge("adjudication");
    let draft = write_draft(&judge, r#"{"verdict":"reject"}"#);
    let mut sink = BufferSink::default();

    relay_verdict(
        &judge.context,
        "s1",
        1,
        &draft,
        &judge.project,
        uid(),
        &mut sink,
    )
    .unwrap();

    assert_eq!(tickets(&judge).len(), 1);
    let stderr = String::from_utf8(sink.err).unwrap();
    assert!(
        !stderr.contains("cannot be acted on as written"),
        "{stderr}"
    );
}
