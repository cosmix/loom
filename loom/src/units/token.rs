use std::os::fd::AsFd;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use chrono::{DateTime, Utc};
use nix::errno::Errno;
use nix::unistd::{unlinkat, UnlinkatFlags};
use serde::{Deserialize, Serialize};

use crate::fs::safe_read::{is_not_found, list_dir_no_follow, EntryKind};
use crate::fs::safe_replace::open_parent_at;
use crate::host_verify::store_fs;

use super::queue::{self, is_unit_id, UnitKind};

const ADMITTED: &str = "admitted";
const CLAIMED: &str = "claimed";
const MAX_TOKEN_BYTES: usize = 64 * 1024;

/// One admitted Claude entry, as the spawn guard reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimToken {
    pub unit_id: String,
    pub attempt: u32,
    pub kind: UnitKind,
    pub agent_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub prompt_head: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<Vec<String>>,
    pub admitted_at: DateTime<Utc>,
}

pub fn prompt_head(stage_id: &str, unit_id: &str, attempt: u32, brief: &str) -> String {
    format!("Unit {unit_id}, attempt {attempt}, stage {stage_id}. Your brief: {brief}. Read it in full before anything else.")
}

pub fn admitted_dir(work_dir: &Path, stage_id: &str) -> Result<PathBuf> {
    Ok(queue::stage_dir(work_dir, stage_id)?.join(ADMITTED))
}

pub fn claimed_dir(work_dir: &Path, stage_id: &str) -> Result<PathBuf> {
    Ok(queue::stage_dir(work_dir, stage_id)?.join(CLAIMED))
}

pub fn write(work_dir: &Path, stage_id: &str, token: &ClaimToken) -> Result<()> {
    ensure!(
        is_unit_id(&token.unit_id),
        "invalid unit id {:?}",
        token.unit_id
    );
    let stage = queue::stage_dir(Path::new(""), stage_id)?;
    let admitted = stage.join(ADMITTED);
    let name = format!("{}.json", token.unit_id);
    let mut bytes = serde_json::to_vec_pretty(token)?;
    bytes.push(b'\n');
    // A token no read accepts would make every token of the stage unlistable.
    ensure!(
        bytes.len() <= MAX_TOKEN_BYTES,
        "token of unit {:?} is {} bytes, above the {MAX_TOKEN_BYTES} byte limit",
        token.unit_id,
        bytes.len()
    );

    let root = store_fs::open_root(work_dir)?;
    store_fs::create_dirs(&root, &admitted)?;
    let claimed = stage.join(CLAIMED).join(&name);
    // Drop the old claim before publishing the new attempt.
    match open_parent_at(root.as_fd(), &claimed) {
        Ok(parent) => match unlinkat(&parent, name.as_str(), UnlinkatFlags::NoRemoveDir) {
            Ok(()) | Err(Errno::ENOENT) => {}
            Err(error) => {
                return Err(error).with_context(|| format!("cannot remove {}", claimed.display()));
            }
        },
        Err(error) if is_not_found(&error) => {}
        Err(error) => return Err(error),
    }
    store_fs::replace_file(&root, &admitted.join(name), &bytes)
}

pub fn admitted(work_dir: &Path, stage_id: &str) -> Result<Vec<ClaimToken>> {
    tokens_in(work_dir, stage_id, ADMITTED)
}

pub fn claimed(work_dir: &Path, stage_id: &str) -> Result<Vec<ClaimToken>> {
    tokens_in(work_dir, stage_id, CLAIMED)
}

fn tokens_in(work_dir: &Path, stage_id: &str, dir: &str) -> Result<Vec<ClaimToken>> {
    let relative = queue::stage_dir(Path::new(""), stage_id)?.join(dir);
    let entries =
        store_fs::open_root(work_dir).and_then(|root| list_dir_no_follow(&root, &relative));
    let entries = match entries {
        Ok(entries) => entries,
        Err(error) if is_not_found(&error) => return Ok(Vec::new()),
        Err(error) => {
            return Err(error).with_context(|| format!("cannot list {}", relative.display()));
        }
    };

    let mut tokens = Vec::new();
    for (name, kind) in entries {
        let unit_id = name
            .to_str()
            .and_then(|name| name.strip_suffix(".json"))
            .filter(|unit_id| is_unit_id(unit_id));
        let Some(unit_id) = unit_id.filter(|_| kind == EntryKind::File) else {
            continue;
        };
        let path = relative.join(&name);
        // A claim can move a token after the directory listing.
        if let Some(token) = store_fs::read_json::<ClaimToken>(work_dir, &path, MAX_TOKEN_BYTES)? {
            ensure!(
                token.unit_id == unit_id,
                "{} holds the token of unit {:?}",
                path.display(),
                token.unit_id
            );
            tokens.push(token);
        }
    }
    tokens.sort_by(|left, right| left.unit_id.cmp(&right.unit_id));
    Ok(tokens)
}

/// Claims the unit's admitted token for one spawn: renames
/// `admitted/<unit-id>.json` to `claimed/<unit-id>.json` beneath the work directory
/// without following a symlink, stamps the claimed file's modification time with
/// the claim time and returns the token read back from `claimed/`. Ok(None) when no
/// admitted token of that id exists: never admitted, or another spawn won the rename.
pub fn claim(_work_dir: &Path, _stage_id: &str, _unit_id: &str) -> Result<Option<ClaimToken>> {
    todo!("replaced by stage claude-units")
}

/// Renames `claimed/<unit-id>.json` back to `admitted/<unit-id>.json`. Ok(true) when a
/// claimed token went back, Ok(false) when the unit had none claimed.
pub fn give_back(_work_dir: &Path, _stage_id: &str, _unit_id: &str) -> Result<bool> {
    todo!("replaced by stage claude-units")
}

/// The time the unit's token was claimed (the claimed file's modification time,
/// which claim sets), or None when the unit has no claimed token.
pub fn claimed_at(
    _work_dir: &Path,
    _stage_id: &str,
    _unit_id: &str,
) -> Result<Option<DateTime<Utc>>> {
    todo!("replaced by stage claude-units")
}

/// The one line that names the exact Agent call for an admitted unit. The spawn
/// guard's denial, `loom subagents watch --queue` and the Stop rule print it.
/// `reviewer` is the (model, effort) pair the reviewer pin requires, used for a review token.
pub fn spawn_line(_token: &ClaimToken, _reviewer: Option<&(String, String)>) -> String {
    todo!("replaced by stage claude-units")
}

/// spawn_line for every admitted token of the stage, in unit id order.
pub fn admitted_lines(
    _work_dir: &Path,
    _stage_id: &str,
    _reviewer: Option<&(String, String)>,
) -> Result<Vec<String>> {
    todo!("replaced by stage claude-units")
}

#[cfg(test)]
#[path = "token_tests.rs"]
mod tests;
