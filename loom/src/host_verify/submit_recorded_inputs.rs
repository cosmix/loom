//! The inputs outside the tree that a gate result depends on, digested as one
//! string (decision C2).

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Serialize;

use crate::fs::memory::{list_journals, memory_file_path};
use crate::fs::work_dir::WorkDir;
use crate::handoff::completion::policy::effective_policy_hash;
use crate::models::stage::Stage;
use crate::utils::sha256_hex;
use crate::verify::criteria::memory_journals_grant;

const INPUTS_VERSION: u32 = 1;

#[derive(Serialize)]
struct GateInputs<'a> {
    version: u32,
    policy: &'a str,
    integrity: Option<String>,
    impact: Option<String>,
    target_tip: Option<String>,
    memory: Option<String>,
}

/// A digest of every input that changes a gate result without changing the
/// tree, so a change to any of them changes the digest (decision C2): the
/// effective policy, the accepted integrity events and impact-test failures,
/// the commit the target branch names, and the memory journals the completion
/// reads.
pub(crate) fn gate_inputs(stage: &Stage, work_dir: &Path) -> Result<String> {
    crate::validation::validate_id(&stage.id)?;
    let reviews = work_dir.join("reviews").join(&stage.id);
    let policy = effective_policy_hash(stage, work_dir)?;
    let inputs = GateInputs {
        version: INPUTS_VERSION,
        policy: &policy,
        integrity: file_digest(&reviews.join("integrity.json"))?,
        impact: file_digest(&reviews.join("impact.json"))?,
        target_tip: target_tip(work_dir)?,
        memory: memory_digest(stage, work_dir)?,
    };
    Ok(sha256_hex(&serde_json::to_vec(&inputs)?))
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

fn file_digest(path: &Path) -> Result<Option<String>> {
    Ok(read_optional(path)?.map(|bytes| sha256_hex(&bytes)))
}

/// The commit the target branch names; `None` for a state root with no
/// repository or a target branch that does not exist. A sibling stage merging
/// into the target changes the completion's knowledge, unwired, duplicate and
/// v2 checks without changing this worktree.
pub(super) fn target_tip(work_dir: &Path) -> Result<Option<String>> {
    let Ok(dir) = WorkDir::new(work_dir) else {
        return Ok(None);
    };
    let Some(repo_root) = dir.repo_root() else {
        return Ok(None);
    };
    let target = crate::fs::resolve_target_branch_from_config(work_dir, repo_root)?;
    let reference = format!("refs/heads/{target}");
    Ok(crate::git::merge::rev_parse(repo_root, &reference).ok())
}

/// The stage's own memory journal and, for a stage whose criteria read every
/// journal (knowledge-distill), all of them: a note or resolve changes the
/// unwired-files check without changing the tree.
fn memory_digest(stage: &Stage, work_dir: &Path) -> Result<Option<String>> {
    let mut names = vec![stage.id.clone()];
    if memory_journals_grant(stage, work_dir)?.is_some() {
        let mut all = list_journals(work_dir)?;
        all.sort();
        names.extend(all.into_iter().filter(|name| *name != stage.id));
    }
    let mut text = Vec::new();
    let mut found = false;
    for name in &names {
        let path = memory_file_path(work_dir, name);
        let Some(bytes) = read_optional(&path)? else {
            continue;
        };
        found = true;
        text.extend_from_slice(path.file_name().unwrap_or_default().as_encoded_bytes());
        text.push(b'\n');
        text.extend_from_slice(&bytes);
    }
    Ok(found.then(|| sha256_hex(&text)))
}
