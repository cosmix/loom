//! Contracts of the test job's daemon side: admission, the request directory,
//! the job child and the publication. The fixture pins `HOME`, so each test
//! that builds one is serial.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use chrono::Utc;
use serial_test::serial;

use super::drain::{drain_request_dirs, DrainReport};
use super::publish::publish_ended;
use super::refusals::allow_unconfined;
use super::wire::{self, ClaimNote, RequestFile};
use super::*;
use crate::commands::test::request::write_request;
use crate::fs::stage_store::update_stage;
use crate::git::worktree::{add_settings_local_to_worktree_gitignore, TEST_REQUEST_DIR};
use crate::handoff::completion::content::completion_scaffold;
use crate::host_verify::child::run_job;
use crate::host_verify::submit::quiet::submit_if_idle;
use crate::host_verify::submit::{self as gate, Submission, SubmitRequest};
use crate::host_verify::tests_complete_support::{git, Fixture, SESSION, STAGE};
use crate::host_verify::{digest, history, new_job_id};
use crate::models::stage::{CommandConfinement, Stage, StageType};
use crate::relay::new_request_id;
use crate::stage_cache::StageCache;
use crate::verify::criteria::{confined_policy, CachePolicy, CommandSpec, ConfinedPolicy};
use crate::verify::review::fingerprint;

const SCOPED: &str = "go test ./orders/... -run TestPrice";
const PUBLISHED: &str = "published";

fn standard() -> Fixture {
    Fixture::new(StageType::Standard, 2)
}

fn edit_stage(fx: &Fixture, edit: impl FnOnce(&mut Stage)) {
    update_stage(STAGE, &fx.work_dir, |stage| {
        edit(stage);
        Ok(())
    })
    .expect("update the stage");
}

fn make_inherit(fx: &Fixture) {
    edit_stage(fx, |stage| {
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
    });
}

fn request(command: &str) -> TestRequest {
    TestRequest {
        stage_id: STAGE.to_string(),
        command: command.to_string(),
        dir: PathBuf::new(),
        timeout_secs: 120,
        tag: None,
        exclusive: false,
    }
}

fn queued_id(answer: TestSubmission) -> String {
    match answer {
        TestSubmission::Queued { job_id } => job_id,
        TestSubmission::Refused(refusal) => panic!("expected Queued, got {refusal:?}"),
    }
}

fn refusal(answer: TestSubmission) -> TestRefusal {
    match answer {
        TestSubmission::Refused(refusal) => refusal,
        TestSubmission::Queued { job_id } => panic!("expected Refused, got job {job_id}"),
    }
}

fn load(fx: &Fixture, job_id: &str) -> JobRecord {
    load_record(&fx.work_dir, STAGE, job_id)
        .expect("read the test record")
        .expect("the test record exists")
}

/// Move a record to `state`, as the runner does.
fn set_state(fx: &Fixture, job_id: &str, state: JobState, detail: Option<&str>) -> JobRecord {
    let mut record = load(fx, job_id);
    let now = Utc::now();
    record.state = state;
    record.detail = detail.map(str::to_string);
    if state != JobState::Queued {
        record.started_at = record.started_at.or(Some(now));
    }
    record.finished_at = state.is_terminal().then_some(now);
    save_record(&fx.work_dir, &record).expect("save the test record");
    record
}

/// A Running test job written to the store as the queue and the runner leave it.
fn running_job(fx: &Fixture, command: &str, requests: &[&str]) -> String {
    let now = Utc::now();
    let record = JobRecord {
        id: new_job_id(),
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
        state: JobState::Running,
        requests: requests.iter().map(|id| id.to_string()).collect(),
        queued_at: now,
        started_at: Some(now),
        finished_at: None,
        pid: None,
        detail: None,
    };
    save_request(&fx.work_dir, STAGE, &record.id, &request(command)).expect("save the request");
    save_record(&fx.work_dir, &record).expect("save the record");
    record.id
}

/// Run the job child in this process and settle the record from its result.
fn run_and_settle(fx: &Fixture, job_id: &str) {
    let result = run_job(&fx.work_dir, STAGE, job_id).expect("run the job child");
    let state = if result.passed {
        JobState::Passed
    } else {
        JobState::Failed
    };
    set_state(fx, job_id, state, None);
}

fn result_of(fx: &Fixture, job_id: &str) -> TestResult {
    load_result(&fx.work_dir, STAGE, job_id)
        .expect("load the result")
        .expect("the job has a result")
}

fn exited(code: i32, output: &str) -> TestResult {
    TestResult {
        state: TestState::Exited,
        exit_code: Some(code),
        started_at: Some(Utc::now()),
        finished_at: Some(Utc::now()),
        duration_ms: Some(5),
        waited_ms: 0,
        output: output.to_string(),
        log: None,
        reason: None,
    }
}

fn ids(fx: &Fixture) -> Vec<String> {
    job_ids(&fx.work_dir, STAGE).expect("list the test jobs")
}

fn drain_with(fx: &Fixture, alive: bool) -> DrainReport {
    drain_request_dirs(&fx.work_dir, &fx.repo, &[STAGE.to_string()], &|_| Ok(alive))
}

fn publish(fx: &Fixture) -> usize {
    publish_ended(&fx.work_dir, &fx.repo, &[STAGE.to_string()])
}

fn request_dir(fx: &Fixture) -> PathBuf {
    fx.worktree.join(TEST_REQUEST_DIR)
}

fn make_request_dir(fx: &Fixture) -> PathBuf {
    let dir = request_dir(fx);
    fs::create_dir_all(&dir).expect("create the request directory");
    dir
}

fn file(argv: &[&str]) -> RequestFile {
    RequestFile {
        argv: argv.iter().map(|word| word.to_string()).collect(),
        dir: String::new(),
        timeout_secs: Some(60),
    }
}

fn valid_request() -> Vec<u8> {
    serde_json::to_vec(&file(&["true"])).expect("encode a request")
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// `refusals.jsonl` of the stage; empty when there is none.
fn refusals_text(fx: &Fixture) -> String {
    let tests = fx.work_dir.join(VERIFICATION_DIR).join(STAGE);
    fs::read_to_string(tests.join(TESTS_DIR).join("refusals.jsonl")).unwrap_or_default()
}

/// Whether one refusal line names the request `id`.
fn refused_id(fx: &Fixture, id: &str) -> bool {
    refusals_text(fx).lines().any(|line| {
        let entry: serde_json::Value = serde_json::from_str(line).expect("a JSON refusal line");
        entry["request_id"] == id
    })
}

fn note(fx: &Fixture, id: &str) -> ClaimNote {
    let bytes = fs::read(request_dir(fx).join(wire::claimed_name(id))).expect("read the claim");
    serde_json::from_slice(&bytes).expect("parse the claim note")
}

/// The single job of the stage, claimed for `id`, with the request consumed.
fn assert_claimed(fx: &Fixture, id: &str, job_id: &str) {
    assert_eq!(ids(fx), [job_id], "one job, under the claimed id");
    assert_eq!(load(fx, job_id).requests, [id]);
    let note = note(fx, id);
    assert_eq!(
        (note.stage_id.as_str(), note.job_id.as_str()),
        (STAGE, job_id)
    );
    let name = request_dir(fx).join(wire::request_name(id));
    assert!(!exists(&name), "the request's name is removed");
}

#[test]
#[serial]
fn a_request_is_claimed_once() {
    let fx = standard();
    edit_stage(&fx, |stage| {
        stage.attempt_started_at = Some(Utc::now() - chrono::Duration::minutes(1));
    });
    let argv = ["go", "test", "./orders/...", "-run", "TestPrice"];
    let id = write_request(&fx.worktree, &file(&argv)).expect("write the request");
    let name = request_dir(&fx).join(wire::request_name(&id));
    let claimed = request_dir(&fx).join(wire::claimed_name(&id));
    let bytes = fs::read(&name).expect("the request has its final name");

    assert_eq!(drain_with(&fx, true).claimed, 1);
    let job = ids(&fx).pop().expect("a test job");
    assert_claimed(&fx, &id, &job);
    let record = load(&fx, &job);
    assert_eq!(record.state, JobState::Queued);
    assert_eq!(drain_with(&fx, true).claimed, 0, "nothing is left to claim");

    fs::write(&name, &bytes).expect("send the same id again");
    drain_with(&fx, true);
    assert_eq!(ids(&fx), [job.as_str()], "one id gives one job");

    // Stopped after the job was queued, before the note and the unlink.
    fs::write(&name, &bytes).expect("restore the request");
    fs::remove_file(&claimed).expect("remove the claim note");
    drain_with(&fx, true);
    assert_claimed(&fx, &id, &job);
    assert_eq!(
        load(&fx, &job),
        record,
        "the queued record is left as it was"
    );

    // Stopped after the claim, before the job was queued.
    fs::write(&name, &bytes).expect("restore the request");
    fs::remove_file(&claimed).expect("remove the claim note");
    fs::remove_dir_all(job_dir(&fx.work_dir, STAGE, &job).unwrap()).expect("remove the job");
    drain_with(&fx, true);
    assert_claimed(&fx, &id, &job);
    assert_eq!(load(&fx, &job).state, JobState::Queued);
}

/// Plant five unsafe requests; returns their ids and the symlink's target.
fn plant_unsafe_requests(fx: &Fixture) -> (Vec<String>, PathBuf) {
    let dir = make_request_dir(fx);
    let ids: Vec<String> = (0..5).map(|_| new_request_id()).collect();
    let name = |index: usize| dir.join(wire::request_name(&ids[index]));
    let target = fx.repo.join("outside-target.json");
    let linked = fx.repo.join("outside-linked.json");
    fs::write(&target, valid_request()).unwrap();
    fs::write(&linked, valid_request()).unwrap();
    symlink(&target, name(0)).unwrap();
    fs::hard_link(&linked, name(1)).unwrap();
    nix::unistd::mkfifo(&name(2), nix::sys::stat::Mode::S_IRWXU).unwrap();
    // Valid JSON behind its padding, so the size alone refuses it.
    let mut large = valid_request();
    large.resize(65 * 1024, b' ');
    fs::write(name(3), large).unwrap();
    let outside = RequestFile {
        dir: "../..".to_string(),
        ..file(&["true"])
    };
    fs::write(name(4), serde_json::to_vec(&outside).unwrap()).unwrap();
    (ids, target)
}

/// Drain on another thread, so a read that blocks on a FIFO fails the test.
fn drain_within(fx: &Fixture, limit: Duration) -> DrainReport {
    let (work_dir, repo) = (fx.work_dir.clone(), fx.repo.clone());
    let (done, report) = mpsc::channel();
    std::thread::spawn(move || {
        let stages = [STAGE.to_string()];
        let _ = done.send(drain_request_dirs(&work_dir, &repo, &stages, &|_| Ok(true)));
    });
    report.recv_timeout(limit).expect("the drain returns")
}

/// An untracked file of the project stays, visible to git, beside loom's names.
fn assert_an_untracked_project_file_is_left_alone() {
    let fx = standard();
    add_settings_local_to_worktree_gitignore(&fx.repo).expect("write the exclude patterns");
    let id = write_request(&fx.worktree, &file(&["true"])).expect("write the request");
    let notes = request_dir(&fx).join("notes.txt");
    fs::write(&notes, "the project's own\n").unwrap();
    let status = || {
        let args = ["status", "--porcelain", "--untracked-files=all"];
        git(&fx.worktree, &args)
    };
    let only_notes = format!("?? {TEST_REQUEST_DIR}/notes.txt");
    assert_eq!(status(), only_notes, "a request is hidden");

    assert_eq!(drain_with(&fx, true).claimed, 1);
    assert_eq!(ids(&fx).len(), 1);
    assert!(exists(&request_dir(&fx).join(wire::claimed_name(&id))));
    for name in [wire::result_name(&id), wire::log_name(&id)] {
        fs::write(request_dir(&fx).join(name), "x").unwrap();
    }
    assert_eq!(fs::read_to_string(&notes).unwrap(), "the project's own\n");
    assert_eq!(status(), only_notes, "loom's names are hidden");
}

/// A directory the project tracks is neither run nor cleaned.
fn assert_a_tracked_directory_is_not_used() {
    let fx = standard();
    let dir = make_request_dir(&fx);
    let name = wire::request_name(&new_request_id());
    fs::write(dir.join(&name), valid_request()).unwrap();
    let relative = format!("{TEST_REQUEST_DIR}/{name}");
    git(&fx.worktree, &["add", "-f", &relative]);
    git(&fx.worktree, &["commit", "-q", "-m", "a project file"]);
    let log = dir.join(wire::log_name(&new_request_id()));
    fs::write(&log, "old").unwrap();
    let aged = SystemTime::now() - Duration::from_secs(2 * 60 * 60);
    let opened = fs::File::options().write(true).open(&log).unwrap();
    opened.set_modified(aged).expect("age the log");

    let report = drain_with(&fx, true);

    assert_eq!((report.claimed, report.removed), (0, 0));
    assert!(ids(&fx).is_empty(), "a committed file is no request");
    assert_eq!(fs::read(dir.join(&name)).unwrap(), valid_request());
    assert_eq!(fs::read_to_string(&log).unwrap(), "old");
    assert!(refusals_text(&fx).contains(TEST_REQUEST_DIR));
}

#[test]
#[serial]
fn an_unsafe_request_runs_nothing() {
    let fx = standard();
    let (request_ids, target) = plant_unsafe_requests(&fx);

    let report = drain_within(&fx, Duration::from_secs(2));

    assert_eq!(report.claimed, 0);
    assert!(ids(&fx).is_empty(), "no unsafe request became a job");
    for id in &request_ids {
        let name = request_dir(&fx).join(wire::request_name(id));
        assert!(!exists(&name), "{} is gone", name.display());
        assert!(refused_id(&fx, id), "no refusal recorded for {id}");
    }
    assert_eq!(fs::read(&target).unwrap(), valid_request());

    assert_an_untracked_project_file_is_left_alone();
    assert_a_tracked_directory_is_not_used();
}

/// A stage with one Running test job, and the worktree a check would name.
fn with_running_test_job() -> (Fixture, String, String, String) {
    let fx = standard();
    let job = queued_id(submit(&fx.work_dir, &request(SCOPED)).expect("submit"));
    set_state(&fx, &job, JobState::Running, None);
    let digest = digest::tree_digest(&fx.worktree).expect("the tree digest");
    let head = fx.head();
    (fx, job, head, digest)
}

fn full_check<'a>(head: &'a str, tree_digest: &'a str) -> SubmitRequest<'a> {
    SubmitRequest {
        stage_id: STAGE,
        session_id: SESSION,
        request_id: "r1",
        kind: JobKind::Check,
        head,
        tree_digest,
        cache: CachePolicy::Use,
        criteria: None,
    }
}

/// `check` is the gate's only job, and the test job is in none of its slots.
fn assert_gate_holds_only(fx: &Fixture, check: &JobRecord, test_job: &str) {
    let current = store::load_current(&fx.work_dir, STAGE).unwrap();
    assert_eq!(current.expect("a current job").id, check.id);
    assert_eq!(store::load_pending(&fx.work_dir, STAGE).unwrap(), None);
    let gate_jobs = store::job_ids(&fx.work_dir, STAGE).unwrap();
    assert!(!gate_jobs.iter().any(|id| id == test_job));
    let beside = fx.work_dir.join(VERIFICATION_DIR).join(STAGE);
    assert!(!beside.join(test_job).exists());
    assert_eq!(load(fx, test_job).state, JobState::Running);
}

#[test]
#[serial]
fn a_test_job_stays_out_of_the_gate() {
    let (fx, job, head, digest) = with_running_test_job();
    assert_eq!(store::load_current(&fx.work_dir, STAGE).unwrap(), None);
    let check = submit_if_idle(&fx.work_dir, &full_check(&head, &digest), Utc::now())
        .expect("submit_if_idle")
        .expect("a test job does not make the gate busy");
    assert_gate_holds_only(&fx, &check, &job);

    let (fx, job, head, digest) = with_running_test_job();
    let answer = gate::submit(&fx.work_dir, &full_check(&head, &digest), Utc::now());
    let check = match answer.expect("submit the check") {
        Submission::Queued(check) => check,
        other => panic!("expected Queued, got {other:?}"),
    };
    assert_gate_holds_only(&fx, &check, &job);

    let ended = set_state(&fx, &job, JobState::Passed, None);
    history::record_ended(&fx.work_dir, &ended).expect("record the ended job");
    assert!(history::read(&fx.work_dir, STAGE).unwrap().is_empty());
}

#[test]
#[serial]
fn inherit_confinement_is_refused() {
    let fx = standard();
    make_inherit(&fx);
    let refused = refusal(submit(&fx.work_dir, &request("true")).expect("submit"));
    assert_eq!(refused.kind, RefusalKind::Permanent);
    assert!(refused.reason.contains("inherit"), "{}", refused.reason);
    assert!(ids(&fx).is_empty(), "a refused command leaves no record");

    let fx = standard();
    let setup_marker = fx.repo.join("setup-ran");
    let command_marker = fx.repo.join("command-ran");
    let setup = format!("touch '{}'", setup_marker.display());
    edit_stage(&fx, |stage| stage.setup = vec![setup]);
    let command = format!("touch '{}'", command_marker.display());
    let job = queued_id(submit(&fx.work_dir, &request(&command)).expect("submit"));
    make_inherit(&fx);
    set_state(&fx, &job, JobState::Running, None);

    run_and_settle(&fx, &job);

    let result = result_of(&fx, &job);
    assert_eq!(result.state, TestState::Refused);
    let reason = result.reason.expect("a refusal has a reason");
    assert!(reason.contains("inherit"), "{reason}");
    assert!(!setup_marker.exists(), "the setup ran unconfined");
    assert!(!command_marker.exists(), "the command ran unconfined");
}

#[test]
#[serial]
fn a_full_run_is_refused_in_a_standard_stage() {
    let fx = standard();
    fx.add_standard_peer();
    let scoped_forms = [("cargo test", "-- --exact"), ("go test ./...", "-run")];
    for (command, scoped) in scoped_forms {
        let refused = refusal(submit(&fx.work_dir, &request(command)).expect("submit"));
        assert_eq!(refused.kind, RefusalKind::Permanent, "{command}");
        for expected in ["integration-verify", scoped] {
            let reason = &refused.reason;
            assert!(reason.contains(expected), "{command}: {reason}");
        }
    }
    assert!(ids(&fx).is_empty());
    queued_id(submit(&fx.work_dir, &request(SCOPED)).expect("submit"));

    let fx = Fixture::new(StageType::IntegrationVerify, 2);
    queued_id(submit(&fx.work_dir, &request("go test ./...")).expect("submit"));
}

/// Put a valid request into `<checkout>/.loom-test/`; returns the directory
/// and the request's name.
fn place_request(checkout: &Path) -> (PathBuf, String) {
    let dir = checkout.join(TEST_REQUEST_DIR);
    let name = wire::request_name(&new_request_id());
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(&name), valid_request()).unwrap();
    (dir, name)
}

fn assert_untouched((dir, name): &(PathBuf, String)) {
    let entries = fs::read_dir(dir).unwrap();
    let names: Vec<_> = entries.map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(names, [name.as_str()], "nothing removed, nothing answered");
    assert_eq!(fs::read(dir.join(name)).unwrap(), valid_request());
}

#[test]
#[serial]
fn a_request_without_a_live_stage_is_refused() {
    let knowledge = Fixture::new(StageType::Knowledge, 2);
    // A knowledge stage works in the repository root; neither place is read.
    let placed = [
        place_request(&knowledge.repo),
        place_request(&knowledge.worktree),
    ];
    assert_eq!(drain_with(&knowledge, true).claimed, 0);
    assert!(ids(&knowledge).is_empty());
    placed.iter().for_each(assert_untouched);
    let refused = refusal(submit(&knowledge.work_dir, &request(SCOPED)).expect("submit"));
    assert_eq!(refused.kind, RefusalKind::Permanent);
    assert!(ids(&knowledge).is_empty());

    let dead = standard();
    let placed = place_request(&dead.worktree);
    assert_eq!(drain_with(&dead, false).claimed, 0);
    assert!(ids(&dead).is_empty());
    assert_untouched(&placed);
}

#[test]
#[serial]
fn a_planted_result_name_is_not_followed() {
    let fx = standard();
    let dir = make_request_dir(&fx);
    let id = new_request_id();
    let target = fx.repo.join("outside.txt");
    fs::write(&target, "keep").unwrap();
    let (result, log) = (
        dir.join(wire::result_name(&id)),
        dir.join(wire::log_name(&id)),
    );
    symlink(&target, &result).unwrap();
    fs::write(&log, "planted").unwrap();
    let job = running_job(&fx, "true", &[&id]);
    save_job_file(&fx.work_dir, STAGE, &job, LOG_FILE, b"the real log\n").unwrap();
    save_result(&fx.work_dir, STAGE, &job, &exited(0, "")).unwrap();
    set_state(&fx, &job, JobState::Passed, None);

    publish(&fx);

    assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
    assert_eq!(fs::read_link(&result).unwrap(), target, "the link is kept");
    assert_eq!(fs::read_to_string(&log).unwrap(), "planted");
    assert!(refused_id(&fx, &id), "the planted name is recorded");
    let marker = load_job_file(&fx.work_dir, STAGE, &job, PUBLISHED).unwrap();
    assert!(marker.is_some(), "the job counts as answered");
}

#[test]
#[serial]
fn a_thirteenth_test_job_is_refused_for_capacity() {
    let fx = standard();
    let next = || submit(&fx.work_dir, &request(SCOPED)).expect("submit");
    let first = queued_id(next());
    for _ in 1..12 {
        queued_id(next());
    }
    assert_eq!(refusal(next()).kind, RefusalKind::Capacity);
    assert_eq!(ids(&fx).len(), 12, "the refused job has no record");

    set_state(&fx, &first, JobState::Passed, None);
    let admitted = queued_id(next());
    assert_eq!(load(&fx, &admitted).state, JobState::Queued);
}

#[test]
#[serial]
fn a_request_file_moves_neither_the_tree_digest_nor_the_review_fingerprint() {
    let fx = standard();
    add_settings_local_to_worktree_gitignore(&fx.repo).expect("write the exclude patterns");
    // An unheld daemon lock proves that no daemon runs, so `compute` measures here.
    fs::write(fx.work_dir.join("orchestrator.lock"), "").unwrap();
    fs::write(fx.worktree.join("change.txt"), "one change\n").unwrap();
    git(&fx.worktree, &["add", "change.txt"]);
    git(&fx.worktree, &["commit", "-q", "-m", "one change"]);
    let readings = || {
        (
            digest::tree_digest(&fx.worktree).expect("the tree digest"),
            fingerprint::compute(&fx.worktree, "main").expect("the review fingerprint"),
            git(&fx.worktree, &["status", "--porcelain"]),
        )
    };
    let before = readings();
    assert!(before.1.files.contains_key("change.txt"), "{:?}", before.1);

    let id = write_request(&fx.worktree, &file(&["true"])).expect("write the request");
    let planted = [
        wire::claimed_name(&id),
        wire::result_name(&id),
        wire::log_name(&id),
    ];
    for name in &planted {
        fs::write(request_dir(&fx).join(name), "x").unwrap();
    }

    assert_eq!(readings(), before);
    for name in planted.iter().chain([&wire::request_name(&id)]) {
        assert!(exists(&request_dir(&fx).join(name)), "{name} is there");
        let path = format!("{TEST_REQUEST_DIR}/{name}");
        assert!(completion_scaffold(&path, &fx.worktree), "{path}");
    }
}

/// Where `args` hold the bind `flag` of `path` onto itself, the last one.
fn bind_at(args: &[String], flag: &str, path: &Path) -> Option<usize> {
    let path = path.to_str().expect("a UTF-8 path");
    args.windows(3)
        .rposition(|bind| bind[0] == flag && bind[1] == path && bind[2] == path)
}

/// Where the macOS profile names `path` in a `verb` write rule, the last time.
/// One rule can hold several paths and spellings of them.
fn write_rule_at(profile: &str, verb: &str, path: &Path) -> Option<usize> {
    let filter = format!("(subpath \"{}\")", path.display());
    let head = format!("({verb} file-write* (");
    let in_such_a_rule = |at: &usize| {
        let before = &profile[..*at];
        let start = before.rfind("(allow ").max(before.rfind("(deny "));
        start.is_some_and(|start| profile[start..].starts_with(&head))
    };
    let named = profile.match_indices(&filter).map(|(at, _)| at);
    named.filter(in_such_a_rule).last()
}

#[test]
fn a_write_rule_is_found_among_the_paths_one_rule_holds() {
    let profile = r#"(allow file-read* (subpath "/t"))(allow file-write* (subpath "/s")(subpath "/t"))(deny file-write* (subpath "/t/r"))(allow file-read* (subpath "/t"))"#;
    let writable = write_rule_at(profile, "allow", Path::new("/t"));
    assert_eq!(writable, profile.find(r#"(subpath "/t"))(deny"#));
    assert!(write_rule_at(profile, "deny", Path::new("/t/r")) > writable);
    assert_eq!(write_rule_at(profile, "deny", Path::new("/t")), None);
}

#[test]
fn the_request_directory_is_one_the_gate_binds_read_only() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let home = tempfile::tempdir().unwrap();
    let tree = root.join(".worktrees/s");
    fs::create_dir_all(&tree).unwrap();
    fs::write(tree.join(".git"), "gitdir: /nonexistent/git\n").unwrap();
    let cache = StageCache::resolve(&root, "s", home.path(), None).expect("a stage cache");

    let ConfinedPolicy { args, .. } =
        confined_policy(&CommandSpec::shell("true"), &tree, &cache).expect("the gate's policy");

    let requests = tree.join(TEST_REQUEST_DIR);
    let (writable, protected) = if cfg!(target_os = "macos") {
        let profile = args.join("\n");
        (
            write_rule_at(&profile, "allow", &tree),
            write_rule_at(&profile, "deny", &requests),
        )
    } else {
        (
            bind_at(&args, "--bind", &tree),
            bind_at(&args, "--ro-bind", &requests),
        )
    };
    let writable = writable.expect("the tree is writable");
    let protected = protected.expect("the request directory is protected");
    assert!(protected > writable, "the later rule wins: {args:?}");
}

#[test]
#[serial]
fn an_argument_with_shell_characters_reaches_the_command_as_one_word() {
    const WORD: &str = "a b; touch INJECTED $(touch SUB) > OUT | x \
                        ${STAGE_ID} ${WORKTREE} it's `touch TICK`";
    let fx = standard();
    make_inherit(&fx);
    let _guard = allow_unconfined();
    let argv = file(&["printf", "%s\\n", WORD]).argv;
    let job = running_job(&fx, &wire::command_line(&argv), &[&new_request_id()]);

    run_and_settle(&fx, &job);

    let result = result_of(&fx, &job);
    assert_eq!(
        (result.state, result.exit_code),
        (TestState::Exited, Some(0))
    );
    let output = &result.output;
    assert!(output.lines().any(|line| line.trim() == WORD), "{output}");
    for name in ["INJECTED", "SUB", "TICK", "OUT"] {
        assert!(!fx.worktree.join(name).exists(), "the shell made {name}");
    }

    let words = |count: usize| file(&vec!["w"; count]);
    let long = |bytes: usize| file(&["printf", &"w".repeat(bytes)]);
    assert_eq!(wire::check_request(&words(wire::MAX_ARGV_WORDS)), Ok(()));
    assert!(wire::check_request(&words(wire::MAX_ARGV_WORDS + 1)).is_err());
    assert_eq!(wire::check_request(&long(wire::MAX_WORD_BYTES)), Ok(()));
    assert!(wire::check_request(&long(wire::MAX_WORD_BYTES + 1)).is_err());
}

#[test]
#[serial]
fn a_published_log_is_cut_to_its_bound() {
    const LOG_BOUND: usize = 1024 * 1024 + 4 * 1024;
    let fx = standard();
    let dir = make_request_dir(&fx);
    let id = new_request_id();
    let filler = format!("{}\n", "f".repeat(63)).repeat(3 * 1024 * 1024 / 64);
    let log = format!("HEAD-MARK\n{filler}TAIL-MARK\n");
    let job = running_job(&fx, "true", &[&id]);
    save_job_file(&fx.work_dir, STAGE, &job, LOG_FILE, log.as_bytes()).unwrap();
    let output = "o".repeat(SUMMARY_MAX_BYTES);
    save_result(&fx.work_dir, STAGE, &job, &exited(3, &output)).unwrap();
    set_state(&fx, &job, JobState::Failed, None);

    assert_eq!(publish(&fx), 1);

    let copy = fs::read(dir.join(wire::log_name(&id))).expect("the published log");
    assert!(copy.len() <= LOG_BOUND, "{} bytes", copy.len());
    let copy = String::from_utf8(copy).expect("a UTF-8 log");
    assert!(copy.contains("HEAD-MARK"), "the head is kept");
    assert!(copy.contains("TAIL-MARK"), "the tail is kept");
    let bytes = fs::read(dir.join(wire::result_name(&id))).expect("the published result");
    assert!(bytes.len() <= 64 * 1024, "{} bytes", bytes.len());
    let result: TestResult = serde_json::from_slice(&bytes).expect("a TestResult");
    assert_eq!(
        (result.state, result.exit_code),
        (TestState::Exited, Some(3))
    );
    assert!(result.output.len() <= 8 * 1024);
    let kept = load_job_file(&fx.work_dir, STAGE, &job, LOG_FILE).unwrap();
    assert!(
        kept.as_deref() == Some(log.as_bytes()),
        "the full log stays"
    );
}

#[test]
#[serial]
fn a_saved_result_never_outranks_the_settled_record() {
    const TAKEN_DOWN: &str = "stage agents taken down";
    const RESTARTED: &str = "daemon restarted during the run";
    let fx = standard();
    let dir = make_request_dir(&fx);
    let id = new_request_id();
    let job = running_job(&fx, "true", &[&id]);
    save_result(&fx.work_dir, STAGE, &job, &exited(0, "")).unwrap();
    let settled = |state, detail| {
        set_state(&fx, &job, state, detail);
        result_of(&fx, &job)
    };

    assert_eq!(settled(JobState::Running, None).state, TestState::Running);

    let cancelled = settled(JobState::Cancelled, Some(TAKEN_DOWN));
    assert_eq!(cancelled.state, TestState::Cancelled);
    assert_eq!(cancelled.reason.as_deref(), Some(TAKEN_DOWN));
    assert_eq!(publish(&fx), 1);
    let bytes = fs::read(dir.join(wire::result_name(&id))).expect("the published result");
    let published: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(published["state"], "cancelled");

    let interrupted = settled(JobState::Interrupted, Some(RESTARTED));
    assert_eq!(interrupted.state, TestState::Cancelled);
    assert_eq!(interrupted.reason.as_deref(), Some(RESTARTED));

    let late = settled(JobState::Failed, Some("deadline of 120 s passed"));
    assert_eq!(late.state, TestState::TimedOut);
    assert_ne!(late.exit_code, Some(0));

    let passed = settled(JobState::Passed, None);
    assert_eq!(
        (passed.state, passed.exit_code),
        (TestState::Exited, Some(0))
    );
}
