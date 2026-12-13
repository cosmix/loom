use std::path::Path;

use anyhow::Result;

use crate::host_verify::store;
use crate::models::stage::Stage;
use crate::verify::review::churn::load_review_churn;

pub(super) fn failed_runs_reason(stage: &Stage, work_dir: &Path) -> Option<String> {
    if !stage.retry.failed_runs_exhausted() {
        return None;
    }
    let job_id = stage.retry.failed_runs_job.as_deref().unwrap_or("unknown");
    let labels = store::load_result(work_dir, &stage.id, job_id)
        .ok()
        .flatten()
        .map(|result| {
            result
                .criteria
                .into_iter()
                .filter(|criterion| !criterion.passed)
                .map(|criterion| criterion.label)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|labels| !labels.is_empty())
        .unwrap_or_else(|| "unknown".into());
    let logs = store::job_dir(work_dir, &stage.id, job_id)
        .map(|dir| {
            work_dir
                .parent()
                .and_then(|parent| dir.strip_prefix(parent).ok())
                .unwrap_or(&dir)
                .display()
                .to_string()
        })
        .unwrap_or_else(|_| "unknown".into());
    Some(format!(
        "run limit: {} failed runs counted against this stage since its last release \
         (every failed completion run counts; a check run counts when its failure repeats \
         the previous failed run's); last failing criteria {labels}; last job {job_id}, \
         logs in {logs}. Fix the plan or the code, then approve (fresh session; failed-run, \
         review and dispute budgets released), force-complete or reject the review",
        stage.retry.failed_runs
    ))
}

pub(super) fn review_rounds_reason(stage: &Stage, work_dir: &Path) -> Result<Option<String>> {
    if stage.plan_version != 2 {
        return Ok(None);
    }
    let churn = load_review_churn(work_dir, &stage.id, stage.retry.review_release_at)?;
    Ok(churn.exhausted().then(|| churn.park_reason(&stage.id)))
}

#[cfg(test)]
#[path = "no_progress_tests.rs"]
mod tests;
