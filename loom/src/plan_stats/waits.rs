//! The waiting figure of a configuration key.

#[cfg(test)]
pub(crate) mod contract_tests;
#[cfg(test)]
mod figure_tests;
#[cfg(test)]
mod tests;

use std::fmt::Write;
use std::path::Path;

use super::record::{PlanStatsRecord, ProviderWaitStats, WaitStats};
use super::sanitize::MAX_SAFE_INTEGER;
use crate::context::untrusted::inline_safe;
use crate::user_config::workspace::Workspace;

/// Newest plans of the project the figure sums.
pub(crate) const RECENT_PLANS: usize = 20;

// Revisit this bound by adding a project filter to the archive reader when installations
// routinely archive far more than 200 plans across their projects.
const SCAN_LIMIT: usize = 200;
const CHECK_COMMANDS: &str = "ceilings.check_commands";
const CLAUDE_WORKERS: &str = "ceilings.claude_workers";
const CODEX_WORKERS: &str = "ceilings.codex_workers";
const AGY_WORKERS: &str = "ceilings.agy_workers";
const MAX_PARALLEL: &str = "ceilings.max_parallel";
const SHIFT_PERCENT: &str = "ceilings.shift_percent";
const NO_PLAN: &str = "no finished plan of this project in the statistics archive yet";
const NO_PLAN_AMONG_NEWEST: &str =
    "no finished plan of this project among the newest archived plans";

#[derive(Debug, Default, PartialEq, Eq)]
struct Waits {
    plans: usize,
    unrecorded: usize,
    jobs: u64,
    wait_secs: u64,
}

/// The text printed beside `key`, if the key has a figure and the project is known.
pub(crate) fn figure_line(key: &str, home: &Path, project: Option<&str>) -> Option<String> {
    match key {
        CHECK_COMMANDS => {
            let project = project?;
            let (waits, truncated) = scan_recent(home, project);
            Some(check_commands_line(&waits, truncated, project))
        }
        CLAUDE_WORKERS => {
            let (records, _) = recent_records(home, project?);
            provider_line("ready claude workers", &records, |w| &w.claude)
        }
        CODEX_WORKERS => {
            let (records, _) = recent_records(home, project?);
            provider_line("ready codex workers", &records, |w| &w.codex)
        }
        AGY_WORKERS => {
            let (records, _) = recent_records(home, project?);
            provider_line("ready agy workers", &records, |w| &w.agy)
        }
        MAX_PARALLEL => {
            let (records, _) = recent_records(home, project?);
            stages_line(&records)
        }
        SHIFT_PERCENT => {
            let (records, _) = recent_records(home, project?);
            shift_line(&records)
        }
        _ => None,
    }
}

/// Resolve the statistics home and workspace project for the setting surfaces.
pub(crate) fn figure_for(key: &str, workspace: Option<&Workspace>) -> Option<String> {
    let project = workspace.and_then(|w| project_of_workspace(w.root()));
    let home = super::loom_home().ok()?;
    figure_line(key, &home, project.as_deref())
}

/// The project name of the repository a `<repo>/.loom/work` directory belongs to.
pub(crate) fn project_of_workspace(work_root: &Path) -> Option<String> {
    // A linked worktree's state root is a symlink into the main repository, whose name is the
    // project's. A state root that does not exist yet is taken as written.
    let resolved = work_root.canonicalize();
    let root = resolved
        .as_deref()
        .unwrap_or(work_root)
        .parent()?
        .parent()?;
    let root = if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    };
    crate::planning::runtime::project_name(root)
        .ok()
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
fn recent(home: &Path, project: &str) -> Waits {
    scan_recent(home, project).0
}

/// The newest archived records of `project`, and whether older archive files went unread.
fn recent_records(home: &Path, project: &str) -> (Vec<PlanStatsRecord>, bool) {
    let scan = super::scan_archive(home, SCAN_LIMIT);
    // The reader cuts and cleans every record's name, so the wanted one gets the same.
    let project = inline_safe(project);
    let records = scan
        .records
        .into_iter()
        .filter(|record| record.project.as_deref() == Some(project.as_str()))
        .take(RECENT_PLANS)
        .collect();
    (records, scan.truncated)
}

/// The project's waits, and whether older archive files went unread.
fn scan_recent(home: &Path, project: &str) -> (Waits, bool) {
    let (records, truncated) = recent_records(home, project);
    let mut waits = Waits::default();
    for record in &records {
        waits.plans += 1;
        let gates = || {
            record
                .stages
                .iter()
                .filter_map(|stage| stage.gates.as_ref())
        };
        if gates().any(|gates| !gates.has_run_classes()) {
            waits.unrecorded += 1;
        }
        for gates in gates().filter(|gates| gates.has_run_classes()) {
            waits.jobs = waits.jobs.saturating_add(u64::from(gates.runs));
            let secs = u64::try_from(gates.wait_secs)
                .unwrap_or(0)
                .min(MAX_SAFE_INTEGER);
            waits.wait_secs = waits.wait_secs.saturating_add(secs);
        }
    }
    waits.wait_secs = waits.wait_secs.min(MAX_SAFE_INTEGER);
    (waits, truncated)
}

fn provider_line(
    noun: &str,
    records: &[PlanStatsRecord],
    pick: fn(&WaitStats) -> &ProviderWaitStats,
) -> Option<String> {
    let mut runs = 0usize;
    let mut limit_secs = 0u64;
    let mut limit_count = 0u64;
    let mut ceiling_secs = 0u64;
    let mut ceiling_count = 0u64;
    for waits in records.iter().filter_map(|record| record.waits.as_ref()) {
        runs += 1;
        let provider = pick(waits);
        limit_secs = limit_secs.saturating_add(provider.behind_limit.secs);
        limit_count = limit_count.saturating_add(provider.behind_limit.count);
        ceiling_secs = ceiling_secs.saturating_add(provider.behind_ceiling.secs);
        ceiling_count = ceiling_count.saturating_add(provider.behind_ceiling.count);
    }
    if runs == 0 {
        return None;
    }
    if limit_count.saturating_add(ceiling_count) == 0 {
        return Some(format!("{noun} did not wait (runs: {runs})"));
    }
    Some(format!(
        "{noun} waited {limit_secs} s behind a limit after a throttle (waits: {limit_count}) \
         and {ceiling_secs} s behind the ceiling (waits: {ceiling_count}), runs: {runs}"
    ))
}

fn stages_line(records: &[PlanStatsRecord]) -> Option<String> {
    let mut runs = 0usize;
    let mut secs = 0u64;
    let mut count = 0u64;
    for waits in records.iter().filter_map(|record| record.waits.as_ref()) {
        runs += 1;
        secs = secs.saturating_add(waits.stages.secs);
        count = count.saturating_add(waits.stages.count);
    }
    if runs == 0 {
        return None;
    }
    if count == 0 {
        return Some(format!("ready stages did not wait (runs: {runs})"));
    }
    Some(format!(
        "ready stages waited {secs} s behind the ceiling (waits: {count}), runs: {runs}"
    ))
}

fn shift_line(records: &[PlanStatsRecord]) -> Option<String> {
    let mut runs = 0usize;
    let mut totals = [[0u64; 3]; 3];
    for waits in records.iter().filter_map(|record| record.waits.as_ref()) {
        runs += 1;
        for (slot, provider) in totals
            .iter_mut()
            .zip([&waits.claude, &waits.codex, &waits.agy])
        {
            slot[0] = slot[0].saturating_add(provider.shifted_leading);
            slot[1] = slot[1].saturating_add(provider.shifted_no_room);
            slot[2] = slot[2].saturating_add(provider.shifted_unavailable);
        }
    }
    if runs == 0 {
        return None;
    }
    let providers = ["claude", "codex", "agy"];
    let reasons = [
        "on quota headroom",
        "for no room",
        "for an unavailable lane",
    ];
    let mut parts = Vec::new();
    for (provider, counts) in providers.iter().zip(totals) {
        for (reason, count) in reasons.iter().zip(counts) {
            if count > 0 {
                parts.push(format!("{count} from {provider} {reason}"));
            }
        }
    }
    if parts.is_empty() {
        return Some(format!(
            "no unit shifted to another provider (runs: {runs})"
        ));
    }
    Some(format!(
        "units shifted (runs: {runs}): {}",
        parts.join(", ")
    ))
}

fn check_commands_line(waits: &Waits, truncated: bool, project: &str) -> String {
    if waits.plans == 0 {
        let none = if truncated {
            NO_PLAN_AMONG_NEWEST
        } else {
            NO_PLAN
        };
        return none.to_string();
    }
    let span = if waits.plans == 1 {
        "the last plan".to_string()
    } else {
        format!("the last {} plans", waits.plans)
    };
    // A plan with an unrecorded stage can still contribute measurements from other stages.
    if waits.unrecorded == waits.plans && waits.jobs == 0 && waits.wait_secs == 0 {
        return format!("{span} of project {project} recorded no waits for a slot");
    }
    let jobs = if waits.jobs == 1 {
        "1 job".to_string()
    } else {
        format!("{} jobs", waits.jobs)
    };
    let mut line = format!(
        "gate jobs waited {} s for a slot over {jobs} in {span} of project {project}",
        waits.wait_secs
    );
    if waits.unrecorded > 0 {
        let _ = write!(line, " ({} of them recorded no waits)", waits.unrecorded);
    }
    line
}
