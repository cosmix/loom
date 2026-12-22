//! The drain against what a worker can leave in its request directory, and
//! against a daemon that stops between any two of its writes.

use std::fs;
use std::os::unix::fs::symlink;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::bail;
use chrono::Utc;
use serial_test::serial;

use super::listing::scan;
use super::*;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::{save_stage, update_stage};
use crate::git::worktree::TEST_REQUEST_DIR;
use crate::host_verify::test_jobs::publish::PUBLISHED;
use crate::host_verify::test_jobs::wire::{self, ClaimNote, RequestFile};
use crate::host_verify::test_jobs::{
    job_ids, load_record, save_job_file, save_record, save_request, tests_rel, TestRequest,
    TestResult, TestState,
};
use crate::host_verify::tests_complete_support::{git, Fixture, SESSION, STAGE};
use crate::host_verify::{new_job_id, store, JobKind, JobRecord, JobState};
use crate::models::session::SessionType;
use crate::native_worker::gate::tests::seed_active_worker;
use crate::native_worker::store::invocation_dir;
use crate::relay::new_request_id;
use crate::verify::criteria::CachePolicy;

const MINUTE: Duration = Duration::from_secs(60);

fn standard() -> Fixture {
    Fixture::new(StageType::Standard, 2)
}

fn drain_answering(fx: &Fixture, alive: SessionAlive<'_>) -> DrainReport {
    drain_request_dirs(&fx.work_dir, &fx.repo, &[STAGE.to_string()], alive)
}

fn drain(fx: &Fixture) -> DrainReport {
    drain_answering(fx, &|_| Ok(true))
}

fn request_dir(fx: &Fixture) -> PathBuf {
    let dir = fx.worktree.join(TEST_REQUEST_DIR);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn bytes_of(argv: &[&str]) -> Vec<u8> {
    let file = RequestFile {
        argv: argv.iter().map(|word| word.to_string()).collect(),
        dir: String::new(),
        timeout_secs: None,
    };
    serde_json::to_vec(&file).unwrap()
}

/// Write a valid request; returns its id and path.
fn place(fx: &Fixture) -> (String, PathBuf) {
    let id = new_request_id();
    let path = request_dir(fx).join(wire::request_name(&id));
    fs::write(&path, bytes_of(&["true"])).unwrap();
    (id, path)
}

fn age_by(path: &Path, age: Duration) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - age).unwrap();
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn jobs(fx: &Fixture) -> Vec<String> {
    job_ids(&fx.work_dir, STAGE).unwrap()
}

fn record_of(fx: &Fixture, job_id: &str) -> JobRecord {
    load_record(&fx.work_dir, STAGE, job_id).unwrap().unwrap()
}

/// The refusal lines of the stage.
fn refusals(fx: &Fixture) -> Vec<serde_json::Value> {
    let path = fx.work_dir.join(tests_rel(STAGE).unwrap());
    fs::read_to_string(path.join("refusals.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The request was answered `Refused` with `reason`, recorded and consumed,
/// and no job exists.
fn assert_refused(fx: &Fixture, id: &str, reason: &str) {
    let dir = request_dir(fx);
    let bytes = fs::read(dir.join(wire::result_name(id))).expect("an answer");
    let result: TestResult = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(result.state, TestState::Refused);
    let answer = result.reason.expect("a refusal has a reason");
    assert!(answer.contains(reason), "{answer}");
    assert!(refusals(fx).iter().any(|line| line["request_id"] == id));
    assert!(!exists(&dir.join(wire::request_name(id))), "consumed");
    assert!(jobs(fx).is_empty());
}

fn stored_job(fx: &Fixture, state: JobState, id: &str, request_id: &str) -> JobRecord {
    let record = JobRecord {
        id: id.to_string(),
        submission_order: 0,
        stage_id: STAGE.to_string(),
        session_id: String::new(),
        kind: JobKind::Test,
        head: String::new(),
        tree_digest: String::new(),
        cache: CachePolicy::default(),
        criteria: None,
        contracts: false,
        at_base: false,
        state,
        requests: vec![request_id.to_string()],
        queued_at: Utc::now(),
        started_at: None,
        finished_at: None,
        pid: None,
        detail: None,
    };
    save_record(&fx.work_dir, &record).unwrap();
    record
}

fn note_of(fx: &Fixture, id: &str) -> ClaimNote {
    let bytes = fs::read(request_dir(fx).join(wire::claimed_name(id))).expect("a claim note");
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
#[serial]
fn a_request_is_claimed_once_across_two_drains() {
    let fx = standard();
    let (id, path) = place(&fx);
    assert_eq!(drain(&fx).claimed, 1);
    let job = jobs(&fx).pop().unwrap();
    assert_eq!(record_of(&fx, &job).requests, [id.as_str()]);
    assert_eq!(note_of(&fx, &id).job_id, job);
    assert!(!exists(&path));

    assert_eq!(drain(&fx), DrainReport::default());
    assert_eq!(jobs(&fx), [job]);
}

/// Make a check of `state` requested by `request_id` the stage's current gate job.
fn current_check(fx: &Fixture, state: JobState, request_id: &str) {
    let record = JobRecord {
        id: new_job_id(),
        submission_order: 0,
        stage_id: STAGE.to_string(),
        session_id: SESSION.to_string(),
        kind: JobKind::Check,
        head: String::new(),
        tree_digest: String::new(),
        cache: CachePolicy::default(),
        criteria: None,
        contracts: false,
        at_base: false,
        state,
        requests: vec![request_id.to_string()],
        queued_at: Utc::now(),
        started_at: None,
        finished_at: None,
        pid: None,
        detail: None,
    };
    store::save_current(&fx.work_dir, &record).unwrap();
}

#[test]
#[serial]
fn requests_are_claimed_while_the_daemons_own_check_is_queued() {
    let fx = standard();
    let (_, path) = place(&fx);
    current_check(&fx, JobState::Queued, "autorun-0123");
    assert_eq!(drain(&fx).claimed, 1, "a request left unclaimed expires");
    assert!(!exists(&path));
    assert_eq!(jobs(&fx).len(), 1);
}

#[test]
#[serial]
fn a_claimed_duplicate_id_is_refused() {
    let fx = standard();
    let (id, path) = place(&fx);
    drain(&fx);
    let before = jobs(&fx);
    fs::write(&path, bytes_of(&["false"])).unwrap();

    let report = drain(&fx);

    assert_eq!((report.claimed, report.refused), (0, 1));
    assert_eq!(jobs(&fx), before);
    assert!(!exists(&path));
    assert!(!exists(&request_dir(&fx).join(wire::result_name(&id))));
    assert!(refusals(&fx).iter().any(|line| line["request_id"] == id));
}

/// The claim file of request `id`.
fn claim_path(fx: &Fixture, id: &str) -> PathBuf {
    let claims = fx.work_dir.join(tests_rel(STAGE).unwrap()).join("claims");
    fs::create_dir_all(&claims).unwrap();
    claims.join(id)
}

/// The disk after the first `writes` writes of one request: the claim, the
/// job's `request.json`, its record, the note. Returns the request's id and
/// the job's.
fn stopped_after(writes: usize) -> (Fixture, String, String) {
    let fx = standard();
    let (id, _) = place(&fx);
    let job = new_job_id();
    fs::write(claim_path(&fx, &id), &job).unwrap();
    if writes >= 2 {
        let request = TestRequest {
            stage_id: STAGE.to_string(),
            command: "true".to_string(),
            dir: PathBuf::new(),
            timeout_secs: 300,
            tag: None,
            exclusive: false,
        };
        save_request(&fx.work_dir, STAGE, &job, &request).unwrap();
    }
    if writes >= 3 {
        stored_job(&fx, JobState::Queued, &job, &id);
    }
    if writes >= 4 {
        let note = ClaimNote {
            stage_id: STAGE.to_string(),
            job_id: job.clone(),
        };
        let name = request_dir(&fx).join(wire::claimed_name(&id));
        fs::write(name, serde_json::to_vec(&note).unwrap()).unwrap();
    }
    (fx, id, job)
}

#[test]
#[serial]
fn a_restart_at_any_write_of_a_claim_runs_the_request_once() {
    for writes in 1..=4 {
        let (fx, id, job) = stopped_after(writes);
        for pass in 1..=2 {
            drain(&fx);
            assert_eq!(jobs(&fx), [job.as_str()], "{writes} writes, pass {pass}");
            assert_eq!(record_of(&fx, &job).state, JobState::Queued);
            assert_eq!(note_of(&fx, &id).job_id, job);
            assert!(!exists(&request_dir(&fx).join(wire::request_name(&id))));
        }
        assert_eq!(drain(&fx), DrainReport::default());
    }
}

#[test]
#[serial]
fn an_unclaimed_request_expires() {
    let fx = standard();
    let (id, path) = place(&fx);
    age_by(&path, 11 * MINUTE);
    assert_eq!(drain(&fx).refused, 1);
    assert_refused(&fx, &id, "within 10 minutes");

    // A fresh request does not revive a claim that never got its job.
    let (fx, id, _) = stopped_after(1);
    age_by(&claim_path(&fx, &id), 11 * MINUTE);
    drain(&fx);
    assert_refused(&fx, &id, "within 10 minutes");

    // An old request whose job exists is still answered with that job.
    let (fx, id, job) = stopped_after(3);
    let path = request_dir(&fx).join(wire::request_name(&id));
    age_by(&path, 11 * MINUTE);
    assert_eq!(drain(&fx).claimed, 1);
    assert_eq!(note_of(&fx, &id).job_id, job);
}

#[test]
#[serial]
fn a_live_jobs_receipts_outlive_thirty_minutes() {
    let fx = standard();
    let id = new_request_id();
    let job = stored_job(&fx, JobState::Running, &new_job_id(), &id);
    let note = request_dir(&fx).join(wire::claimed_name(&id));
    let marker = request_dir(&fx).join(wire::pending_name(&new_request_id()));
    let log = request_dir(&fx).join(wire::log_name(&id));
    for path in [&note, &marker, &log] {
        fs::write(path, "x").unwrap();
    }
    let prune = || {
        let dir = dir::open_request_dir(&fx.repo, &fx.worktree)
            .unwrap()
            .unwrap();
        let mut entries = scan(&dir).unwrap();
        let live = live_request_ids(&fx.work_dir, STAGE).unwrap();
        prune_aged(&dir, &mut entries, &live, SystemTime::now() + 31 * MINUTE);
        entries.len()
    };
    assert_eq!(prune(), 2);
    assert!(exists(&note) && exists(&marker) && !exists(&log));

    let ended = JobRecord {
        state: JobState::Passed,
        ..job
    };
    save_record(&fx.work_dir, &ended).unwrap();
    assert_eq!(prune(), 2, "ended, and not yet published");

    save_job_file(&fx.work_dir, STAGE, &ended.id, PUBLISHED, b"x").unwrap();
    assert_eq!(prune(), 0);
    assert!(!exists(&note) && !exists(&marker));
}

#[test]
#[serial]
fn foreign_and_tracked_files_are_never_touched() {
    let fx = standard();
    let (id, _) = place(&fx);
    let notes = request_dir(&fx).join("notes.txt");
    fs::write(&notes, "the project's\n").unwrap();
    age_by(&notes, 60 * MINUTE);
    assert_eq!(drain(&fx).claimed, 1);
    assert_eq!(note_of(&fx, &id).stage_id, STAGE);
    assert_eq!(fs::read_to_string(&notes).unwrap(), "the project's\n");

    let fx = standard();
    let (_, tracked) = place(&fx);
    git(&fx.worktree, &["add", "-f", TEST_REQUEST_DIR]);
    let (_, untracked) = place(&fx);
    let log = request_dir(&fx).join(wire::log_name(&new_request_id()));
    fs::write(&log, "old").unwrap();
    age_by(&log, 60 * MINUTE);
    for _ in 0..2 {
        assert_eq!(drain(&fx), DrainReport::default());
    }
    assert!(jobs(&fx).is_empty());
    assert!(exists(&tracked) && exists(&untracked) && exists(&log));
    let refusals = refusals(&fx);
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    assert_eq!(refusals[0]["reason"], TRACKED);
}

#[test]
#[serial]
fn a_symlinked_request_is_refused_and_its_target_untouched() {
    let fx = standard();
    let id = new_request_id();
    let target = fx.repo.join("target.json");
    fs::write(&target, bytes_of(&["true"])).unwrap();
    symlink(&target, request_dir(&fx).join(wire::request_name(&id))).unwrap();
    drain(&fx);
    assert_refused(&fx, &id, "symlink");
    assert_eq!(fs::read(&target).unwrap(), bytes_of(&["true"]));
}

#[test]
#[serial]
fn a_hard_linked_request_is_refused() {
    let fx = standard();
    let id = new_request_id();
    let other = fx.repo.join("other.json");
    fs::write(&other, bytes_of(&["true"])).unwrap();
    fs::hard_link(&other, request_dir(&fx).join(wire::request_name(&id))).unwrap();
    drain(&fx);
    assert_refused(&fx, &id, "hard link");
    assert!(exists(&other));
}

#[test]
#[serial]
fn a_fifo_request_does_not_block() {
    let fx = standard();
    let id = new_request_id();
    let path = request_dir(&fx).join(wire::request_name(&id));
    nix::unistd::mkfifo(&path, nix::sys::stat::Mode::S_IRWXU).unwrap();
    let (work_dir, repo) = (fx.work_dir.clone(), fx.repo.clone());
    let (done, returned) = mpsc::channel();
    std::thread::spawn(move || {
        drain_request_dirs(&work_dir, &repo, &[STAGE.to_string()], &|_| Ok(true));
        let _ = done.send(());
    });
    returned
        .recv_timeout(Duration::from_secs(10))
        .expect("the drain returns");
    assert_refused(&fx, &id, "not a regular file");
}

#[test]
#[serial]
fn an_oversized_request_is_refused() {
    let fx = standard();
    let (id, path) = place(&fx);
    let mut padded = bytes_of(&["true"]);
    padded.resize(wire::MAX_REQUEST_BYTES + 1, b' ');
    fs::write(&path, padded).unwrap();
    drain(&fx);
    assert_refused(&fx, &id, "exceeds");
}

#[test]
#[serial]
fn a_request_owned_by_another_uid_is_refused() {
    let fx = standard();
    let (id, path) = place(&fx);
    if let Err(error) = std::os::unix::fs::chown(&path, Some(65_534), None) {
        eprintln!("skipped: this user cannot give a file away: {error}");
        return;
    }
    drain(&fx);
    assert_refused(&fx, &id, "another user");
}

#[test]
#[serial]
fn a_stale_request_is_refused() {
    let fx = standard();
    let (id, path) = place(&fx);
    age_by(&path, 2 * MINUTE);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.attempt_started_at = Some(Utc::now() - chrono::Duration::minutes(1));
        Ok(())
    })
    .unwrap();
    drain(&fx);
    assert_refused(&fx, &id, "earlier attempt");
}

#[test]
#[serial]
fn a_malformed_request_is_answered_refused() {
    let exclusive = br#"{"argv":["true"],"dir":"","timeout_secs":null,"exclusive":true}"#;
    let cases: [(&[u8], &str); 4] = [
        (b"{", "malformed"),
        (b"\xff\xfe", "malformed"),
        (exclusive, "malformed"),
        (&bytes_of(&[]), ""),
    ];
    for (bytes, reason) in cases {
        let fx = standard();
        let (id, path) = place(&fx);
        fs::write(&path, bytes).unwrap();
        assert_eq!(drain(&fx).refused, 1);
        assert_refused(&fx, &id, reason);
    }
}

#[test]
#[serial]
fn a_symlinked_request_directory_is_not_read() {
    let fx = standard();
    let elsewhere = fx.repo.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let request = elsewhere.join(wire::request_name(&new_request_id()));
    fs::write(&request, bytes_of(&["true"])).unwrap();
    symlink(&elsewhere, fx.worktree.join(TEST_REQUEST_DIR)).unwrap();
    for _ in 0..2 {
        assert_eq!(drain(&fx), DrainReport::default());
    }
    assert!(exists(&request));
    assert!(jobs(&fx).is_empty());
    assert_eq!(refusals(&fx).len(), 1);
}

#[test]
#[serial]
fn a_stage_without_a_live_session_is_not_read() {
    let fx = standard();
    let (_, path) = place(&fx);
    let dead = drain_answering(&fx, &|_| Ok(false));
    assert_eq!(dead, DrainReport::default());
    let unknown = drain_answering(&fx, &|_| bail!("no answer"));
    assert_eq!(unknown, DrainReport::default());
    assert!(exists(&path));
    assert!(jobs(&fx).is_empty());
}

#[test]
#[serial]
fn an_active_native_unit_makes_the_stage_live() {
    let fx = standard();
    seed_active_worker(&fx.work_dir, STAGE, "unit-a");
    place(&fx);
    assert_eq!(drain_answering(&fx, &|_| Ok(false)).claimed, 1);
}

#[test]
#[serial]
fn a_knowledge_stage_is_not_read() {
    let fx = Fixture::new(StageType::Knowledge, 2);
    let (_, path) = place(&fx);
    let job = stored_job(&fx, JobState::Queued, &new_job_id(), &new_request_id());
    assert_eq!(drain(&fx), DrainReport::default());
    assert!(exists(&path));
    assert_eq!(record_of(&fx, &job.id).state, JobState::Cancelled);
}

#[test]
#[serial]
fn two_live_stages_on_one_worktree_are_not_read() {
    let fx = standard();
    let (_, path) = place(&fx);
    let twin = Stage {
        id: "stage-b".to_string(),
        worktree: Some(STAGE.to_string()),
        session: Some(SESSION.to_string()),
        ..fx.load_stage()
    };
    save_stage(&twin, &fx.work_dir).unwrap();
    let ids = [STAGE.to_string(), twin.id];
    let report = drain_request_dirs(&fx.work_dir, &fx.repo, &ids, &|_| Ok(true));
    assert_eq!(report, DrainReport::default());
    assert!(exists(&path));
    assert_eq!(drain(&fx).claimed, 1, "alone, the stage is read");
}

#[test]
#[serial]
fn the_listing_is_capped() {
    let fx = standard();
    let dir = request_dir(&fx);
    for index in 0..=listing::MAX_NAMES {
        fs::write(dir.join(format!("foreign-{index}")), "").unwrap();
    }
    for _ in 0..2 {
        assert_eq!(drain(&fx), DrainReport::default());
    }
    assert_eq!(fs::read_dir(&dir).unwrap().count(), listing::MAX_NAMES + 1);
    let refusals = refusals(&fx);
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    let reason = "more than 4096 names in the request directory";
    assert_eq!(refusals[0]["reason"], reason);
}

#[test]
fn the_listing_names_the_cap_it_stopped_at() {
    assert_eq!(listing::cap_reached(4096, 4096, false), Some(4096));
    assert_eq!(listing::cap_reached(4096, 4096, true), None);
    assert_eq!(listing::cap_reached(65_536, 0, true), Some(65_536));
}

#[test]
#[serial]
fn a_directory_full_of_published_names_still_yields_its_request() {
    let fx = standard();
    let logs: Vec<PathBuf> = (0..1000)
        .map(|_| request_dir(&fx).join(wire::log_name(&new_request_id())))
        .collect();
    for log in &logs {
        fs::write(log, "x").unwrap();
    }
    place(&fx);
    let report = drain(&fx);
    assert_eq!((report.claimed, report.removed), (1, 0));

    logs.iter().for_each(|log| age_by(log, 31 * MINUTE));
    assert_eq!(drain(&fx).removed, 1000);
    assert!(!logs.iter().any(|log| exists(log)));
}

#[test]
#[serial]
fn an_unknown_liveness_answer_cancels_nothing() {
    let fx = standard();
    let job = stored_job(&fx, JobState::Running, &new_job_id(), &new_request_id());
    drain_answering(&fx, &|_| bail!("the probe failed"));
    assert_eq!(record_of(&fx, &job.id).state, JobState::Running);

    seed_active_worker(&fx.work_dir, STAGE, "unit-a");
    let unit = invocation_dir(&fx.work_dir, STAGE, "inv-0123456789abcdef0123456789abcdef");
    fs::write(unit.join("events.jsonl"), "broken\n").unwrap();
    assert!(matches!(
        stage_disposition(&fx.work_dir, STAGE),
        NativeDisposition::Unverified(_)
    ));
    drain_answering(&fx, &|_| Ok(false));
    assert_eq!(record_of(&fx, &job.id).state, JobState::Running);

    fs::remove_dir_all(&unit).unwrap();
    drain_answering(&fx, &|_| Ok(false));
    assert_eq!(record_of(&fx, &job.id).state, JobState::Cancelled);
}

#[test]
#[serial]
fn at_most_twelve_requests_are_claimed_per_tick() {
    let fx = standard();
    for _ in 0..13 {
        place(&fx);
    }
    let waiting = || {
        let names = fs::read_dir(request_dir(&fx)).unwrap();
        names
            .filter(|name| {
                let name = name.as_ref().unwrap().file_name();
                wire::request_id_of(name.to_str().unwrap()).is_some()
            })
            .count()
    };
    assert_eq!(drain(&fx).claimed, 12);
    assert_eq!((jobs(&fx).len(), waiting()), (12, 1));
    let ended = JobRecord {
        state: JobState::Passed,
        ..record_of(&fx, &jobs(&fx)[0])
    };
    save_record(&fx.work_dir, &ended).unwrap();
    assert_eq!(drain(&fx).claimed, 1);
    assert_eq!(waiting(), 0);
}

#[test]
#[serial]
fn a_stage_that_loses_its_session_has_its_test_jobs_cancelled() {
    let fx = standard();
    let queued = stored_job(&fx, JobState::Queued, &new_job_id(), &new_request_id());
    let running = stored_job(&fx, JobState::Running, &new_job_id(), &new_request_id());
    drain(&fx);
    assert_eq!(record_of(&fx, &queued.id).state, JobState::Queued);
    drain_answering(&fx, &|_| Ok(false));
    for job in [queued, running] {
        let record = record_of(&fx, &job.id);
        assert_eq!(record.state, JobState::Cancelled);
        assert_eq!(record.detail.as_deref(), Some(NO_SESSION));
    }
}

fn save_contract_writer(fx: &Fixture, id: &str, status: SessionStatus) {
    let mut writer = Session::new();
    writer.id = id.to_string();
    writer.session_type = SessionType::Contract;
    writer.assign_to_stage(STAGE.to_string());
    writer.status = status;
    save_session(&writer, &fx.work_dir).unwrap();
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.unit_record.contract_session = Some(id.to_string());
        Ok(())
    })
    .unwrap();
}

#[test]
#[serial]
fn a_live_contract_writer_keeps_the_stages_tests() {
    let fx = standard();
    let mut stage_session = load_session_exact(&fx.work_dir, SESSION).unwrap().unwrap();
    stage_session.status = SessionStatus::Completed;
    save_session(&stage_session, &fx.work_dir).unwrap();
    save_contract_writer(&fx, "writer-a", SessionStatus::Running);

    let queued = stored_job(&fx, JobState::Queued, &new_job_id(), &new_request_id());
    place(&fx);
    assert_eq!(drain_answering(&fx, &|s| Ok(s.id == "writer-a")).claimed, 1);
    assert_eq!(record_of(&fx, &queued.id).state, JobState::Queued);

    // A probe error on the stage session does not hide a live writer.
    stage_session.status = SessionStatus::Running;
    save_session(&stage_session, &fx.work_dir).unwrap();
    place(&fx);
    let report = drain_answering(&fx, &|s| match s.id.as_str() {
        "writer-a" => Ok(true),
        _ => bail!("stage session probe failed"),
    });
    assert_eq!(report.claimed, 1);

    // A probe error on the writer leaves Admission::Unknown and cancels nothing.
    stage_session.status = SessionStatus::Completed;
    save_session(&stage_session, &fx.work_dir).unwrap();
    assert_eq!(
        drain_answering(&fx, &|_| bail!("writer probe failed")),
        DrainReport::default()
    );
    assert_eq!(record_of(&fx, &queued.id).state, JobState::Queued);

    // With both ended, requests are not claimed and queued jobs are cancelled.
    save_contract_writer(&fx, "writer-a", SessionStatus::Completed);
    place(&fx);
    assert_eq!(drain(&fx), DrainReport::default());
    assert_eq!(record_of(&fx, &queued.id).state, JobState::Cancelled);
}
