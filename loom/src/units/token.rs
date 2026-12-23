use std::fs::File;
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{ensure, Context, Result};
use chrono::{DateTime, Utc};
use nix::errno::Errno;
use nix::unistd::{unlinkat, UnlinkatFlags};
use serde::{Deserialize, Serialize};

use crate::fs::safe_fs;
use crate::fs::safe_read::{is_not_found, list_dir_no_follow, single_link_regular_file, EntryKind};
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

/// The unit's token file in `dir` (`ADMITTED` or `CLAIMED`), relative to the
/// work directory. Both ids are validated before they enter the path.
fn token_rel(stage_id: &str, dir: &str, unit_id: &str) -> Result<PathBuf> {
    ensure!(is_unit_id(unit_id), "invalid unit id {unit_id:?}");
    let stage = queue::stage_dir(Path::new(""), stage_id)?;
    Ok(stage.join(dir).join(format!("{unit_id}.json")))
}

pub fn write(work_dir: &Path, stage_id: &str, token: &ClaimToken) -> Result<()> {
    let admitted = token_rel(stage_id, ADMITTED, &token.unit_id)?;
    let claimed = token_rel(stage_id, CLAIMED, &token.unit_id)?;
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
    create_parent(&root, &admitted)?;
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
    store_fs::replace_file(&root, &admitted, &bytes)
}

fn create_parent(root: &OwnedFd, rel: &Path) -> Result<()> {
    let parent = rel.parent().context("a token path has no directory")?;
    store_fs::create_dirs(root, parent)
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
        tokens.extend(read_token(work_dir, &path, unit_id)?);
    }
    tokens.sort_by(|left, right| left.unit_id.cmp(&right.unit_id));
    Ok(tokens)
}

/// The token in the file `rel`, which must be the one of `unit_id`; `None`
/// when the file is absent.
fn read_token(work_dir: &Path, rel: &Path, unit_id: &str) -> Result<Option<ClaimToken>> {
    let token = store_fs::read_json::<ClaimToken>(work_dir, rel, MAX_TOKEN_BYTES)?;
    if let Some(token) = &token {
        ensure!(
            token.unit_id == unit_id,
            "{} holds the token of unit {:?}",
            rel.display(),
            token.unit_id
        );
    }
    Ok(token)
}

/// Opens a token file beneath `root`, refusing a symlink in any component and
/// anything but a regular file with one name. `None` when it is absent.
fn open_token(root: &OwnedFd, rel: &Path, flags: i32) -> Result<Option<File>> {
    // O_NONBLOCK: a FIFO in the file's place must not block the open.
    let opened = safe_fs::open_safely(root.as_raw_fd(), rel, flags | libc::O_NONBLOCK, 0);
    let file = match opened {
        Ok(fd) => File::from(fd),
        Err(error) if is_not_found(&error) => return Ok(None),
        Err(error) => {
            return Err(error).with_context(|| format!("cannot open {}", rel.display()));
        }
    };
    single_link_regular_file(&file).with_context(|| format!("refusing {}", rel.display()))?;
    Ok(Some(file))
}

/// Renames a token file; `false` when `from` is absent.
fn move_token(root: &OwnedFd, from: &Path, to: &Path) -> Result<bool> {
    match safe_fs::safe_rename_in_workdir(root.as_raw_fd(), from, to) {
        Ok(()) => Ok(true),
        Err(error) if is_not_found(&error) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Claims the unit's admitted token for one spawn: stamps the token's
/// modification time with the claim time, renames `admitted/<unit-id>.json` to
/// `claimed/<unit-id>.json` beneath the work directory without following a
/// symlink, and returns the token read back from `claimed/`. Ok(None) when no
/// admitted token of that id exists: never admitted, or another spawn won the
/// rename; also when the daemon withdrew the token before it was read back.
pub fn claim(work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<Option<ClaimToken>> {
    let admitted = token_rel(stage_id, ADMITTED, unit_id)?;
    let claimed = token_rel(stage_id, CLAIMED, unit_id)?;
    let root = store_fs::open_root(work_dir)?;
    // Stamped before the rename: a claimed file that still carried its admission
    // time would read as a claim past the grace, and the daemon would give it back.
    let Some(file) = open_token(&root, &admitted, libc::O_WRONLY)? else {
        return Ok(None);
    };
    file.set_modified(SystemTime::now())
        .with_context(|| format!("cannot stamp {}", admitted.display()))?;
    create_parent(&root, &claimed)?;
    // The rename alone decides which of several concurrent callers wins.
    if !move_token(&root, &admitted, &claimed)? {
        return Ok(None);
    }
    read_token(work_dir, &claimed, unit_id).map_err(|error| {
        match move_token(&root, &claimed, &admitted) {
            Ok(_) => error,
            Err(undo) => error.context(format!("cannot give the token back: {undo:#}")),
        }
    })
}

/// Renames `claimed/<unit-id>.json` back to `admitted/<unit-id>.json`. Ok(true) when a
/// claimed token went back, Ok(false) when the unit had none claimed.
pub fn give_back(work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<bool> {
    let claimed = token_rel(stage_id, CLAIMED, unit_id)?;
    let admitted = token_rel(stage_id, ADMITTED, unit_id)?;
    move_token(&store_fs::open_root(work_dir)?, &claimed, &admitted)
}

/// The time the unit's token was claimed (the claimed file's modification time,
/// which claim sets), or None when the unit has no claimed token.
pub fn claimed_at(work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<Option<DateTime<Utc>>> {
    let claimed = token_rel(stage_id, CLAIMED, unit_id)?;
    let root = store_fs::open_root(work_dir)?;
    let Some(file) = open_token(&root, &claimed, libc::O_RDONLY)? else {
        return Ok(None);
    };
    Ok(Some(file.metadata()?.modified()?.into()))
}

/// The one line that names the exact Agent call for an admitted unit. The spawn
/// guard's denial, `loom subagents watch --queue` and the Stop rule print it.
/// `reviewer` is the (model, effort) pair the reviewer pin requires, used for a review token.
pub fn spawn_line(token: &ClaimToken, reviewer: Option<&(String, String)>) -> String {
    let pair = |model: &str, effort: &str| format!("model \"{model}\", effort \"{effort}\"");
    let runs_on = match (token.kind, reviewer) {
        (UnitKind::Review, Some((model, effort))) => pair(model, effort),
        (UnitKind::Review, None) => {
            "model and effort: run `loom stage review status` for the reviewer pair".to_owned()
        }
        _ => pair(
            token.model.as_deref().unwrap_or("none"),
            token.effort.as_deref().unwrap_or("none"),
        ),
    };
    format!(
        "- {id}: subagent_type \"{agent}\", {runs_on}, description \"{id}: <a few words>\", prompt first line \"{head}\"",
        id = token.unit_id,
        agent = token.agent_type,
        head = token.prompt_head,
    )
}

/// spawn_line for every admitted token of the stage, in unit id order.
pub fn admitted_lines(
    work_dir: &Path,
    stage_id: &str,
    reviewer: Option<&(String, String)>,
) -> Result<Vec<String>> {
    // `admitted` sorts by unit id.
    let tokens = admitted(work_dir, stage_id)?;
    Ok(tokens
        .iter()
        .map(|token| spawn_line(token, reviewer))
        .collect())
}

#[cfg(test)]
#[path = "token_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "token_claim_tests.rs"]
mod claim_tests;
