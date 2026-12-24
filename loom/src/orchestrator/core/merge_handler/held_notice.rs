use std::mem::{discriminant, Discriminant};
use std::time::{Duration, Instant};

use crate::git::MergeBlock;
use crate::models::stage::StageStatus;
use crate::orchestrator::core::{clear_status_line, Orchestrator};
use crate::orchestrator::notify::send_desktop_notification;
use crate::utils::truncate;

const HELD_MERGE_NOTICE_AFTER: Duration = Duration::from_secs(10 * 60);

/// The notice's length cap: a block may name thousands of paths, and one
/// oversized argument makes the desktop notifier fail to start.
const HELD_NOTICE_CHARS: usize = 300;

fn held_notice_body(stage_id: &str, block: &MergeBlock) -> String {
    truncate(&format!("Stage {stage_id}: {block}"), HELD_NOTICE_CHARS)
}

pub(in crate::orchestrator::core) struct HeldMerge {
    kind: Discriminant<MergeBlock>,
    since: Instant,
    told: bool,
}

impl Orchestrator {
    pub(super) fn notice_held_merge(&mut self, stage_id: &str, now: Instant) -> bool {
        let Ok(stage) = self.load_stage(stage_id) else {
            return false;
        };
        let target = self.target_branch();
        let block = stage
            .merge
            .block
            .clone()
            .map(|block| block.under_hold(&target, self.target_hold.as_ref()))
            .filter(|block| stage.status == StageStatus::MergeBlocked && block.needs_operator());
        let Some(block) = block else {
            self.held_merges.remove(stage_id);
            return false;
        };
        let kind = discriminant(&block);
        let held = self
            .held_merges
            .entry(stage_id.to_owned())
            .or_insert(HeldMerge {
                kind,
                since: now,
                told: false,
            });
        if held.kind != kind {
            *held = HeldMerge {
                kind,
                since: now,
                told: false,
            };
        }
        if held.told || now.saturating_duration_since(held.since) < HELD_MERGE_NOTICE_AFTER {
            return false;
        }
        held.told = true;
        let body = held_notice_body(stage_id, &block);
        clear_status_line();
        eprintln!("{body}");
        send_desktop_notification("Merge needs operator attention", &body);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_path_list_gives_a_bounded_body() {
        let paths = (0..4000).map(|n| format!("src/module/generated_{n}.txt"));
        let block = MergeBlock::UncommittedOverlap {
            paths: paths.collect(),
        };

        let body = held_notice_body("s", &block);

        assert_eq!(body.chars().count(), HELD_NOTICE_CHARS, "{body}");
        assert!(body.starts_with("Stage s: uncommitted changes"), "{body}");
    }
}
