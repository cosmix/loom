use super::*;
use crate::models::dispute::CriterionField;
use crate::relay::RequestKind;
use crate::stage_service::StageRequest;
use std::io::Write;
use tempfile::NamedTempFile;

#[test]
fn truncate_failure_output_at_4kb() {
    // 10KB of ASCII — easy byte/char correspondence.
    let mut file = NamedTempFile::new().unwrap();
    let big = "a".repeat(10_000);
    file.write_all(big.as_bytes()).unwrap();
    let truncated = load_and_truncate_failure_output(file.path()).unwrap();
    assert!(truncated.len() <= 4096, "got {} bytes", truncated.len());
    assert!(truncated.is_char_boundary(truncated.len()));
}

#[test]
fn truncate_failure_output_handles_multibyte_chars() {
    // Construct content that would split a multibyte char if naively sliced.
    // '🌀' is 4 bytes UTF-8; many copies push past 4KB exactly between bytes.
    let mut s = String::new();
    while s.len() < 5_000 {
        s.push('🌀');
    }
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(s.as_bytes()).unwrap();
    let truncated = load_and_truncate_failure_output(file.path()).unwrap();
    assert!(truncated.len() <= 4096);
    // Must still be valid UTF-8 ending on a char boundary.
    assert!(truncated.is_char_boundary(truncated.len()));
}

#[test]
fn truncate_failure_output_passthrough_under_limit() {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(b"hello world").unwrap();
    let truncated = load_and_truncate_failure_output(file.path()).unwrap();
    assert_eq!(truncated, "hello world");
}

#[test]
fn truncate_failure_output_from_a_large_file() {
    let file = NamedTempFile::new().unwrap();
    file.as_file().set_len(5 * 1024 * 1024).unwrap();
    let truncated = load_and_truncate_failure_output(file.path()).unwrap();
    assert_eq!(truncated.len(), FAILURE_OUTPUT_MAX_BYTES);
}

#[test]
fn truncate_failure_output_with_an_incomplete_character_at_the_read_limit() {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(&vec![b'x'; FAILURE_OUTPUT_MAX_BYTES + 3])
        .unwrap();
    file.write_all("€".as_bytes()).unwrap();
    let truncated = load_and_truncate_failure_output(file.path()).unwrap();
    assert_eq!(truncated, "x".repeat(FAILURE_OUTPUT_MAX_BYTES));
}

#[test]
fn failure_output_refuses_a_symlink() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("log");
    let link = directory.path().join("link");
    std::fs::write(&target, "log output").unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();

    let error = load_and_truncate_failure_output(&link).unwrap_err();
    assert!(error
        .to_string()
        .contains("Failed to read failure_output file"));
}

#[test]
fn failure_output_refuses_a_fifo_without_blocking() {
    let directory = tempfile::tempdir().unwrap();
    let fifo = directory.path().join("fifo");
    nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::S_IRWXU).unwrap();

    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(load_and_truncate_failure_output(&fifo));
    });
    let error = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("read blocked on FIFO")
        .unwrap_err();
    assert!(error
        .to_string()
        .contains("Failed to read failure_output file"));
}

#[derive(Default)]
struct VecSink {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl RelaySink for VecSink {
    fn stdout(&mut self) -> &mut dyn Write {
        &mut self.stdout
    }
    fn stderr(&mut self) -> &mut dyn Write {
        &mut self.stderr
    }
}

/// The `.req` tickets in a scratch directory; the verdict-wait round file
/// the filing also records there is not a ticket.
fn ticket_files(scratch_dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(scratch_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "req"))
        .collect()
}

#[test]
fn relay_mode_writes_exactly_one_ticket_with_truncated_failure_output() {
    use crate::{models::session::SessionType, relay::emit::test_support::context_for};
    use std::fs;

    let fixture = context_for(SessionType::Stage);
    let mut sink = VecSink::default();

    dispute_criteria_with_mode(
        {
            let target = CriterionTarget::own(CriterionField::Acceptance, vec![0]);
            Dispute::criterion("stage-a".into(), target, "flaky".into(), None, None)
        },
        RelayMode::Relay(fixture.context.clone()),
        &fixture.cwd,
        &mut sink,
    )
    .unwrap();

    let tickets = ticket_files(&fixture.context.scratch_dir);
    assert_eq!(tickets.len(), 1);
    let bytes = fs::read(&tickets[0]).unwrap();
    let ticket = crate::relay::Ticket::decode(&bytes).unwrap();
    assert_eq!(ticket.kind, RequestKind::Dispute);
    let decoded: StageRequest = serde_json::from_value(ticket.payload).unwrap();
    assert_eq!(
        decoded,
        StageRequest::Dispute {
            field: CriterionField::Acceptance,
            criterion_indices: vec![0],
            owner_stage: None,
            more_owners: Vec::new(),
            reason: "flaky".to_string(),
            evidence_commit: None,
            failure_output: None,
        }
    );

    let line = crate::relay::RelayLine::parse(
        std::str::from_utf8(&sink.stdout)
            .unwrap()
            .lines()
            .next_back()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(line.sha256, crate::utils::sha256_hex(&bytes));
}

#[test]
fn an_adjudication_session_is_refused_before_any_ticket_is_written() {
    use crate::models::session::SessionType;
    use crate::relay::emit::test_support::context_for;
    use std::fs;

    let fixture = context_for(SessionType::Adjudication);
    let mut sink = VecSink::default();

    let error = dispute_criteria_with_mode(
        Dispute::criterion(
            "stage-a".to_string(),
            CriterionTarget::own(CriterionField::Acceptance, vec![0]),
            "flaky".to_string(),
            None,
            None,
        ),
        RelayMode::Relay(fixture.context.clone()),
        &fixture.cwd,
        &mut sink,
    )
    .unwrap_err();

    assert!(error.to_string().contains("may not relay"));
    assert_eq!(
        fs::read_dir(&fixture.context.scratch_dir).unwrap().count(),
        0
    );
}
#[test]
fn relay_mode_dispute_carries_its_field_and_owner_stage() {
    use crate::models::session::SessionType;
    use crate::relay::emit::test_support::context_for;
    use std::fs;

    let fixture = context_for(SessionType::Stage);
    let mut sink = VecSink::default();

    dispute_criteria_with_mode(
        Dispute::criterion(
            "stage-a".to_string(),
            CriterionTarget {
                field: CriterionField::Wiring,
                criterion_indices: vec![1],
                owner_stage: Some("up".to_string()),
                more_owners: Vec::new(),
            },
            "wrong check".to_string(),
            None,
            None,
        ),
        RelayMode::Relay(fixture.context.clone()),
        &fixture.cwd,
        &mut sink,
    )
    .unwrap();

    let ticket_path = ticket_files(&fixture.context.scratch_dir).remove(0);
    let ticket = crate::relay::Ticket::decode(&fs::read(ticket_path).unwrap()).unwrap();
    assert_eq!(ticket.payload["field"], "wiring");
    assert_eq!(ticket.payload["criterion_indices"], serde_json::json!([1]));
    assert_eq!(ticket.payload["owner_stage"], "up");
}

/// A session that filed keeps running and waits for the verdict.
#[test]
fn relay_mode_dispute_sends_the_session_to_the_verdict_wait() {
    use crate::models::session::SessionType;
    use crate::relay::emit::test_support::context_for;

    let fixture = context_for(SessionType::Stage);
    let mut sink = VecSink::default();

    dispute_criteria_with_mode(
        Dispute::criterion(
            "stage-a".to_string(),
            CriterionTarget::own(CriterionField::Acceptance, vec![0]),
            "wrong check".to_string(),
            None,
            None,
        ),
        RelayMode::Relay(fixture.context.clone()),
        &fixture.cwd,
        &mut sink,
    )
    .unwrap();

    let stderr_text = String::from_utf8(sink.stderr).unwrap();
    assert!(!stderr_text.contains("End your turn"), "{stderr_text}");
    let notice = stderr_text
        .find("PENDING RELAY")
        .expect("the relay notice comes first");
    let wait = stderr_text
        .find("loom stage verdict stage-a --wait 540")
        .expect("names the verdict wait");
    assert!(notice < wait, "{stderr_text}");
    assert!(stderr_text.contains("loom request status"), "{stderr_text}");
    assert!(
        !stderr_text.contains("is now in NeedsAdjudication"),
        "nothing is filed yet: {stderr_text}"
    );
}

fn contract_dispute() -> Dispute {
    let kind = crate::models::dispute::DisputeKind::Contract {
        contract_ids: vec!["rejects-x".to_string()],
        replacements: Vec::new(),
    };
    Dispute::of_kind("stage-a".to_string(), kind, "wrong error".to_string(), None)
}

#[test]
fn a_file_dispute_relays_one_ticket_under_its_own_kind() {
    use crate::models::session::SessionType;
    use crate::relay::emit::test_support::context_for;
    use std::fs;

    let fixture = context_for(SessionType::Stage);
    let mut sink = VecSink::default();
    let relay = RelayMode::Relay(fixture.context.clone());

    send(contract_dispute(), relay, &fixture.cwd, &mut sink).unwrap();

    let tickets = ticket_files(&fixture.context.scratch_dir);
    assert_eq!(tickets.len(), 1);
    let ticket = crate::relay::Ticket::decode(&fs::read(&tickets[0]).unwrap()).unwrap();
    assert_eq!(ticket.kind, RequestKind::FileDispute);
    let decoded: StageRequest = serde_json::from_value(ticket.payload).unwrap();
    assert!(
        matches!(decoded, StageRequest::FileDispute { ref reason, .. } if reason == "wrong error"),
        "{decoded:?}"
    );
}

/// A knowledge session may relay a criterion dispute but not a plan v2 one.
#[test]
fn a_knowledge_session_may_not_relay_a_file_dispute() {
    use crate::models::session::SessionType;
    use crate::relay::emit::test_support::context_for;
    use std::fs;

    let fixture = context_for(SessionType::Knowledge);
    let mut sink = VecSink::default();
    let relay = RelayMode::Relay(fixture.context.clone());

    let error = send(contract_dispute(), relay, &fixture.cwd, &mut sink).unwrap_err();

    assert!(error.to_string().contains("may not relay"), "{error}");
    assert_eq!(
        fs::read_dir(&fixture.context.scratch_dir).unwrap().count(),
        0
    );
}
