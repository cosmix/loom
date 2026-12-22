//! Whether a Rust contract's test is collected from its frozen file: its
//! module chain and its run directory.

use std::path::Path;

use anyhow::{Context, Result};

use super::super::collection::rust::{chain_problems, run_dir_problems};
use super::super::store::{self, FreezeRecord};
use super::super::{normalize, resolve_adapter};
use super::Place;
use crate::fs::safe_read::read_bounded;
use crate::plan::schema::ContractSpec;
use crate::testrun::registry;

/// Whether `contract` runs through a Rust adapter: its `runner`, else the
/// adapter the freeze recorded (none recorded: not Rust), never one
/// re-detected from the implementer's tree. Only a contract the record does
/// not list is detected.
fn is_rust(contract: &ContractSpec, record: &FreezeRecord, acceptance_dir: &Path) -> bool {
    let entry = record
        .contracts
        .iter()
        .find(|entry| entry.id == contract.id);
    let adapter = match (contract.runner.as_deref(), entry) {
        (Some(name), _) => registry::by_name(name),
        (None, Some(entry)) => entry.adapter.as_deref().and_then(registry::by_name),
        (None, None) => resolve_adapter(contract, acceptance_dir),
    };
    adapter.is_some_and(|adapter| adapter.language() == "rust")
}

/// The chain and run-directory problems of a Rust contract, each as
/// `contract '<id>': <problem>`; `run_cwd` is its run directory relative to
/// the worktree root.
pub(super) fn collection_problems(
    contract: &ContractSpec,
    place: &Place<'_>,
    run_cwd: &str,
) -> Result<Vec<String>> {
    if !is_rust(contract, place.record, place.acceptance_dir) {
        return Ok(Vec::new());
    }
    let root = place.worktree_root.canonicalize()?;
    let working = place.acceptance_dir.canonicalize()?;
    let inside = working
        .strip_prefix(&root)
        .context("the acceptance directory is outside the worktree")?;
    let source = |path: &str| {
        let bytes = read_bounded(&root, Path::new(path), store::MAX_FROZEN_FILE_BYTES).ok()?;
        String::from_utf8(bytes).ok()
    };
    let prefix = inside.to_string_lossy().replace('\\', "/");
    let file = normalize(&contract.file);
    let file = if prefix.is_empty() {
        file
    } else {
        format!("{prefix}/{file}")
    };
    // `resolve_run` has already required the test.
    let mut problems = chain_problems(&source, &file, contract.required_test()?);
    problems.extend(run_dir_problems(&source, &file, run_cwd));
    Ok(problems
        .into_iter()
        .map(|problem| format!("contract '{}': {problem}", contract.id))
        .collect())
}
