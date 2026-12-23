//! Reviews of one stage's pass (common.md DP6).

use std::collections::HashSet;
use std::path::Path;

use super::ports::UnitPorts;
use super::stage_pass::warn_once;
use crate::models::review::OpenFinding;
use crate::models::stage::Stage;
use crate::units::attempt::{self, ReviewBrief};
use crate::units::decide::reviews;
use crate::units::queue::{QueueEntry, UnitQueue};
use crate::utils::text::single_line;
use crate::verify::review::store;

/// Queues the scoped review of each writer entry in `passed`, then the one
/// unscoped review when it is due. A review whose brief cannot be written is not
/// queued: the unscoped one covers a scoped one, and is tried again next tick.
pub(super) fn queue_reviews(
    ports: &dyn UnitPorts,
    warned: &mut HashSet<String>,
    work_dir: &Path,
    stage: &Stage,
    queue: &mut UnitQueue,
    passed: &[String],
) {
    let mut pass = ReviewPass {
        ports,
        warned,
        work_dir,
        stage,
        changed: None,
    };
    pass.queue_scoped(queue, passed);
    pass.queue_unscoped(queue);
}

struct ReviewPass<'a> {
    ports: &'a dyn UnitPorts,
    warned: &'a mut HashSet<String>,
    work_dir: &'a Path,
    stage: &'a Stage,
    /// The stage's changed paths, read when the first brief needs them; the
    /// inner None records that they cannot be read.
    changed: Option<Option<Vec<String>>>,
}

impl ReviewPass<'_> {
    fn queue_scoped(&mut self, queue: &mut UnitQueue, passed: &[String]) {
        // After the unscoped review the stage session runs its own.
        if passed.is_empty() || queue.unscoped_review_queued {
            return;
        }
        let due = match self.ports.due_files(self.work_dir, self.stage) {
            Ok(due) => due,
            Err(error) => {
                self.warn(
                    "due-files",
                    &format!("cannot read the due files: {error:#}"),
                );
                return;
            }
        };
        let writers: Vec<QueueEntry> = queue
            .units
            .iter()
            .filter(|entry| entry.is_writer() && passed.contains(&entry.id))
            .cloned()
            .collect();
        for writer in writers {
            if let Some(review) = reviews::scoped_review(queue, &writer, &due) {
                let family = self.family(&writer);
                let brief = ReviewBrief {
                    unit_id: Some(writer.id),
                    family,
                    ..self.brief(&review)
                };
                self.push(queue, review, &brief);
            }
        }
    }

    fn queue_unscoped(&mut self, queue: &mut UnitQueue) {
        let Some(review) = reviews::unscoped_review(queue) else {
            return;
        };
        let brief = ReviewBrief {
            family: self.families(queue),
            stray: self.stray(queue),
            ..self.brief(&review)
        };
        if self.push(queue, review, &brief) {
            queue.unscoped_review_queued = true;
        }
    }

    /// What every review brief of the stage holds.
    fn brief(&mut self, review: &QueueEntry) -> ReviewBrief {
        let acceptance = self.stage.acceptance.iter();
        ReviewBrief {
            review_id: review.id.clone(),
            scope: review.scope.clone(),
            description: self.stage.description.clone(),
            acceptance: acceptance
                .map(|check| check.command().to_string())
                .collect(),
            open_findings: self.open_findings(review.scope.as_deref()),
            ..ReviewBrief::default()
        }
    }

    /// Writes the brief and queues the review; false when the brief cannot be written.
    fn push(&mut self, queue: &mut UnitQueue, mut review: QueueEntry, brief: &ReviewBrief) -> bool {
        let path = match attempt::write_review_brief(self.work_dir, &self.stage.id, brief) {
            Ok(path) => path.display().to_string(),
            Err(error) => {
                self.warn(
                    &format!("{}/brief", review.id),
                    &format!("cannot write the brief of '{}': {error:#}", review.id),
                );
                return false;
            }
        };
        review.brief.clone_from(&path);
        review.plan_brief = path;
        queue.units.push(review);
        true
    }

    /// The open findings the review may close: those on its scope, or all.
    fn open_findings(&mut self, scope: Option<&[String]>) -> Vec<String> {
        let open = store::open_findings(self.work_dir, &self.stage.id).unwrap_or_else(|error| {
            let text =
                format!("review briefs name no open finding, they cannot be read: {error:#}");
            self.warn("open-findings", &text);
            Vec::new()
        });
        open.iter()
            .filter(|open| scope.is_none_or(|files| files.contains(&open.finding.file)))
            .map(finding_line)
            .collect()
    }

    /// What the subagents of the entry's native attempts did, whatever lane it
    /// passed on: a unit that ended on Claude may hold their work.
    fn family(&mut self, entry: &QueueEntry) -> Option<String> {
        let changed: Vec<String> = self
            .changed()
            .unwrap_or_default()
            .iter()
            .filter(|path| reviews::owned(&entry.owns, path))
            .cloned()
            .collect();
        self.ports
            .family_record(self.work_dir, self.stage, entry, &changed)
    }

    /// Every writer's family record: a unit with no scoped review is reviewed there alone.
    fn families(&mut self, queue: &UnitQueue) -> Option<String> {
        let writers = queue.units.iter().filter(|entry| entry.is_writer());
        let records: Vec<String> = writers
            .filter_map(|entry| {
                let record = self.family(entry)?;
                Some(format!("Unit {}:\n{record}", entry.id))
            })
            .collect();
        (!records.is_empty()).then(|| records.join("\n\n"))
    }

    /// Computed afresh: the saved list may be absent or old. It stands in only
    /// when the changed paths cannot be read.
    fn stray(&mut self, queue: &UnitQueue) -> Vec<String> {
        if let Some(changed) = self.changed() {
            return reviews::stray_paths(queue, changed);
        }
        attempt::load_stray(self.work_dir, &self.stage.id).unwrap_or_else(|error| {
            self.warn(
                "stray-list",
                &format!("cannot read the stray paths: {error:#}"),
            );
            Vec::new()
        })
    }

    /// None when they cannot be read.
    fn changed(&mut self) -> Option<&[String]> {
        if self.changed.is_none() {
            let read = self.ports.changed_paths(self.work_dir, self.stage);
            let read = read.map_err(|error| {
                self.warn(
                    "changed",
                    &format!("cannot read the changed paths: {error:#}"),
                );
            });
            self.changed = Some(read.ok());
        }
        self.changed.as_ref()?.as_deref()
    }

    fn warn(&mut self, key: &str, message: &str) {
        let key = format!("{}/reviews/{key}", self.stage.id);
        let message = format!("stage '{}': {message}", self.stage.id);
        warn_once(self.warned, key, &message);
    }
}

fn finding_line(open: &OpenFinding) -> String {
    let finding = &open.finding;
    single_line(&format!(
        "{} ({}) {}:{}: {}",
        open.id, finding.severity, finding.file, finding.line, finding.claim
    ))
}

#[cfg(test)]
#[path = "review_pass_tests.rs"]
mod tests;
