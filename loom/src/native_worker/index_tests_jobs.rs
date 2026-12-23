use super::super::model::Outcome;
use super::tests::{admit, manifest};
use super::*;
use tempfile::TempDir;

#[test]
fn stage_jobs_folds_a_terminal_unit_with_its_end_time() {
    let work = TempDir::new().unwrap();
    let events = [
        NativeEvent::ThreadStarted {
            thread_id: "thread".into(),
        },
        NativeEvent::Terminal {
            outcome: Outcome::Succeeded,
            reason: "turn completed".into(),
        },
    ];
    let dir = admit(work.path(), "unit", 1, 0, &events);
    let recorded = read_events(&dir).unwrap();
    let jobs = jobs_in(&load_stage(work.path(), "stage"));
    let expected = NativeJob {
        unit_id: "unit".into(),
        invocation_id: format!("inv-{:032x}", 1),
        model: "gpt-5.4".into(),
        effort: "high".into(),
        provider: Provider::Codex,
        phase: Phase::Terminal,
        outcome: Some(Outcome::Succeeded),
        outcome_reason: Some("turn completed".into()),
        thread_id: Some("thread".into()),
        started_at: manifest("unit", 1, 0).created_at,
        ended_at: Some(recorded[2].at),
        deadline_secs: manifest("unit", 1, 0).deadline_secs,
    };
    assert_eq!(jobs, [expected]);
}

#[test]
fn stage_jobs_lists_a_failed_unit_that_never_got_a_thread() {
    let work = TempDir::new().unwrap();
    let failed = NativeEvent::Terminal {
        outcome: Outcome::Failed,
        reason: "spawn failed".into(),
    };
    admit(work.path(), "late", 2, 20, &[failed]);
    admit(work.path(), "early", 1, 10, &[]);
    let bad = admit(work.path(), "corrupt", 3, 30, &[]);
    fs::write(bad.join("events.jsonl"), b"broken").unwrap();
    let jobs = jobs_in(&load_stage(work.path(), "stage"));
    let units: Vec<_> = jobs.iter().map(|job| job.unit_id.as_str()).collect();
    assert_eq!(units, ["early", "late"], "oldest first, corrupt skipped");
    assert_eq!(jobs[0].phase, Phase::Admitted);
    assert_eq!(jobs[0].ended_at, None);
    assert_eq!(jobs[1].outcome, Some(Outcome::Failed));
    assert_eq!(jobs[1].thread_id, None);
    assert!(jobs[1].ended_at.is_some());
}

fn usage_event(turn: &str, input: u64, thought: u64) -> NativeEvent {
    NativeEvent::Usage {
        turn_id: turn.into(),
        model: "gemini-helium".into(),
        effort: "high".into(),
        input,
        cache_read: 4,
        cache_write: 3,
        output: 7,
        thought,
        child: None,
    }
}

fn admit_as(work: &Path, provider: Provider, serial: u8, events: &[NativeEvent]) {
    let mut unit = manifest("unit", serial, 0);
    unit.provider = provider;
    let dir = crate::native_worker::store::create_invocation(work, &unit, b"brief").unwrap();
    let mut log = crate::native_worker::store::EventLog::open(&dir).unwrap();
    for event in events {
        log.append(event.clone()).unwrap();
    }
}

#[test]
fn codex_unit_yields_no_usage() {
    let work = TempDir::new().unwrap();
    admit_as(work.path(), Provider::Codex, 1, &[usage_event("p1", 1, 0)]);
    assert!(usage_in(&load_stage(work.path(), "stage")).is_empty());
}

#[test]
fn agy_unit_yields_its_usage_events_in_order() {
    let work = TempDir::new().unwrap();
    let events = [
        NativeEvent::ThreadStarted {
            thread_id: "session".into(),
        },
        usage_event("p1", 1, 2),
        usage_event("p2", 10, 0),
    ];
    admit_as(work.path(), Provider::Agy, 1, &events);
    let rows = usage_in(&load_stage(work.path(), "stage"));
    let turns: Vec<_> = rows.iter().map(|row| row.turn_id.as_str()).collect();
    assert_eq!(turns, ["p1", "p2"]);
    assert_eq!((rows[0].input, rows[0].thought), (1, 2));
    assert_eq!(rows[0].invocation_id, format!("inv-{:032x}", 1));
    assert!(rows[0].seq < rows[1].seq);
}

#[test]
fn agy_thread_is_not_a_codex_thread() {
    let work = TempDir::new().unwrap();
    let started = NativeEvent::ThreadStarted {
        thread_id: "session".into(),
    };
    admit_as(work.path(), Provider::Agy, 1, &[started]);
    assert!(threads_in(&load_stage(work.path(), "stage")).is_empty());
}

#[test]
fn unreadable_records_are_attributed_to_the_provider_their_manifest_names() {
    let work = TempDir::new().unwrap();
    for (provider, serial) in [(Provider::Agy, 1), (Provider::Codex, 2), (Provider::Agy, 3)] {
        admit_as(work.path(), provider, serial, &[]);
        let dir = crate::native_worker::store::invocation_dir(
            work.path(),
            "stage",
            &format!("inv-{serial:032x}"),
        );
        std::fs::write(dir.join("events.jsonl"), "not json\n").unwrap();
    }
    let records = load_stage(work.path(), "stage");
    assert_eq!(records.unreadable_files, 3);
    assert_eq!(records.unreadable_agy_files, 2);
}
