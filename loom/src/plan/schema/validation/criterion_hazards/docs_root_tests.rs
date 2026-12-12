//! The plan-path hazard and the knowledge-deny lint follow the repo's docs root.

use crate::fs::docs_root::DocsRoot;
use crate::plan::schema::tests::make_stage;
use crate::plan::schema::types::AcceptanceCriterion;
use crate::plan::schema::validation::validate_structural_preflight;

use super::{scan, scan_in, Hazard};

fn docs_repo() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    std::fs::create_dir(temp.path().join("docs")).unwrap();
    temp
}

fn plan_path_warnings(command: &str, repo: &std::path::Path) -> Vec<String> {
    let mut stage = make_stage("feature", "Feature");
    stage.acceptance = vec![AcceptanceCriterion::Simple(command.to_string())];
    validate_structural_preflight(&[stage], Some(repo))
        .into_iter()
        .filter(|warning| warning.contains("plan lifecycle renames"))
        .collect()
}

#[test]
fn scan_in_flags_only_the_given_roots_plans_dir() {
    let docs = DocsRoot::parse("docs").unwrap();
    assert!(scan_in("test -f docs/plans/PLAN-x.md", false, &docs).contains(&Hazard::PlanPath));
    assert!(!scan_in("test -f doc/plans/PLAN-x.md", false, &docs).contains(&Hazard::PlanPath));
    assert!(scan("test -f doc/plans/PLAN-x.md", false).contains(&Hazard::PlanPath));
}

#[test]
fn the_lint_fires_on_docs_plans_for_a_docs_repo_and_names_it() {
    let repo = docs_repo();
    let warnings = plan_path_warnings("test -f docs/plans/PLAN-x.md", repo.path());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("reads a path under docs/plans/"),
        "{warnings:?}"
    );
    assert!(plan_path_warnings("test -f doc/plans/PLAN-x.md", repo.path()).is_empty());
}

#[test]
fn the_knowledge_deny_lint_names_the_docs_root_of_the_repo() {
    use crate::plan::schema::types::{FilesystemConfig, LoomConfig, LoomMetadata, SandboxConfig};
    use crate::plan::schema::validation::check_sandbox_recommendations;

    let metadata = |entry: &str| LoomMetadata {
        loom: LoomConfig {
            version: 1,
            sandbox: SandboxConfig {
                filesystem: FilesystemConfig {
                    deny_write: vec![entry.to_string()],
                    ..FilesystemConfig::default()
                },
                ..SandboxConfig::default()
            },
            // Only a knowledge stage ignores the deny, so only it warns.
            stages: vec![make_stage("knowledge-bootstrap", "Knowledge")],
            ..Default::default()
        },
    };
    let repo = docs_repo();

    let warnings =
        check_sandbox_recommendations(&metadata("docs/loom/knowledge/**"), Some(repo.path()));
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("is ignored") && w.contains("docs/loom/knowledge/**")),
        "{warnings:?}"
    );
    let stale =
        check_sandbox_recommendations(&metadata("doc/loom/knowledge/**"), Some(repo.path()));
    assert!(stale.iter().all(|w| !w.contains("is ignored")), "{stale:?}");
}
