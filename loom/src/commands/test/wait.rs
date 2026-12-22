//! Poll `.loom-test/` (and the state root when readable) for a test job answer.

use std::os::unix::io::OwnedFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};

use super::request::{is_regular_single_link, open_request_dir_fd, read_regular_single_link};
use crate::fs::safe_read::open_regular_no_follow;
use crate::git::worktree::TEST_REQUEST_DIR;
use crate::host_verify::store::VERIFICATION_DIR;
use crate::host_verify::test_jobs::wire::{self, ClaimNote};
use crate::host_verify::test_jobs::{
    load_record, load_result, TestResult, TestState, LOG_FILE, TESTS_DIR,
};
use crate::validation::{lower_hex, validate_id};

pub(crate) const WAIT_BUDGET: Duration = Duration::from_secs(100);
const CLAIM_GRACE: Duration = Duration::from_secs(20);
const POLL_INTERVAL: Duration = Duration::from_secs(1);

const CLAIM_MAX_BYTES: usize = 4 * 1024;
const UNCLAIMED_NOTE: &str = "no daemon claimed the request within 20 s; is loom run active?";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answer {
    Ended {
        id: String,
        result: TestResult,
        requested_at: Option<DateTime<Utc>>,
        log: Option<String>,
    },
    Pending {
        id: String,
        note: Option<String>,
    },
}

/// Wait up to `budget` for request `id` to end, polling once a second and
/// returning `Pending` after 20 s if no daemon claims it.
pub(crate) fn await_answer(root: &Path, id: &str, budget: Duration) -> Answer {
    await_answer_with(root, id, budget, CLAIM_GRACE, POLL_INTERVAL)
}

pub(crate) fn await_answer_with(
    root: &Path,
    id: &str,
    budget: Duration,
    grace: Duration,
    poll: Duration,
) -> Answer {
    if !lower_hex(id, &[32]) {
        return Answer::Pending {
            id: id.to_string(),
            note: None,
        };
    }
    let started = Instant::now();
    loop {
        if let Some(answer) = try_read_answer(root, id) {
            return answer;
        }
        let claimed = is_claimed_or_answered(root, id);
        let elapsed = started.elapsed();
        if !claimed && elapsed >= grace {
            return Answer::Pending {
                id: id.to_string(),
                note: Some(UNCLAIMED_NOTE.to_string()),
            };
        }
        if elapsed >= budget {
            return Answer::Pending {
                id: id.to_string(),
                note: None,
            };
        }
        let deadline = if claimed { budget } else { budget.min(grace) };
        let remaining = deadline.saturating_sub(elapsed);
        std::thread::sleep(poll.min(remaining));
    }
}

fn try_read_answer(root: &Path, id: &str) -> Option<Answer> {
    let dir_fd = open_request_dir_fd(root).ok()?;
    let bytes = read_regular_single_link(&dir_fd, &wire::result_name(id), wire::MAX_REQUEST_BYTES)
        .ok()??;
    let published: TestResult = serde_json::from_slice(&bytes).ok()?;
    let claim = read_valid_claim(&dir_fd, id);
    let (result, auth_log) = resolve_authoritative(root, id, claim.as_ref(), published);
    if matches!(result.state, TestState::Queued | TestState::Running) {
        return None;
    }
    let log = resolve_log_line(&dir_fd, id, auth_log.as_deref());
    Some(Answer::Ended {
        id: id.to_string(),
        result,
        requested_at: None,
        log,
    })
}

fn is_claimed_or_answered(root: &Path, id: &str) -> bool {
    let Ok(dir_fd) = open_request_dir_fd(root) else {
        return false;
    };
    is_regular_single_link(&dir_fd, &wire::claimed_name(id))
        || is_regular_single_link(&dir_fd, &wire::result_name(id))
}

fn read_valid_claim(dir_fd: &OwnedFd, id: &str) -> Option<ClaimNote> {
    let bytes =
        read_regular_single_link(dir_fd, &wire::claimed_name(id), CLAIM_MAX_BYTES).ok()??;
    let note: ClaimNote = serde_json::from_slice(&bytes).ok()?;
    if validate_id(&note.stage_id).is_err() || !lower_hex(&note.job_id, &[32]) {
        return None;
    }
    Some(note)
}

/// The state root's result of the job the claim note names, when that job is request `id`'s: the
/// note lies in a directory every worker writes. Otherwise the published result stands.
fn resolve_authoritative(
    root: &Path,
    id: &str,
    claim: Option<&ClaimNote>,
    published: TestResult,
) -> (TestResult, Option<PathBuf>) {
    let work_dir = root.join(".loom/work");
    if let Some(note) = claim.filter(|note| job_is_of_request(&work_dir, note, id)) {
        if let Ok(Some(auth)) = load_result(&work_dir, &note.stage_id, &note.job_id) {
            let full_log = readable_state_root_log(
                &work_dir,
                &note.stage_id,
                &note.job_id,
                auth.log.as_deref(),
            );
            return (auth, full_log);
        }
    }
    (published, None)
}

fn job_is_of_request(work_dir: &Path, note: &ClaimNote, id: &str) -> bool {
    load_record(work_dir, &note.stage_id, &note.job_id)
        .ok()
        .flatten()
        .is_some_and(|record| record.requests.iter().any(|request| request == id))
}

fn readable_state_root_log(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    declared: Option<&Path>,
) -> Option<PathBuf> {
    let declared = declared?;
    let canonical_work = work_dir.canonicalize().ok()?;
    let rel = Path::new(VERIFICATION_DIR)
        .join(stage_id)
        .join(TESTS_DIR)
        .join(job_id)
        .join(LOG_FILE);
    let rel_str = rel.to_str()?;
    open_regular_no_follow(&canonical_work, rel_str, libc::O_RDONLY)
        .ok()?
        .map(|_| declared.to_path_buf())
}

fn resolve_log_line(dir_fd: &OwnedFd, id: &str, full_log: Option<&Path>) -> Option<String> {
    if let Some(path) = full_log {
        return Some(format!("Full log: {}", path.display()));
    }
    let copy_name = wire::log_name(id);
    if is_regular_single_link(dir_fd, &copy_name) {
        return Some(format!("Log: {TEST_REQUEST_DIR}/{copy_name}"));
    }
    None
}
