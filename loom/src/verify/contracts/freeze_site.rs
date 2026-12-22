//! The checks of the contract writer's files in the stage worktree.

use anyhow::{bail, Result};
use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::git::worktree::WorktreeGit;
use crate::verify::contracts::collection::{stage_scaffold, ScaffoldEdit};
use crate::verify::contracts::freeze::refuse;
use crate::verify::contracts::site::ContractSite;

/// The checks of the writer's files in the worktree; loom's own scaffold edits
/// for them.
pub(crate) fn check_contract_files(
    site: &ContractSite,
    repo: &WorktreeGit,
    base: &str,
) -> Result<Vec<ScaffoldEdit>> {
    let stage = &site.stage;
    if stage.contracts.is_empty() {
        bail!(
            "Stage '{}' declares no contracts, so there is nothing to freeze",
            stage.id
        );
    }
    let mut problems = Vec::new();
    let edits = match stage_scaffold(
        repo,
        &site.worktree_root,
        &site.working_dir,
        base,
        &stage.contracts,
    ) {
        Ok(edits) => edits,
        Err(problem) => {
            problems.push(problem);
            Vec::new()
        }
    };
    problems.extend(
        stage
            .contracts
            .iter()
            .filter(|contract| !site.working_dir.join(&contract.file).is_file())
            .map(|contract| {
                format!(
                    "contract `{}`: {} does not exist",
                    contract.id, contract.file
                )
            }),
    );
    refuse(&stage.id, problems, "Fix the listed problems, then")?;
    Ok(edits)
}

/// Each of `files` as a tool may name it: relative to the working directory,
/// relative to the worktree root, absolute.
pub(crate) fn bound_path_forms(site: &ContractSite, files: &[String]) -> Vec<String> {
    let prefix = site.working_dir_prefix();
    let text = |path: PathBuf| path.to_string_lossy().into_owned();
    let forms: BTreeSet<String> = files
        .iter()
        .flat_map(|file| {
            [
                file.clone(),
                text(prefix.join(file)),
                text(site.working_dir.join(file)),
            ]
        })
        .collect();
    forms.into_iter().collect()
}
