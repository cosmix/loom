//! Tests for the recorded filing round.
use super::filings::*;
use super::refusals::*;
use super::round::Round;

#[test]
fn record_filing_keeps_one_entry_per_id_and_at_most_sixteen() {
    let dir = tempfile::tempdir().unwrap();
    for _ in 0..16 {
        let id = crate::relay::new_request_id();
        record_filing(dir.path(), "s1", "session-1", &id, "one").unwrap();
        record_filing(dir.path(), "s1", "session-1", &id, "two").unwrap();
    }
    let round = Round::load_or_new(dir.path(), "s1", "session-1").unwrap();
    assert_eq!(round.filings().len(), 16);
    assert!(record_filing(
        dir.path(),
        "s1",
        "session-1",
        &crate::relay::new_request_id(),
        "x"
    )
    .is_err());
}

#[test]
fn the_refusal_text_ends_with_the_first_commands_in_order() {
    let refused = vec![
        RecordedRefusal {
            id: "123456789".into(),
            reason: "bad\u{1b}".into(),
            command: "loom one".into(),
        },
        RecordedRefusal {
            id: "abcdefghi".into(),
            reason: "other".into(),
            command: "loom two".into(),
        },
    ];
    assert!(refused_filings("s1", &refused).ends_with("loom one\nloom two"));
    assert!(!refusal_section(&refused).contains('\u{1b}'));
    assert!(refusal_section(&[]).is_empty());
}

#[test]
fn a_version_one_round_file_loads_empty() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("verdict-wait-round.json"),
        r#"{"v":1,"stage_id":"s1","session_id":"session-1","disputes":[1]}"#,
    )
    .unwrap();
    let round = Round::load_or_new(dir.path(), "s1", "session-1").unwrap();
    assert!(round.is_empty());
    assert!(round.filings().is_empty());
}

#[test]
fn has_filing_in_flight_reads_without_settling() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = dir.path().join("scratch");
    std::fs::create_dir(&scratch).unwrap();
    assert!(!has_filing_in_flight(
        dir.path(),
        &scratch,
        "s1",
        "session-1"
    ));
    let id = crate::relay::new_request_id();
    record_filing(&scratch, "s1", "session-1", &id, "loom file").unwrap();
    let inbox = dir.path().join("inbox/session-1");
    std::fs::create_dir_all(&inbox).unwrap();
    std::fs::write(inbox.join(format!("{id}.json")), b"{}").unwrap();
    let path = scratch.join("verdict-wait-round.json");
    let before = std::fs::read(&path).unwrap();
    assert!(has_filing_in_flight(
        dir.path(),
        &scratch,
        "s1",
        "session-1"
    ));
    assert_eq!(before, std::fs::read(path).unwrap());
}

/// A work and a scratch directory, and a request waiting in them.
fn dirs() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let (work, scratch) = (dir.path().join("work"), dir.path().join("scratch"));
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&scratch).unwrap();
    (dir, work, scratch)
}

fn check_of(work: &std::path::Path, scratch: &std::path::Path) -> (FilingCheck, Round) {
    let request = super::WaitRequest {
        work_dir: work,
        scratch_dir: scratch,
        stage_id: "s1",
        session_id: "session-1",
        timeout: std::time::Duration::from_secs(1),
    };
    let mut round = Round::load_or_new(scratch, "s1", "session-1").unwrap();
    let stage = crate::models::stage::Stage::default();
    (check_filings(&request, &mut round, &stage).unwrap(), round)
}

#[test]
fn a_refused_recording_leaves_the_round_with_its_reason() {
    use crate::fs::inbox::{append_ledger, LedgerOutcome, LedgerRecord};
    let (_dir, work, scratch) = dirs();
    let id = crate::relay::new_request_id();
    let command = "loom stage dispute-contract s1 --contract c1 --reason r";
    record_filing(&scratch, "s1", "session-1", &id, command).unwrap();
    let refused = LedgerRecord {
        id: id.clone(),
        kind: crate::relay::RequestKind::FileDispute,
        state: None,
        outcome: Some(LedgerOutcome::Refused),
        reason: Some("frozen file changed".to_string()),
        at: chrono::Utc::now(),
    };
    append_ledger(&work, "session-1", &refused).unwrap();

    let (check, round) = check_of(&work, &scratch);

    assert!(check.in_flight.is_empty());
    assert_eq!(check.refused.len(), 1);
    assert_eq!(check.refused[0].reason, "frozen file changed");
    assert_eq!(check.refused[0].command, command);
    assert!(round.filings().is_empty());
}

/// The relay hook runs after the Bash call that filed, so a chained
/// `dispute-contract && verdict` finds its own ticket not yet relayed.
#[test]
fn a_stranded_ticket_is_kept_once_then_reported_as_never_filed() {
    let (_dir, work, scratch) = dirs();
    let id = crate::relay::new_request_id();
    record_filing(&scratch, "s1", "session-1", &id, "loom file").unwrap();
    std::fs::write(scratch.join(format!("{id}.req")), b"{}").unwrap();

    let (first, round) = check_of(&work, &scratch);

    assert_eq!(first.not_relayed, vec![id.clone()]);
    assert_eq!(first.in_flight, vec![id.clone()]);
    assert!(first.refused.is_empty());
    assert!(round.filings().contains_key(&id));
    round.save().unwrap();

    let (second, round) = check_of(&work, &scratch);

    assert!(second.not_relayed.is_empty());
    assert_eq!(second.refused.len(), 1);
    assert!(second.refused[0].reason.contains("never filed"));
    assert!(round.filings().is_empty());
}

#[test]
fn a_ticket_relayed_after_the_first_call_is_in_flight_not_refused() {
    let (_dir, work, scratch) = dirs();
    let id = crate::relay::new_request_id();
    record_filing(&scratch, "s1", "session-1", &id, "loom file").unwrap();
    std::fs::write(scratch.join(format!("{id}.req")), b"{}").unwrap();
    let (_, round) = check_of(&work, &scratch);
    round.save().unwrap();
    let inbox = work.join("inbox/session-1");
    std::fs::create_dir_all(&inbox).unwrap();
    std::fs::write(inbox.join(format!("{id}.json")), b"{}").unwrap();

    let (check, round) = check_of(&work, &scratch);

    assert_eq!(check.in_flight, vec![id.clone()]);
    assert!(check.not_relayed.is_empty() && check.refused.is_empty());
    assert!(round.filings().contains_key(&id));
}

#[test]
fn an_unreadable_status_counts_as_in_flight() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = dir.path().join("scratch");
    std::fs::create_dir(&scratch).unwrap();
    let id = crate::relay::new_request_id();
    record_filing(&scratch, "s1", "session-1", &id, "loom file").unwrap();
    // The inbox root is a file, so the status cannot be read.
    let work = dir.path().join("work");
    std::fs::create_dir(&work).unwrap();
    std::fs::write(work.join("inbox"), b"not a directory").unwrap();
    assert!(crate::fs::inbox::request_status(&work, "session-1", &id).is_err());

    assert!(has_filing_in_flight(&work, &scratch, "s1", "session-1"));
}

/// The arguments of a contract filing with 40 contracts and a quoted reason.
fn long_filing() -> Vec<String> {
    let mut args: Vec<String> = ["loom", "stage", "dispute-contract", "s1", "--reason"]
        .map(String::from)
        .to_vec();
    args.push(format!("it's wrong: \"{}\"", "r".repeat(480)));
    for index in 0..40 {
        args.push("--contract".to_string());
        args.push(format!("{index:0>100}"));
    }
    args
}

/// `args` as the command line a dispute command records.
fn quoted(args: &[String]) -> String {
    format!("loom {}", shell_words::join(args.iter().skip(1)))
}

fn recorded_refusal(args: &[String]) -> String {
    let (_dir, work, scratch) = dirs();
    let id = crate::relay::new_request_id();
    let command = quoted(args);
    record_filing(&scratch, "s1", "session-1", &id, &command).unwrap();
    let (check, _round) = check_of(&work, &scratch);
    refusal_section(&check.refused)
}

#[test]
fn a_long_filing_is_printed_whole_and_parses_back() {
    let args = long_filing();

    let section = recorded_refusal(&args);

    let line = section.lines().last().unwrap().trim_start();
    assert!(line.len() > 2048, "{}", line.len());
    assert_eq!(shell_words::split(line).unwrap(), args);
}

#[test]
fn a_command_above_the_cap_is_not_printed_in_part() {
    let args = vec!["loom".to_string(), "x".repeat(40 * 1024)];

    let section = recorded_refusal(&args);

    assert!(!section.contains("xxx"), "{section}");
    assert!(
        section.contains("run the same dispute command again"),
        "{section}"
    );
}

#[test]
fn sixteen_long_filings_stay_readable() {
    let dir = tempfile::tempdir().unwrap();
    let command = quoted(&long_filing());
    for _ in 0..16 {
        let id = crate::relay::new_request_id();
        record_filing(dir.path(), "s1", "session-1", &id, &command).unwrap();
    }

    let round = Round::load_or_new(dir.path(), "s1", "session-1").unwrap();

    assert_eq!(round.filings().len(), 16);
}
