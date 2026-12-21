//! Held-completion texts of the verdict wait.

use std::path::Path;

use crate::host_verify::{store, JobKind};

/// The `pending` paragraph printed while the daemon runs a held stage's
/// completion after every dispute of the round has a verdict.
pub(super) fn completion_pending(work_dir: &Path, stage_id: &str, secs: u64) -> String {
    let job = match store::load_current(work_dir, stage_id) {
        Ok(Some(record)) if record.kind == JobKind::VerdictComplete => {
            format!(" (host job {})", record.id)
        }
        _ => String::new(),
    };
    format!(
        "pending: every dispute of stage {stage_id} has a verdict and the daemon runs the \
         stage's completion{job}. This session is kept while it runs. Run `loom stage verdict \
         {stage_id} --wait {secs}` again now, in the foreground; do not end your turn. A passed \
         completion completes the stage; a failed one resumes this session with its failures."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pending_text_names_the_wait_command_and_says_the_session_is_kept() {
        let temp = tempfile::tempdir().unwrap();
        let text = completion_pending(temp.path(), "stage-a", 540);
        assert!(text.contains("the daemon runs the stage's completion"));
        assert!(text.contains("This session is kept while it runs"));
        assert!(text.contains("loom stage verdict stage-a --wait 540"));
        assert!(!text.contains("(host job "));
    }
}
