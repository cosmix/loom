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

/// The step that points `docs.root` at the new root, when the preference still
/// names another one; `--project` when the project tier holds it.
fn config_step(repo_root: &Path, to: &DocsRoot, preference: Option<&DocsRoot>) -> Option<String> {
    preference.filter(|preferred| *preferred != to)?;
    let scope = if project_tier_sets_root(repo_root) {
        " --project"
    } else {
        ""
    };
    Some(format!(
        "docs.root still names another root: run loom config -k docs.root {}{scope}",
        to.name()
    ))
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
    if let Some(step) = config_step(repo_root, &report.to, preference) {
        println!("  3. {step}");
    }
    println!(
        "Planning sessions holding a team scope recorded under {}/ cannot resume.",
        report.from.name()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> DocsRoot {
        DocsRoot::parse(name).expect("valid root")
    }

    fn resolution(
        name: &str,
        source: DocsRootSource,
        preference: Option<&str>,
        mismatch: bool,
    ) -> DocsRootResolution {
        DocsRootResolution {
            root: root(name),
            source,
            preference: preference.map(root),
            mismatch,
        }
    }

    #[test]
    fn mismatch_line_names_both_roots_and_the_command() {
        let line = mismatch_line(&resolution("doc", DocsRootSource::Tree, Some("docs"), true))
            .expect("a mismatch line");
        assert!(
            line.contains("under doc/ but docs.root prefers docs"),
            "{line}"
        );
        assert!(line.contains("loom docs move docs"), "{line}");
    }

    #[test]
    fn mismatch_line_is_absent_without_a_mismatch() {
        let agreeing = resolution("docs", DocsRootSource::Tree, Some("docs"), false);
        assert!(mismatch_line(&agreeing).is_none());
        let unset = resolution("doc", DocsRootSource::Tree, None, false);
        assert!(mismatch_line(&unset).is_none());
    }

    #[test]
    fn adopted_line_names_the_directory_for_an_adopted_root_only() {
        let line = adopted_line(&resolution("docs", DocsRootSource::Adopted, None, false))
            .expect("an adopted line");
        assert!(line.contains("existing docs/ directory"), "{line}");
        for source in [
            DocsRootSource::Tree,
            DocsRootSource::Preference,
            DocsRootSource::Default,
        ] {
            assert!(adopted_line(&resolution("doc", source, None, false)).is_none());
        }
    }

    #[test]
    fn config_step_adds_project_only_when_the_project_tier_sets_the_root() {
        let repo = tempfile::tempdir().expect("repo");
        let work = repo.path().join(".loom/work");
        std::fs::create_dir_all(&work).expect("work dir");
        let preferred = root("doc");

        let user_tier = config_step(repo.path(), &root("docs"), Some(&preferred)).expect("a step");
        assert!(
            user_tier.ends_with("loom config -k docs.root docs"),
            "{user_tier}"
        );

        std::fs::write(work.join("config.toml"), "[docs]\nroot = \"doc\"\n").expect("config");
        let project = config_step(repo.path(), &root("docs"), Some(&preferred)).expect("a step");
        assert!(
            project.ends_with("loom config -k docs.root docs --project"),
            "{project}"
        );
    }

    #[test]
    fn config_step_is_absent_when_the_preference_already_names_the_target() {
        let repo = tempfile::tempdir().expect("repo");
        assert!(config_step(repo.path(), &root("docs"), Some(&root("docs"))).is_none());
        assert!(config_step(repo.path(), &root("docs"), None).is_none());
    }
}
