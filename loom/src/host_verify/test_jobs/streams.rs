//! Whole, separate streams of host-side test jobs.

use std::path::Path;

use anyhow::Result;

use super::{load_job_file, save_job_file, MAX_LOG_BYTES};
use crate::verify::criteria::CriterionResult;

/// What a job's command printed, each stream whole.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TestStreams {
    pub stdout: String,
    pub stderr: String,
}

/// Saves both streams only when they were captured completely and fit.
pub(crate) fn save_streams(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    ran: &CriterionResult,
) -> Result<()> {
    if !ran.output_complete || ran.stdout.len() > MAX_LOG_BYTES || ran.stderr.len() > MAX_LOG_BYTES
    {
        return Ok(());
    }
    save_job_file(
        work_dir,
        stage_id,
        job_id,
        "stdout.log",
        ran.stdout.as_bytes(),
    )?;
    save_job_file(
        work_dir,
        stage_id,
        job_id,
        "stderr.log",
        ran.stderr.as_bytes(),
    )
}

/// The streams of a finished job; None when none were saved.
pub fn load_streams(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<TestStreams>> {
    let stdout = load_job_file(work_dir, stage_id, job_id, "stdout.log")?;
    let stderr = load_job_file(work_dir, stage_id, job_id, "stderr.log")?;
    Ok(match (stdout, stderr) {
        (Some(stdout), Some(stderr)) => Some(TestStreams {
            stdout: String::from_utf8_lossy(&stdout).into_owned(),
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
        }),
        _ => None,
    })
}
