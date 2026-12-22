//! Writes for a job known by its record to be a test job. They never create
//! the job directory: once it is removed, `job_rel` resolves the id to the
//! gate path, and creating that path would list the test job as a gate job.

use std::path::Path;

use anyhow::{ensure, Context, Result};

use super::{
    replace_file, save_job_file, save_result, stage_rel, validate_job_id, RESULT_FILE, STORE_FILES,
};
use crate::fs::safe_read::is_not_found;
use crate::host_verify::store_fs::open_root;
use crate::host_verify::{test_jobs, JobKind, JobRecord, JobResult};

/// [`save_result`] for the job of `record`.
pub(in crate::host_verify) fn save_record_result(
    work_dir: &Path,
    record: &JobRecord,
    result: &JobResult,
) -> Result<()> {
    if record.kind != JobKind::Test {
        return save_result(work_dir, &record.stage_id, result);
    }
    let bytes = serde_json::to_vec_pretty(result).context("cannot encode the job result")?;
    save_test_file(work_dir, record, RESULT_FILE, &bytes)
}

/// [`save_job_file`] for the job of `record`.
pub(in crate::host_verify) fn save_record_file(
    work_dir: &Path,
    record: &JobRecord,
    name: &str,
    bytes: &[u8],
) -> Result<()> {
    if record.kind != JobKind::Test {
        return save_job_file(work_dir, &record.stage_id, &record.id, name, bytes);
    }
    ensure!(!STORE_FILES.contains(&name), "{name} is a store file");
    save_test_file(work_dir, record, name, bytes)
}

/// Write `<stage>/tests/<job>/<name>`; a removed directory takes no write.
fn save_test_file(work_dir: &Path, record: &JobRecord, name: &str, bytes: &[u8]) -> Result<()> {
    validate_job_id(&record.id)?;
    let job = stage_rel(&record.stage_id)?
        .join(test_jobs::TESTS_DIR)
        .join(&record.id);
    match replace_file(&open_root(work_dir)?, &job.join(name), bytes) {
        Err(error) if is_not_found(&error) => Ok(()),
        written => written,
    }
}
