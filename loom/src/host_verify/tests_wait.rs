//! The session-side wait protocol, against a real checkout and a temp state
//! root, with job records written through the store.

use std::{cell::RefCell, io::Write, path::PathBuf, rc::Rc, time::Duration};

use chrono::{DateTime, Utc};
use tempfile::TempDir;

use super::child_complete::check_outcome;
use super::child_progress::Progress;
use super::digest::{head, tree_digest};
use super::store::{
    append_progress, job_dir, open_live_log, save_criterion_log, save_current, save_result,
};
use super::wait::{exit_code, pending_request_id, wait_or_request, WaitOutcome, WaitSite};
use super::{CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin};
use crate::fs::inbox::{append_ledger, LedgerOutcome, LedgerRecord};
use crate::fs::stage_store::save_stage;
use crate::models::dispute::FileReplacement;
use crate::models::stage::Stage;
use crate::relay::{HostJobRequest, RequestKind};
use crate::test_git::{git, TestRepo};
use crate::utils::format_elapsed;
use crate::verify::criteria::CachePolicy;

pub(super) const STAGE: &str = "s1";
const SESSION: &str = "session-1";
pub(super) const OLD_JOB: &str = "11111111111111111111111111111111";

pub(super) struct Fx {
    _tmp: TempDir,
    pub(super) checkout: PathBuf,
    pub(super) work_dir: PathBuf,
    scratch: PathBuf,
}

pub(super) fn fixture() -> Fx {
    let tmp = tempfile::tempdir().unwrap();
    let checkout = tmp.path().join("checkout");
    let work_dir = tmp.path().join(".loom").join("work");
    let scratch = tmp.path().join("scratch");
    for dir in [&checkout, &work_dir, &scratch] {
        std::fs::create_dir_all(dir).unwrap();
    }
    TestRepo::builder().no_seed().init_in(&checkout);
    std::fs::write(checkout.join("a.txt"), "one\n").unwrap();
    git(&checkout, &["add", "."]);
    git(&checkout, &["commit", "-q", "-m", "base"]);
    Fx {
        _tmp: tmp,
        checkout,
        work_dir,
        scratch,
    }
}

impl Fx {
    pub(super) fn site(&self, budget: Duration, refresh: bool) -> WaitSite<'_> {
        WaitSite {
            work_dir: &self.work_dir,
            stage_id: STAGE,
            session_id: SESSION,
            checkout: &self.checkout,
            knowledge: false,
            kind: JobKind::Check,
            cache: if refresh {
                CachePolicy::Refresh
            } else {
                CachePolicy::Use
            },
            criteria: None,
            contracts: None,
            scratch_dir: &self.scratch,
            budget,
            at_base: false,
        }
    }

    pub(super) fn state_file(&self) -> PathBuf {
        self.state_file_for(false)
    }

    pub(super) fn state_file_for(&self, refresh: bool) -> PathBuf {
        super::wait_state::state_path(&self.site(Duration::ZERO, refresh)).unwrap()
    }

    pub(super) fn job(&self, id: &str, state: JobState, requests: &[&str]) -> JobRecord {
        JobRecord {
            id: id.to_string(),
            submission_order: 0,
            stage_id: STAGE.to_string(),
            session_id: SESSION.to_string(),
            kind: JobKind::Check,
            head: head(&self.checkout).unwrap(),
            tree_digest: tree_digest(&self.checkout).unwrap(),
            cache: CachePolicy::Use,
            criteria: None,
            contracts: false,
            state,
            requests: requests.iter().map(|id| id.to_string()).collect(),
            queued_at: Utc::now(),
            started_at: None,
            finished_at: None,
            pid: None,
            detail: None,
            at_base: false,
        }
    }

    pub(super) fn ledger(&self, id: &str, outcome: LedgerOutcome, reason: &str) {
        let record = LedgerRecord {
            id: id.to_string(),
            kind: RequestKind::Check,
            state: None,
            outcome: Some(outcome),
            reason: Some(reason.to_string()),
            at: Utc::now(),
        };
        append_ledger(&self.work_dir, SESSION, &record).unwrap();
    }

    /// Run a first call that relays `request_id`, leaving the state file.
    pub(super) fn request(&self, request_id: &str) {
        let outcome = self.call(Duration::ZERO, false, request_id).0;
        assert_eq!(
            outcome,
            WaitOutcome::Requested {
                request_id: request_id.into()
            }
        );
    }

    pub(super) fn call(
        &self,
        budget: Duration,
        refresh: bool,
        request_id: &str,
    ) -> (WaitOutcome, String) {
        let mut out = Vec::new();
        let mut relay = |_: &crate::relay::HostJobRequest| Ok(request_id.to_string());
        let outcome = wait_or_request(&self.site(budget, refresh), &mut relay, &mut out).unwrap();
        (outcome, String::from_utf8(out).unwrap())
    }
}

fn outcome(label: &str, passed: bool, summary: &str, log: Option<String>) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed,
        summary: summary.to_string(),
        log,
        duration_ms: None,
        origin: None,
    }
}

pub(super) fn result(job: &JobRecord, criteria: Vec<CriterionOutcome>) -> JobResult {
    JobResult {
        job_id: job.id.clone(),
        head: job.head.clone(),
        passed: criteria.iter().all(|c| c.passed),
        criteria,
        error: None,
        policy_hash: None,
    }
}

#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn with_no_state_the_request_lines_print_once_the_request_is_recorded() {
    let fx = fixture();
    let out = Shared::default();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut calls = 0;
    let mut relay = |_: &crate::relay::HostJobRequest| {
        calls += 1;
        *seen.borrow_mut() = out.0.borrow().clone();
        Ok("r1".to_string())
    };
    let mut sink = out.clone();
    let outcome = wait_or_request(&fx.site(Duration::ZERO, false), &mut relay, &mut sink).unwrap();
    assert_eq!(
        outcome,
        WaitOutcome::Requested {
            request_id: "r1".into()
        }
    );
    assert_eq!(exit_code(&outcome), 0);
    assert_eq!(calls, 1);
    assert!(
        seen.borrow().is_empty(),
        "nothing prints before the request"
    );
    let printed = String::from_utf8(out.0.borrow().clone()).unwrap();
    assert!(
        printed.starts_with("Host job: requested (check, "),
        "{printed}"
    );
    assert!(printed.contains("This is not a result."), "{printed}");
    assert!(fx.state_file().is_file());
}

#[test]
fn a_running_job_that_passes_mid_wait_finishes_and_clears_the_state() {
    let fx = fixture();
    fx.request("r1");
    save_current(&fx.work_dir, &fx.job(OLD_JOB, JobState::Running, &["r1"])).unwrap();
    let passed = fx.job(OLD_JOB, JobState::Passed, &["r1"]);
    let work_dir = fx.work_dir.clone();
    let finisher = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let done = vec![outcome("acceptance-0", true, "ok", None)];
        save_result(&work_dir, STAGE, &result(&passed, done)).unwrap();
        save_current(&work_dir, &passed).unwrap();
    });
    let (waited, text) = fx.call(Duration::from_secs(10), false, "r9");
    finisher.join().unwrap();
    assert!(
        matches!(&waited, WaitOutcome::Finished(job, Some(_)) if job.state == JobState::Passed)
    );
    assert_eq!(exit_code(&waited), 0);
    assert!(text.starts_with("Host job: passed (check, "), "{text}");
    assert!(text.contains("✓ acceptance-0"), "{text}");
    assert!(!fx.state_file().exists());
}

#[test]
fn a_failed_job_exits_one_and_prints_the_failed_summary_with_its_log() {
    let fx = fixture();
    fx.request("r1");
    let failed = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    save_current(&fx.work_dir, &failed).unwrap();
    let log = save_criterion_log(&fx.work_dir, STAGE, OLD_JOB, "acceptance-1", b"boom").unwrap();
    let criteria = vec![
        outcome("acceptance-0", true, "fine", None),
        outcome("acceptance-1", false, "assertion failed", Some(log)),
    ];
    save_result(&fx.work_dir, STAGE, &result(&failed, criteria)).unwrap();
    let (waited, text) = fx.call(Duration::from_secs(5), false, "r9");
    assert_eq!(exit_code(&waited), 1);
    assert!(text.starts_with("Host job: failed (check, "), "{text}");
    assert!(text.contains("assertion failed"), "{text}");
    assert!(text.contains("full log: /"), "{text}");
    assert!(text.contains("acceptance-1.log"), "{text}");
    assert!(text.contains("✗ acceptance-1"), "{text}");
    assert!(!fx.state_file().exists());
}

#[test]
fn a_kept_pass_is_named_as_kept_in_the_report() {
    let fx = fixture();
    fx.request("r1");
    let failed = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    save_current(&fx.work_dir, &failed).unwrap();
    let mut held = outcome("acceptance-0", true, "kept", None);
    held.origin = Some(RunOrigin::Kept);
    let criteria = vec![outcome("acceptance-1", false, "boom", None), held];
    save_result(&fx.work_dir, STAGE, &result(&failed, criteria)).unwrap();

    let (_, text) = fx.call(Duration::from_secs(5), false, "r9");

    assert!(text.contains("✓ acceptance-0 (kept)\n"), "{text}");
    assert!(text.contains("✗ acceptance-1\n"), "{text}");
}

#[test]
fn an_elapsed_budget_is_pending_and_exits_zero() {
    let fx = fixture();
    fx.request("r1");
    let mut running = fx.job(OLD_JOB, JobState::Running, &["r1"]);
    running.started_at = Some(running.queued_at);
    save_current(&fx.work_dir, &running).unwrap();
    append_progress(
        &fx.work_dir,
        STAGE,
        OLD_JOB,
        &outcome("acceptance-0", true, "ok", None),
    )
    .unwrap();
    let (waited, text) = fx.call(Duration::ZERO, false, "r9");
    let expected = WaitOutcome::Pending {
        done: 1,
        logs: Vec::new(),
        since: Some(super::tests_wait_live_log::since(&running)),
    };
    assert_eq!(waited, expected);
    assert_eq!(exit_code(&waited), 0);
    assert!(text.starts_with("Host job: pending (check, "), "{text}");
    assert!(text.contains("1 criteria done"), "{text}");
    assert!(fx.state_file().is_file());
}

fn replacement(content: &str) -> [FileReplacement; 1] {
    [FileReplacement {
        file: "a.txt".into(),
        content: content.into(),
        base_sha256: None,
    }]
}

fn rerun(
    first_site: &WaitSite<'_>,
    second_site: &WaitSite<'_>,
    between_calls: impl FnOnce(),
) -> (usize, WaitOutcome) {
    let mut calls = 0;
    let mut relay = |_: &HostJobRequest| {
        calls += 1;
        Ok(format!("r{calls}"))
    };
    let mut out = Vec::new();
    let first = wait_or_request(first_site, &mut relay, &mut out).unwrap();
    assert_eq!(
        first,
        WaitOutcome::Requested {
            request_id: "r1".into()
        }
    );
    between_calls();
    let second = wait_or_request(second_site, &mut relay, &mut out).unwrap();
    (calls, second)
}

#[test]
fn a_trial_rerun_follows_after_the_overlay_changed_the_tree() {
    let fx = fixture();
    let trial = replacement("two\n");
    let site = WaitSite {
        contracts: Some(&trial),
        ..fx.site(Duration::ZERO, false)
    };
    let (calls, second) = rerun(&site, &site, || {
        std::fs::write(fx.checkout.join("a.txt"), &trial[0].content).unwrap();
    });
    assert_eq!(calls, 1);
    assert!(matches!(second, WaitOutcome::Pending { .. }), "{second:?}");
    assert_eq!(pending_request_id(&site).unwrap().as_deref(), Some("r1"));
}

#[test]
fn a_trial_with_other_replacement_bytes_is_a_new_request() {
    let fx = fixture();
    let first = replacement("two\n");
    let second = replacement("three\n");
    let first_site = WaitSite {
        contracts: Some(&first),
        ..fx.site(Duration::ZERO, false)
    };
    let second_site = WaitSite {
        contracts: Some(&second),
        ..fx.site(Duration::ZERO, false)
    };
    assert_ne!(
        super::wait_state::state_path(&first_site).unwrap(),
        super::wait_state::state_path(&second_site).unwrap(),
    );
    let (calls, outcome) = rerun(&first_site, &second_site, || {});
    assert_eq!(calls, 2);
    assert!(
        matches!(outcome, WaitOutcome::Requested { .. }),
        "{outcome:?}"
    );
}

fn assert_edited_tree_starts_a_new_request(contracts: Option<&[FileReplacement]>) {
    let fx = fixture();
    let site = WaitSite {
        contracts,
        ..fx.site(Duration::ZERO, false)
    };
    let (calls, outcome) = rerun(&site, &site, || {
        std::fs::write(fx.checkout.join("a.txt"), "two\n").unwrap();
    });
    assert_eq!(calls, 2);
    assert!(
        matches!(outcome, WaitOutcome::Requested { .. }),
        "{outcome:?}"
    );
}

#[test]
fn a_plain_check_of_an_edited_tree_is_a_new_request() {
    assert_edited_tree_starts_a_new_request(None);
}

#[test]
fn a_plain_contracts_check_keeps_the_digest_rule() {
    assert_edited_tree_starts_a_new_request(Some(&[]));
}

const EARLIER_JOB: &str = "22222222222222222222222222222222";
const RUNNER_SUMMARY: &str =
    "  \u{2717} FAILED [criterion 0]: pytest -q\n    exit code: 1\n    1 failed";

fn ago(seconds: i64) -> DateTime<Utc> {
    Utc::now() - chrono::Duration::seconds(seconds)
}

/// The report a call prints while it follows the unfinished job `record`.
fn pending_report(fx: &Fx, record: &JobRecord) -> String {
    fx.request("r1");
    save_current(&fx.work_dir, record).unwrap();
    fx.call(Duration::ZERO, false, "r9").1
}

fn running_job(fx: &Fx) -> JobRecord {
    let mut record = fx.job(OLD_JOB, JobState::Running, &["r1"]);
    record.queued_at = ago(100);
    record.started_at = Some(record.queued_at + chrono::Duration::seconds(40));
    record
}

#[test]
fn a_running_job_reports_its_elapsed_time_queue_wait_and_live_log() {
    let fx = fixture();
    let record = running_job(&fx);
    save_current(&fx.work_dir, &record).unwrap();
    let done = outcome("acceptance-0", true, "ok", None);
    append_progress(&fx.work_dir, STAGE, OLD_JOB, &done).unwrap();
    open_live_log(&fx.work_dir, STAGE, OLD_JOB, "acceptance-1")
        .unwrap()
        .write_all(b"still running\n")
        .unwrap();

    let text = pending_report(&fx, &record);

    let wait = format!(" (queued {}), 1 criteria done.", format_elapsed(40));
    assert!(text.contains(": running 1m"), "{text}");
    assert!(text.contains(&wait), "{text}");
    assert!(
        text.contains("acceptance-1 is running; log so far: "),
        "{text}"
    );
    assert!(!text.contains("The last finished"), "{text}");
}

#[test]
fn a_queued_job_reports_that_it_has_not_started() {
    let fx = fixture();
    let mut record = fx.job(OLD_JOB, JobState::Queued, &["r1"]);
    record.queued_at = ago(90);

    let text = pending_report(&fx, &record);

    assert!(text.contains(": queued 1m3"), "{text}");
    assert!(text.contains("s, not started yet."), "{text}");
    assert!(!text.contains("criteria done"), "{text}");
}

#[test]
fn an_earlier_finished_run_of_the_kind_is_named_with_its_duration() {
    let fx = fixture();
    let mut earlier = fx.job(EARLIER_JOB, JobState::Failed, &[]);
    let started = ago(500);
    earlier.started_at = Some(started);
    earlier.finished_at = Some(started + chrono::Duration::seconds(75));
    save_current(&fx.work_dir, &earlier).unwrap();

    let text = pending_report(&fx, &running_job(&fx));

    let line = format!(
        "The last finished check run of this stage took {}.",
        format_elapsed(75)
    );
    assert!(text.contains(&line), "{text}");
}

/// Criterion `label` failing with its log `bytes` saved in the job directory.
fn failing(fx: &Fx, label: &str, summary: &str, bytes: &[u8]) -> CriterionOutcome {
    // The job record makes the job directory the log is written into.
    let job = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    save_current(&fx.work_dir, &job).unwrap();
    let log = save_criterion_log(&fx.work_dir, STAGE, OLD_JOB, label, bytes).unwrap();
    outcome(label, false, summary, Some(log))
}

/// Request a `kind` job, finish it as failed with `criteria` and report it.
fn failed_report(fx: &Fx, kind: JobKind, criteria: Vec<CriterionOutcome>) -> String {
    let site = || WaitSite {
        kind,
        ..fx.site(Duration::ZERO, false)
    };
    let mut relay = |_: &HostJobRequest| Ok("r1".to_string());
    wait_or_request(&site(), &mut relay, &mut Vec::new()).unwrap();
    let job = JobRecord {
        kind,
        ..fx.job(OLD_JOB, JobState::Failed, &["r1"])
    };
    save_current(&fx.work_dir, &job).unwrap();
    save_result(&fx.work_dir, STAGE, &result(&job, criteria)).unwrap();
    let mut out = Vec::new();
    wait_or_request(&site(), &mut relay, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// A 40 KiB log of short lines from `FIRST-LINE` to `ASSERT-LAST`.
fn long_log() -> Vec<u8> {
    let mut text = "FIRST-LINE\n".to_string();
    while text.len() < 40 * 1024 {
        text.push_str("output line with some ordinary text in it\n");
    }
    text.push_str("ASSERT-LAST\n");
    text.into_bytes()
}

#[test]
fn a_long_acceptance_log_prints_its_head_and_its_tail() {
    let fx = fixture();
    let failure = failing(&fx, "acceptance-0", "SUMMARY first", &long_log());

    let text = failed_report(&fx, JobKind::Check, vec![failure]);

    assert!(text.contains("SUMMARY first"), "{text}");
    assert!(text.contains("FIRST-LINE"), "{text}");
    assert!(text.contains("ASSERT-LAST"), "{text}");
    assert!(text.contains("bytes omitted"), "{text}");
}

#[test]
fn the_fourth_long_failure_prints_only_its_first_line_and_log_path() {
    let fx = fixture();
    let failures = (0..4)
        .map(|index| {
            let summary = format!("SUMMARY-{index} first\nSUMMARY-{index} second");
            failing(&fx, &format!("acceptance-{index}"), &summary, &long_log())
        })
        .collect();

    let text = failed_report(&fx, JobKind::Check, failures);

    assert_eq!(text.matches("ASSERT-LAST").count(), 3, "{text}");
    assert!(text.contains("SUMMARY-2 second"), "{text}");
    assert!(text.contains("SUMMARY-3 first\n    full log: /"), "{text}");
    assert!(!text.contains("SUMMARY-3 second"), "{text}");
    assert!(text.contains("acceptance-3.log"), "{text}");
}

#[test]
fn a_multi_byte_character_at_both_cut_points_does_not_panic() {
    let fx = fixture();
    let log = "\u{20ac}".repeat(14_000);
    let failure = failing(&fx, "acceptance-0", "SUMMARY", log.as_bytes());

    let text = failed_report(&fx, JobKind::Check, vec![failure]);

    assert!(text.contains("bytes omitted"), "{text}");
    assert!(text.contains('\u{20ac}'), "{text}");
}

/// The report of a failed `kind` run for a stage that already counts `counted`
/// failed runs from another job with another fingerprint.
fn run_limit_report(kind: JobKind, counted: u32) -> String {
    let fx = fixture();
    let mut stage = Stage {
        id: STAGE.into(),
        ..Stage::default()
    };
    stage.retry.failed_runs = counted;
    stage.retry.failed_runs_fingerprint = Some("another failure".into());
    stage.retry.failed_runs_job = Some(EARLIER_JOB.into());
    save_stage(&stage, &fx.work_dir).unwrap();
    let failure = outcome("acceptance-0", false, RUNNER_SUMMARY, None);
    failed_report(&fx, kind, vec![failure])
}

#[test]
fn a_failed_completion_warns_at_seven_and_stops_at_eight_counted_runs() {
    let six = run_limit_report(JobKind::Complete, 5);
    let seven = run_limit_report(JobKind::Complete, 6);
    let eight = run_limit_report(JobKind::Complete, 7);

    assert!(!six.contains("Run limit:"), "{six}");
    let warning = "Run limit: this failed completion run is counted 7 of 8";
    assert!(seven.contains(warning), "{seven}");
    let parked = "Run limit: 8 of 8 failed runs counted";
    assert!(eight.contains(parked), "{eight}");
}

#[test]
fn an_uncounted_check_run_prints_no_run_limit() {
    for counted in [6, 7] {
        let text = run_limit_report(JobKind::Check, counted);
        assert!(!text.contains("Run limit:"), "{text}");
    }
}

#[test]
fn a_long_check_message_keeps_its_last_line_and_is_logged_whole() {
    let fx = fixture();
    let message = format!("{}ASSERT-LAST", "a diagnostic line\n".repeat(1200));
    assert!(message.len() > 20 * 1024);
    let whole = format!("\u{2717} wiring: {message}");
    let checked = Err(anyhow::anyhow!(message));
    let (summarized, output) = check_outcome("wiring", &checked);
    save_current(&fx.work_dir, &fx.job(OLD_JOB, JobState::Running, &[])).unwrap();
    let progress = Progress::new(&fx.work_dir, STAGE, OLD_JOB);

    progress.record(summarized, output);

    progress.take_failure().unwrap();
    let recorded = progress.take_outcomes().remove(0);
    assert!(recorded.summary.ends_with("ASSERT-LAST"));
    assert!(recorded.summary.contains("bytes omitted"));
    assert_eq!(recorded.log.as_deref(), Some("wiring.log"));
    let dir = job_dir(&fx.work_dir, STAGE, OLD_JOB).unwrap();
    let logged = std::fs::read_to_string(dir.join("wiring.log")).unwrap();
    assert_eq!(logged, whole);
}
