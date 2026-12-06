//! What `loom docs show`, `loom docs move` and the init and run notices print.

use std::path::Path;

use colored::Colorize;

use super::MoveReport;
use crate::fs::docs_root::{DocsRoot, DocsRootResolution, DocsRootSource};

fn source_name(source: DocsRootSource) -> &'static str {
    match source {
        DocsRootSource::Tree => "tree",
        DocsRootSource::Preference => "preference",
        DocsRootSource::Adopted => "adopted",
        DocsRootSource::Default => "default",
    }
}

/// The yellow `!` line for a tree that disagrees with the explicit preference.
pub(super) fn mismatch_line(resolution: &DocsRootResolution) -> Option<String> {
    let preference = resolution
        .preference
        .as_ref()
        .filter(|_| resolution.mismatch)?;
    Some(format!(
        "{} the loom tree is under {}/ but docs.root prefers {}; run loom docs move {} to move it",
        "!".yellow().bold(),
        resolution.root.name(),
        preference.name(),
        preference.name()
    ))
}

/// The one-line note for a root adopted from an existing `doc/` or `docs/`.
pub(super) fn adopted_line(resolution: &DocsRootResolution) -> Option<String> {
    (resolution.source == DocsRootSource::Adopted).then(|| {
        format!(
            "Using the existing {}/ directory as the docs root (set docs.root to choose another)",
            resolution.root.name()
        )
    })
}

/// `loom docs show`.
pub(super) fn print_show(repo_root: &Path, resolution: &DocsRootResolution) {
    println!("root: {}", resolution.root.name());
    println!("source: {}", source_name(resolution.source));
    println!(
        "preference: {}",
        resolution
            .preference
            .as_ref()
            .map_or("unset", DocsRoot::name)
    );
    if !repo_root.join(".loom").join("work").exists() {
        println!("project tier: no workspace");
    }
    if let Some(line) = mismatch_line(resolution) {
        println!("{line}");
    }
}

/// Whether the project tier (`[docs] root` in `.loom/work/config.toml`) sets a
/// preference.
fn project_tier_sets_root(repo_root: &Path) -> bool {
    crate::fs::work_dir::config_sections::read_config(&repo_root.join(".loom").join("work"))
        .ok()
        .and_then(|doc| {
            doc.get("docs")
                .and_then(|table| table.get("root"))
                .and_then(|item| item.as_str())
                .map(|value| !value.is_empty())
        })
        .unwrap_or(false)
}

/// The report of a finished move, its warnings and the next steps.
pub(super) fn print_move(repo_root: &Path, report: &MoveReport, preference: Option<&DocsRoot>) {
    println!(
        "Moved {}/ to {}/ (staged, not committed)",
        report.from.name(),
        report.to.name()
    );
    if let Some(warning) = &report.staging_warning {
        println!("{} staging failed: {warning}", "!".yellow().bold());
    }
    if report.stale_mention_count > 0 {
        println!(
            "{} file(s) still mention {}/ and need editing by hand:",
            report.stale_mention_count,
            report.from.name()
        );
        for path in &report.stale_mentions {
            println!("  {}", path.display());
        }
        let hidden = report.stale_mention_count - report.stale_mentions.len();
        if hidden > 0 {
            println!("  ... and {hidden} more");
        }
    }
    println!("Next steps:");
    println!("  1. Commit the move before loom run: stage worktrees are cut from HEAD.");
    println!("  2. Run loom knowledge sync to re-index the knowledge under the new root.");
    if preference.is_some_and(|preferred| *preferred != report.to) {
        let scope = if project_tier_sets_root(repo_root) {
            " --project"
        } else {
            ""
        };
        println!(
            "  3. docs.root still names another root: run loom config -k docs.root {}{scope}",
            report.to.name()
        );
    }
    println!(
        "Planning sessions holding a team scope recorded under {}/ cannot resume.",
        report.from.name()
    );
}
