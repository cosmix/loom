//! Export the statistics of finished plans using closed sets of labels.

use std::path::Path;

use crate::plan_stats::{loom_home, scan_archive};
use crate::user_config::UserConfig;

use self::types::{ExportArchive, ExportPlan, Exporter, StatsExport, FORMAT_VERSION};

mod convert;
mod types;
mod write;

// Keep this equal to global_stats::MAX_PLANS. If either changes, consider changing both.
const EXPORT_MAX_PLANS: usize = 1000;

/// Read the user's archive, write the export to `out`, and print the summary.
pub fn export_stats(out: &Path) -> anyhow::Result<()> {
    let home = loom_home()?;
    let ceiling = u64::from(UserConfig::load().ceiling_check_commands());
    let archive = export_from(&home, out, convert::exporter(ceiling))?;
    for line in summary_lines(&archive, out) {
        println!("{line}");
    }
    Ok(())
}

fn export_from(home: &Path, out: &Path, exporter: Exporter) -> anyhow::Result<ExportArchive> {
    let export = build_export(home, exporter, EXPORT_MAX_PLANS);
    write::write_export(out, &export)?;
    Ok(export.archive)
}

fn build_export(home: &Path, exporter: Exporter, limit: usize) -> StatsExport {
    let scan = scan_archive(home, limit);
    let mut plans: Vec<_> = scan.records.iter().map(convert::plan).collect();
    sort_plans(&mut plans);
    StatsExport {
        format_version: FORMAT_VERSION,
        exporter,
        archive: ExportArchive {
            plans: plans.len() as u64,
            skipped: u64::from(scan.unreadable)
                + u64::from(scan.oversize)
                + u64::from(scan.unsupported),
            truncated: scan.truncated,
        },
        plans,
    }
}

fn sort_plans(plans: &mut [ExportPlan]) {
    // The archive uses newest-first file names. Sort by exported content to drop that chronology.
    plans.sort_by_cached_key(|plan| {
        (
            plan.wall_secs,
            plan.execution_secs,
            plan.stages.len(),
            serde_json::to_string(plan).unwrap_or_default(),
        )
    });
}

fn summary_lines(archive: &ExportArchive, out: &Path) -> Vec<String> {
    let plans = if archive.plans == 1 { "plan" } else { "plans" };
    let mut lines = vec![format!(
        "Wrote {} {plans} to {}",
        archive.plans,
        out.display()
    )];
    if archive.skipped > 0 {
        let files = if archive.skipped == 1 {
            "file"
        } else {
            "files"
        };
        lines.push(format!(
            "Skipped {} archive {files} this build cannot read",
            archive.skipped
        ));
    }
    if archive.truncated {
        lines.push(format!(
            "Read only the newest {EXPORT_MAX_PLANS} plans; older ones are not in the file"
        ));
    }
    lines.push(
        "The file holds counts, durations and labels from fixed lists and nothing else; loom sends nothing, send it yourself if you choose."
            .to_owned(),
    );
    lines
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod tests;
