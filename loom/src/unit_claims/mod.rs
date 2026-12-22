//! A stage's per-attempt claim records live under `<work_dir>/unit-claims/<stage_id>`:
//! what the claim check at stage start recorded about each unit, and the claims an
//! amend replaced.

use std::collections::{BTreeMap, BTreeSet};
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::Path;

use anyhow::{ensure, Context, Result};
use nix::errno::Errno;
use nix::unistd::{unlinkat, UnlinkatFlags};
use serde::{Deserialize, Serialize};

use crate::fs::safe_fs;
use crate::fs::safe_read::{is_not_found, list_dir_no_follow, EntryKind};
use crate::models::stage::UnitSpec;

mod store;
pub(crate) use store::fit;
pub use store::{completion_note, effective_units, load, save, state_path};

const DIR: &str = "unit-claims";

/// What the claim check found for one unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClaimState {
    /// Every claim resolved.
    Resolved,
    /// A claim did not resolve; the unit is not started until an amend releases it.
    Held,
    /// The check did not run to completion; nothing is enforced.
    Unchecked,
}

/// The claims an amend put in place of the plan's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmendedClaims {
    pub owns: Vec<String>,
    pub creates: Vec<String>,
    pub changes: Vec<String>,
}

/// The record of one unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitClaim {
    pub state: ClaimState,
    pub failures: Vec<String>,
    pub amended: Option<AmendedClaims>,
    /// The unit's brief path, without `.` components; an amend never changes it.
    pub brief: String,
}

/// The claim record of one stage attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitClaims {
    pub stage_id: String,
    pub units: BTreeMap<String, UnitClaim>,
    pub notes: Vec<String>,
}

impl UnitClaims {
    /// False for a unit the record does not hold.
    pub fn is_held(&self, unit_id: &str) -> bool {
        self.units
            .get(unit_id)
            .is_some_and(|claim| claim.state == ClaimState::Held)
    }
}

/// Whether `later` waits for `earlier` through `after`, directly or through
/// other units.
pub(crate) fn waits_for(units: &[UnitSpec], later: &str, earlier: &str) -> bool {
    let mut seen = BTreeSet::new();
    let mut pending = vec![later];
    while let Some(id) = pending.pop() {
        let Some(unit) = units.iter().find(|unit| unit.id == id) else {
            continue;
        };
        for before in &unit.after {
            if before == earlier {
                return true;
            }
            if seen.insert(before.as_str()) {
                pending.push(before);
            }
        }
    }
    false
}

/// Remove a stage's claim records, refusing symlinks to either directory.
pub fn forget(work_dir: &Path, stage_id: &str) -> Result<()> {
    crate::validation::validate_id(stage_id).context("invalid stage id")?;
    let root = safe_fs::safe_open_dirfd(
        &work_dir
            .canonicalize()
            .with_context(|| format!("cannot resolve work directory {}", work_dir.display()))?,
    )?;
    let flags = libc::O_DIRECTORY | libc::O_RDONLY;
    let parent = match safe_fs::open_safely(root.as_raw_fd(), Path::new(DIR), flags, 0) {
        Ok(parent) => parent,
        Err(error) if is_not_found(&error) => return Ok(()),
        Err(error) => return Err(error).context("cannot open the unit claims directory"),
    };
    remove_claims_dir(&parent, stage_id)
        .with_context(|| format!("cannot remove unit claims for stage '{stage_id}'"))
}

fn remove_claims_dir(parent: &OwnedFd, name: &str) -> Result<()> {
    let flags = libc::O_DIRECTORY | libc::O_RDONLY;
    let claims = match safe_fs::open_safely(parent.as_raw_fd(), Path::new(name), flags, 0) {
        Ok(claims) => claims,
        Err(error) if is_not_found(&error) => return Ok(()),
        Err(error) => return Err(error),
    };
    for (entry, kind) in list_dir_no_follow(&claims, Path::new(""))? {
        ensure!(
            kind != EntryKind::Directory,
            "unexpected directory {entry:?} in a unit claims directory"
        );
        match unlinkat(&claims, entry.as_os_str(), UnlinkatFlags::NoRemoveDir) {
            Ok(()) | Err(Errno::ENOENT) => {}
            Err(error) => return Err(error.into()),
        }
    }
    match unlinkat(parent, name, UnlinkatFlags::RemoveDir) {
        Ok(()) | Err(Errno::ENOENT) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod tests;
