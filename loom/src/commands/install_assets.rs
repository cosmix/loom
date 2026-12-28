//! Install loom's embedded assets into the Claude, Codex and agy configuration trees.

use anyhow::Result;
use colored::Colorize;
use std::path::Path;

use crate::assets::install::{default_paths, install_all, InstallReport};
use crate::fs::permissions::AGY_HOOK_SUMMARY;
use crate::skills::SkillLayout;

/// Install into `~/.claude`, `~/.codex` and `~/.gemini`, the only roots Claude
/// Code, Codex and agy read assets from: choose the skill layout, install, and print a
/// summary.
pub fn execute(skills: Option<SkillLayout>) -> Result<()> {
    let paths = default_paths()?;
    let layout = resolve_layout(&paths.claude_dir, skills);
    let report = install_all(&paths, layout, true)?;
    print_summary(&report);
    Ok(())
}

/// Select an explicit layout or preserve the layout of an existing tree.
fn resolve_layout(claude_dir: &Path, skills: Option<SkillLayout>) -> Option<SkillLayout> {
    match skills {
        Some(layout) => Some(layout),
        None if !claude_dir.join("loom-install.toml").exists()
            && !claude_dir.join("skills").exists() =>
        {
            Some(SkillLayout::Core)
        }
        None => None,
    }
}

/// Print the installation counts and every backup path created by the placer.
fn print_summary(report: &InstallReport) {
    crate::utils::print_logo_header("Install Assets");
    let layout = match report.layout {
        SkillLayout::Core => "core",
        SkillLayout::All => "all",
    };
    println!("  {} agents: {}", "✓".green(), report.agents);
    println!("  {} commands: {}", "✓".green(), report.commands);
    for path in &report.pruned_agents {
        println!("  {} removed stale agent: {}", "✓".green(), path.display());
    }
    println!("  {} Claude hooks updated: {}", "✓".green(), report.hooks);
    println!(
        "  {} Codex hooks updated: {} (review changes with /hooks)",
        "✓".green(),
        report.codex_hooks
    );
    println!(
        "  {} agy hooks updated: {} in {}",
        "✓".green(),
        report.agy_hooks.scripts,
        report.agy_hooks.hooks_file.display()
    );
    println!("    agy gets {AGY_HOOK_SUMMARY}");
    for (client, skills) in [
        ("Claude", report.claude_skills),
        ("Codex", report.codex_skills),
        ("agy", report.agy_skills),
    ] {
        println!(
            "  {} {client} skills: {} resident, {} catalogued ({layout})",
            "✓".green(),
            skills.resident,
            skills.catalogued
        );
    }
    for backup in &report.backups {
        println!("  {} backup: {}", "✓".green(), backup.display());
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_layout;
    use crate::skills::SkillLayout;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn resolve_layout_defaults_to_core_on_a_fresh_tree() {
        let temp = TempDir::new().unwrap();
        assert_eq!(resolve_layout(temp.path(), None), Some(SkillLayout::Core));
    }

    #[test]
    fn resolve_layout_returns_none_when_a_tree_already_exists() {
        let temp = TempDir::new().unwrap();
        fs::create_dir_all(temp.path().join("skills")).unwrap();
        assert_eq!(resolve_layout(temp.path(), None), None);
    }

    #[test]
    fn resolve_layout_honours_an_explicit_flag() {
        let temp = TempDir::new().unwrap();
        assert_eq!(
            resolve_layout(temp.path(), Some(SkillLayout::All)),
            Some(SkillLayout::All)
        );
    }
}
