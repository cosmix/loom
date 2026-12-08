//! Usage across every project on the machine, read from the loom user directory: the
//! plan archive, each project's quota history and each project's summary cost ledger.
//!
//! Nothing here follows a link below the loom user directory, and nothing fails: an input
//! that cannot be read is counted in `skipped` or left out.

mod digest;
mod quota;
mod upkeep;
mod wire;
mod working;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod tests;

use std::fs::File;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use chrono::Utc;

use crate::fs::safe_read::{list_dir_no_follow, EntryKind};
use crate::plan_stats::{read_archived, scan_archive, PlanStatsRecord};

pub use wire::GlobalStats;
use wire::Skipped;

/// The `schema_version` of [`GlobalStats`].
const SCHEMA_VERSION: u32 = 1;
/// Most archived plans one payload carries.
pub const MAX_PLANS: usize = 1000;
/// Most project directories one payload reads.
const MAX_PROJECT_DIRS: usize = 4096;

/// One project's planning directory, `<home>/plan/<project key>`.
struct ProjectDir {
    name: String,
    path: PathBuf,
}

/// Reads the three stores under `home` and returns the page's dataset.
/// Never fails: an input that cannot be read is counted in `skipped`.
pub fn collect_global_stats(home: &Path) -> GlobalStats {
    let scan = scan_archive(home, MAX_PLANS);
    let digests = digest::plan_digests(scan.records);
    let projects = project_dirs(home);
    GlobalStats {
        schema_version: SCHEMA_VERSION,
        generated_at: Utc::now(),
        plans: digests.plans,
        truncated: scan.truncated,
        skipped: Skipped {
            unreadable: scan.unreadable,
            oversize: scan.oversize.saturating_add(digests.over_hours),
            unsupported: scan.unsupported,
            working: digests.working_left_out,
        },
        quota: quota::series(&projects),
        upkeep: upkeep::rows(&projects),
    }
}

/// One archived record by id. `None` unless `plan_id` is 1 to 128 characters of
/// `[A-Za-z0-9_-]` AND a record with exactly that id exists and parses.
pub fn plan_record(home: &Path, plan_id: &str) -> Option<PlanStatsRecord> {
    read_archived(home, plan_id)
}

/// The real directories below `<home>/plan`, by name. The home itself may be a link;
/// `plan` and its entries may not.
fn project_dirs(home: &Path) -> Vec<ProjectDir> {
    let Ok(home_dir) = File::open(home) else {
        return Vec::new();
    };
    let entries = match list_dir_no_follow(&OwnedFd::from(home_dir), Path::new("plan")) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::debug!("cannot list the planning directories: {error:#}");
            return Vec::new();
        }
    };
    let mut names: Vec<String> = entries
        .into_iter()
        .filter(|(_, kind)| *kind == EntryKind::Directory)
        .filter_map(|(name, _)| name.into_string().ok())
        .collect();
    names.sort_unstable();
    names.truncate(MAX_PROJECT_DIRS);
    let root = home.join("plan");
    names
        .into_iter()
        .map(|name| ProjectDir {
            path: root.join(&name),
            name,
        })
        .collect()
}
