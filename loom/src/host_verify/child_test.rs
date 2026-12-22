//! The job child body of a test job.

use std::path::Path;

use super::{JobRecord, JobResult};

pub(crate) fn run(_work_dir: &Path, _record: &JobRecord) -> JobResult {
    todo!("replaced by stage worker-tests")
}
