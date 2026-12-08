//! The locked ledger writers (common.md D11): each takes the ledger lock, reads the ledger fresh
//! under it, transforms it purely and replaces it without following a symlink, all or nothing.

use std::cell::OnceCell;
use std::io::ErrorKind;
use std::path::Path;

use anyhow::{bail, ensure, Context, Result};

use super::apply::{apply_sort, plain_relative, ApplyContext, ApplyOutcome, SubmittedBatch};
use super::{
    append_entry, ledger_path, next_id, parse, set_pinned, set_status, FindingStatus, Importance,
    NewEntry,
};
use crate::fs::docs_root::{docs_root_for, DocsRoot};
use crate::fs::locking::lock_plan;
use crate::fs::safe_fs::safe_create_dir_all;
use crate::fs::safe_read::{read_bounded, read_to_string_bounded, read_to_string_no_follow};
use crate::fs::safe_replace::{replace_no_follow, restore_no_follow};
use crate::plan::parser::parse_plan_metadata;
use crate::planning::discover::{discover_under, read_doc, DocTree, MAX_DOC_BYTES};
use crate::planning::kinds;
use crate::planning::paths::symlink_component;
use crate::planning::run_review::reference_location;

const NEW_LEDGER_MODE: u32 = 0o644;
/// The largest file whose lines a citation can count.
const MAX_CITED_BYTES: usize = 16 * 1024 * 1024;

/// Set `status` on every finding of `ids`. An unknown id fails the call and writes nothing. A
/// reopen pins, so the sort does not close again what a person reopened.
pub fn set_statuses(
    root: &Path,
    feature: &str,
    ids: &[String],
    status: &FindingStatus,
    decided_by: &str,
) -> Result<()> {
    ensure!(!ids.is_empty(), "no finding ids given");
    let docs_root = ledger_docs_root(root, feature)?;
    update_ledger(root, &docs_root, feature, |existing| {
        let mut text = existing
            .context("the feature has no findings ledger")?
            .to_owned();
        for id in ids {
            text = set_status(&text, id, status, Some(decided_by))?;
            if status.is_open() {
                text = set_pinned(&text, id, true)?;
            }
        }
        Ok((Some(text), ()))
    })
}

/// Add one open finding, creating the ledger when the feature has none. Returns its id.
pub fn add_entry(
    root: &Path,
    feature: &str,
    text: &str,
    where_: Option<&str>,
    importance: Importance,
    decided_by: &str,
) -> Result<String> {
    if let Some(where_) = where_ {
        let path = reference_location(where_).map(|(path, _)| path);
        ensure!(
            path.is_some_and(plain_relative),
            "--where takes a repository-relative path, with an optional :line"
        );
    }
    let docs_root = ledger_docs_root(root, feature)?;
    let known = [
        kinds::plans_dir(Some(feature), &docs_root),
        kinds::vision_path(feature, &docs_root)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default(),
    ];
    ensure!(
        known.iter().any(|dir| root.join(dir).is_dir()),
        "no such feature: {feature}"
    );
    create_ledger_dir(root, &docs_root, feature)?;
    update_ledger(root, &docs_root, feature, |existing| {
        let before = existing.unwrap_or_default();
        let id = next_id(&parse(before));
        let entry = NewEntry {
            text,
            where_,
            importance,
            decided_by: Some(decided_by),
        };
        Ok((Some(append_entry(before, entry)?), id))
    })
}

/// The context of an [`apply_result_file`] error caused by the result file itself (unreadable or
/// not a sort result), as opposed to the ledger failing to take it.
#[derive(Debug)]
pub struct UnreadableResult;

impl std::fmt::Display for UnreadableResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the result could not be read")
    }
}

/// Apply the sort result at `result` and remove it, so it is consumed once. `None` when the file
/// is absent. An error caused by the file's content carries [`UnreadableResult`].
pub fn apply_result_file(
    root: &Path,
    feature: &str,
    result: &Path,
    batch: &SubmittedBatch,
) -> Result<Option<ApplyOutcome>> {
    let docs_root = ledger_docs_root(root, feature)?;
    update_ledger(root, &docs_root, feature, |existing| {
        let Some(json) = take_result(result)? else {
            return Ok((None, None));
        };
        let parsed = serde_json::from_str(&json).context(UnreadableResult)?;
        let text = existing.context("the feature has no findings ledger")?;
        let context = tree_context(root, &docs_root, feature, batch.clone());
        let outcome = apply_sort(text, &parsed, &context);
        Ok((Some(outcome.text.clone()), Some(outcome)))
    })
}

fn ledger_docs_root(root: &Path, feature: &str) -> Result<DocsRoot> {
    ensure!(
        kinds::is_feature_name(feature),
        "invalid feature name {feature:?}"
    );
    docs_root_for(root)
}

/// Create the feature's plans directory, which the ledger lock needs.
pub(super) fn create_ledger_dir(root: &Path, docs_root: &DocsRoot, feature: &str) -> Result<()> {
    refuse_symlinks(root, &ledger_path(feature, docs_root))?;
    let parent = kinds::plans_dir(Some(feature), docs_root);
    safe_create_dir_all(root, &parent, 0o755)
        .with_context(|| format!("creating {}", parent.display()))
}

/// Run `transform` on the ledger's text (`None` when there is no ledger) under the ledger lock,
/// and write the text it returns when that differs.
pub(super) fn update_ledger<T>(
    root: &Path,
    docs_root: &DocsRoot,
    feature: &str,
    transform: impl FnOnce(Option<&str>) -> Result<(Option<String>, T)>,
) -> Result<T> {
    let rel = ledger_path(feature, docs_root);
    refuse_symlinks(root, &rel)?;
    let parent = root.join(kinds::plans_dir(Some(feature), docs_root));
    ensure!(parent.is_dir(), "the feature has no findings ledger");
    let _lock = lock_plan(&root.join(&rel))?;
    let existing = read_existing(root, &rel)?;
    let (new_text, value) = transform(existing.as_deref())?;
    let Some(text) = new_text.filter(|text| existing.as_ref() != Some(text)) else {
        return Ok(value);
    };
    ensure!(
        text.len() <= MAX_DOC_BYTES,
        "findings ledger exceeds the document size limit"
    );
    let written = match existing {
        Some(_) => replace_no_follow(root, &rel, text.as_bytes()),
        None => restore_no_follow(root, &rel, text.as_bytes(), NEW_LEDGER_MODE),
    };
    written.with_context(|| format!("writing {}", rel.display()))?;
    Ok(value)
}

/// Refuse a symlink at any component of `rel` below `root`. A missing component ends the check:
/// nothing below it exists to follow.
fn refuse_symlinks(root: &Path, rel: &Path) -> Result<()> {
    match symlink_component(root, rel)? {
        Some(link) => bail!("refusing to write through the symlink {}", link.display()),
        None => Ok(()),
    }
}

/// The ledger's text, or `None` when the file does not exist.
fn read_existing(root: &Path, rel: &Path) -> Result<Option<String>> {
    match std::fs::symlink_metadata(root.join(rel)) {
        Ok(_) => read_to_string_bounded(root, rel, MAX_DOC_BYTES)
            .map(Some)
            .with_context(|| format!("reading {}", rel.display())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("checking {}", rel.display())),
    }
}

/// Read and remove the result file. It is removed even when it cannot be read.
fn take_result(path: &Path) -> Result<Option<String>> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).context("checking the sort result"),
    }
    let read = read_to_string_no_follow(path, MAX_DOC_BYTES as u64);
    std::fs::remove_file(path).context("removing the sort result")?;
    read.context(UnreadableResult).map(Some)
}

/// The apply rules' view of the tree: cited paths and the feature's plans.
fn tree_context<'a>(
    root: &'a Path,
    docs_root: &'a DocsRoot,
    feature: &'a str,
    batch: SubmittedBatch,
) -> ApplyContext<'a> {
    let tree = OnceCell::new();
    ApplyContext::new(
        batch,
        move |path: &str, line| path_exists(root, path, line),
        move |slug: &str, stage| {
            let tree = tree.get_or_init(|| discover_under(root, docs_root.clone()).ok());
            tree.as_ref()
                .is_some_and(|tree| plan_exists(root, tree, feature, slug, stage))
        },
    )
    .with_blocked(move |path| {
        !matches!(
            symlink_component(root, Path::new(path.trim_start_matches("./"))),
            Ok(None)
        )
    })
}

/// Whether `path` is in the tree through no symlink, with `line` inside the file when given.
fn path_exists(root: &Path, path: &str, line: Option<u64>) -> bool {
    let rel = Path::new(path.trim_start_matches("./"));
    if !matches!(symlink_component(root, rel), Ok(None)) {
        return false;
    }
    let Some(line) = line else {
        return root.join(rel).exists();
    };
    read_bounded(root, rel, MAX_CITED_BYTES).is_ok_and(|bytes| {
        let lines = bytes.split_inclusive(|&byte| byte == b'\n').count();
        line >= 1 && line <= lines as u64
    })
}

/// Whether the feature has the plan `slug`, holding `stage` when one is named.
fn plan_exists(
    root: &Path,
    tree: &DocTree,
    feature: &str,
    slug: &str,
    stage: Option<&str>,
) -> bool {
    let plan = tree.plan(slug);
    let Some(plan) = plan.filter(|plan| plan.feature.as_deref() == Some(feature)) else {
        return false;
    };
    let Some(stage) = stage else {
        return true;
    };
    read_doc(root, &plan.path)
        .and_then(|text| parse_plan_metadata(&text))
        .is_ok_and(|metadata| metadata.loom.stages.iter().any(|s| s.id == stage))
}
