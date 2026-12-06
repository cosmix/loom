use std::path::Path;

use chrono::{DateTime, Utc};

use crate::native_worker::index;

#[derive(Clone)]
pub(super) struct StageThread {
    pub(super) thread_id: String,
    pub(super) observed_at: DateTime<Utc>,
    pub(super) stage_id: String,
}

#[derive(Default)]
pub(super) struct NativeThreads {
    pub(super) threads: Vec<StageThread>,
    pub(super) unreadable_files: usize,
    root_absent: bool,
}

impl NativeThreads {
    pub(super) fn load(root: Option<&Path>) -> Self {
        let Some(root) = root.filter(|path| path.is_dir()) else {
            return Self {
                root_absent: true,
                ..Self::default()
            };
        };
        let (stages, unreadable_files) = index::stages_with_errors(root);
        let mut result = Self {
            unreadable_files,
            ..Self::default()
        };
        for stage_id in stages {
            let records = index::load_stage(root, &stage_id);
            result.unreadable_files += records.unreadable_files;
            for thread in index::threads_in(&records) {
                result.threads.push(StageThread {
                    thread_id: thread.thread_id,
                    observed_at: thread.started_at,
                    stage_id: stage_id.clone(),
                });
            }
        }
        result
    }

    pub(super) fn scope_available(&self) -> bool {
        !self.root_absent && self.unreadable_files == 0
    }
}

#[cfg(test)]
#[path = "native_threads_tests.rs"]
mod tests;
