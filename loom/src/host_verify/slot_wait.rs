//! What one job waited for a check slot.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{store, test_jobs, JobKind};

pub const SLOT_WAIT_FILE: &str = "slot-wait.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotWait {
    pub waited_ms: u64,
    pub waiting_since: Option<DateTime<Utc>>,
}

impl SlotWait {
    /// `waited_ms`, plus `now - waiting_since` when a command waits now (never negative).
    pub fn total(&self, now: DateTime<Utc>) -> Duration {
        let ongoing = self
            .waiting_since
            .and_then(|since| now.signed_duration_since(since).to_std().ok())
            .unwrap_or(Duration::ZERO);
        Duration::from_millis(self.waited_ms).saturating_add(ongoing)
    }
}

impl From<&crate::verify::criteria::slots::WaitState> for SlotWait {
    fn from(state: &crate::verify::criteria::slots::WaitState) -> Self {
        Self {
            waited_ms: u64::try_from(state.waited.as_millis()).unwrap_or(u64::MAX),
            waiting_since: state.waiting_since,
        }
    }
}

pub fn save_slot_wait(
    work_dir: &Path,
    kind: JobKind,
    stage_id: &str,
    job_id: &str,
    wait: &SlotWait,
) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(wait).context("cannot encode slot wait")?;
    match kind {
        JobKind::Test => {
            test_jobs::save_job_file(work_dir, stage_id, job_id, SLOT_WAIT_FILE, &bytes)
        }
        JobKind::Check | JobKind::Complete | JobKind::VerdictComplete | JobKind::Freeze => {
            store::save_job_file(work_dir, stage_id, job_id, SLOT_WAIT_FILE, &bytes)
        }
    }
}

pub fn load_slot_wait(
    work_dir: &Path,
    kind: JobKind,
    stage_id: &str,
    job_id: &str,
) -> Result<Option<SlotWait>> {
    let bytes = match kind {
        JobKind::Test => test_jobs::load_job_file(work_dir, stage_id, job_id, SLOT_WAIT_FILE),
        JobKind::Check | JobKind::Complete | JobKind::VerdictComplete | JobKind::Freeze => {
            store::load_job_file(work_dir, stage_id, job_id, SLOT_WAIT_FILE)
        }
    }?;
    bytes
        .map(|bytes| serde_json::from_slice(&bytes).context("malformed slot-wait.json"))
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_verify::new_job_id;

    const STAGE: &str = "stage-a";

    #[test]
    fn a_gate_job_round_trips_its_slot_wait() {
        let root = tempfile::tempdir().unwrap();
        let job = new_job_id();
        let wait = SlotWait {
            waited_ms: 17,
            waiting_since: Some(Utc::now()),
        };
        save_slot_wait(root.path(), JobKind::Check, STAGE, &job, &wait).unwrap();
        assert_eq!(
            load_slot_wait(root.path(), JobKind::Check, STAGE, &job).unwrap(),
            Some(wait)
        );
        assert!(root
            .path()
            .join("verification")
            .join(STAGE)
            .join(job)
            .join(SLOT_WAIT_FILE)
            .is_file());
    }

    #[test]
    fn a_test_job_round_trips_its_slot_wait() {
        let root = tempfile::tempdir().unwrap();
        let job = new_job_id();
        let wait = SlotWait {
            waited_ms: 25,
            waiting_since: None,
        };
        save_slot_wait(root.path(), JobKind::Test, STAGE, &job, &wait).unwrap();
        assert_eq!(
            load_slot_wait(root.path(), JobKind::Test, STAGE, &job).unwrap(),
            Some(wait)
        );
        let stage = root.path().join("verification").join(STAGE);
        assert!(stage
            .join("tests")
            .join(&job)
            .join(SLOT_WAIT_FILE)
            .is_file());
        assert!(!stage.join(job).exists());
    }

    #[test]
    fn an_absent_file_is_none() {
        let root = tempfile::tempdir().unwrap();
        let job = new_job_id();
        for kind in [JobKind::Check, JobKind::Test] {
            assert_eq!(
                load_slot_wait(root.path(), kind, STAGE, &job).unwrap(),
                None
            );
        }
    }

    #[test]
    fn a_file_that_does_not_parse_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let job = new_job_id();
        store::save_job_file(root.path(), STAGE, &job, SLOT_WAIT_FILE, b"not json").unwrap();
        assert!(load_slot_wait(root.path(), JobKind::Check, STAGE, &job).is_err());
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let job = new_job_id();
        let bytes = br#"{"waited_ms":0,"waiting_since":null,"unexpected":true}"#;
        test_jobs::save_job_file(root.path(), STAGE, &job, SLOT_WAIT_FILE, bytes).unwrap();
        assert!(load_slot_wait(root.path(), JobKind::Test, STAGE, &job).is_err());
    }

    #[test]
    fn total_adds_ongoing_wait_and_never_goes_negative() {
        let now = Utc::now();
        let idle = SlotWait {
            waited_ms: 400,
            waiting_since: None,
        };
        assert_eq!(idle.total(now), Duration::from_millis(400));

        let active = SlotWait {
            waited_ms: 400,
            waiting_since: Some(now - chrono::Duration::milliseconds(250)),
        };
        assert_eq!(active.total(now), Duration::from_millis(650));

        let clock_step = SlotWait {
            waited_ms: 400,
            waiting_since: Some(now + chrono::Duration::seconds(5)),
        };
        assert_eq!(clock_step.total(now), Duration::from_millis(400));
    }

    #[test]
    fn a_wait_state_converts_to_slot_wait() {
        let since = Utc::now();
        let state = crate::verify::criteria::slots::WaitState {
            waited: Duration::from_millis(1_250),
            waiting_since: Some(since),
        };
        assert_eq!(
            SlotWait::from(&state),
            SlotWait {
                waited_ms: 1_250,
                waiting_since: Some(since),
            }
        );
    }
}
