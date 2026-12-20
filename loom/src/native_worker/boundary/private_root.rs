//! The private root of a macOS boundary and its reclaim. A Codex launch runs
//! in `<stage cache>/native/<invocation>`: its temp directory and the Codex
//! home copy the worker runs with. An agy launch runs in its run directory
//! `<loom user dir>/agy/runs/<invocation>`, which `crate::agy::home` creates;
//! this module only removes it after a proven release. The base of every
//! step (the stage cache root, or the directory holding the root on removal)
//! is reached through `private_fs::walk`, and below it every step is an
//! `openat`, `mkdirat` or `unlinkat` that never follows a link, so a link
//! planted in the stage cache (which the stage's host jobs may write) or in
//! a run directory (which its worker may write) cannot redirect creation,
//! copying or removal into another directory.
use std::ffi::OsStr;
use std::os::fd::{AsFd, BorrowedFd};
use std::path::Path;
#[cfg(any(target_os = "macos", test))]
use std::path::PathBuf;

#[cfg(any(target_os = "macos", test))]
use anyhow::{Context, Result};
use nix::errno::Errno;
use nix::fcntl::AtFlags;
use nix::sys::stat::{fchmod, fstat, fstatat, Mode, SFlag};
use nix::unistd::{unlinkat, UnlinkatFlags};

use super::private_fs::walk;
#[cfg(any(target_os = "macos", test))]
use super::private_fs::{copy_private, owned_dir};
use super::Quiescence;
use crate::fs::no_follow_tree::{entries, kind, open_directory};
use crate::native_worker::model::MacIdentity;

/// The stage cache directory holding every Codex invocation root.
pub(crate) const NATIVE_DIR: &str = "native";
/// The directory holding every agy run root, and the agy root above it
/// (`crate::agy::home` lays them out as `<agy root>/runs/<invocation>`).
const AGY_RUNS_DIR: &str = "runs";
const AGY_ROOT_DIR: &str = "agy";
/// The private temp directory below an invocation root.
#[cfg(any(target_os = "macos", test))]
pub(crate) const TMP_DIR: &str = "tmp";
/// The private Codex home below an invocation root. Not gated: reclaiming,
/// which reads its rollouts, compiles on every host (a record without a macOS
/// identity reclaims nothing).
pub(crate) const CODEX_HOME_DIR: &str = "codex-home";
/// Deeper trees are refused rather than recursed into without bound.
const MAX_DEPTH: usize = 64;
/// The project-wide instructions file copied beside the auth files.
#[cfg(any(target_os = "macos", test))]
const AGENTS_FILE: &str = "AGENTS.md";

#[path = "private_root_rollouts.rs"]
mod rollouts;

/// A created invocation root and the directories in it; all canonical.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PrivateRoot {
    pub(crate) root: PathBuf,
    pub(crate) tmp: PathBuf,
    pub(crate) codex_home: PathBuf,
}

/// Creates `<cache_root>/native/<invocation>` exclusively, mode 0700, with
/// `tmp/`, `codex-home/` and `codex-home/sessions/`, and copies the regular
/// auth files and `AGENTS.md` of `host_codex_home` into `codex-home/`, mode
/// 0600. `cache_root` must be canonical (`StageCache::ensure`). An invocation
/// root that already exists is refused: it is not this launch's.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn create(
    cache_root: &Path,
    invocation: &str,
    host_codex_home: &Path,
) -> Result<PrivateRoot> {
    crate::native_worker::ids::validate_invocation_id(invocation)
        .map_err(|error| anyhow::anyhow!("invalid invocation id {invocation:?}: {error}"))?;
    let cache = walk(cache_root).with_context(|| {
        format!(
            "open the stage cache {} without following links",
            cache_root.display()
        )
    })?;
    let native = owned_dir(cache.as_fd(), NATIVE_DIR, false)
        .with_context(|| format!("create {}/{NATIVE_DIR}", cache_root.display()))?;
    let root = cache_root.join(NATIVE_DIR).join(invocation);
    let invocation_dir = owned_dir(native.as_fd(), invocation, true)
        .with_context(|| format!("create the private root {}", root.display()))?;
    let home = owned_dir(invocation_dir.as_fd(), CODEX_HOME_DIR, true)?;
    owned_dir(home.as_fd(), "sessions", true)?;
    owned_dir(invocation_dir.as_fd(), TMP_DIR, true)?;
    let names = super::mounts::AUTH_FILES.iter().chain([&AGENTS_FILE]);
    for name in names {
        copy_private(host_codex_home, name, home.as_fd())
            .with_context(|| format!("copy {name} into {}", root.display()))?;
    }
    Ok(PrivateRoot {
        tmp: root.join(TMP_DIR),
        codex_home: root.join(CODEX_HOME_DIR),
        root,
    })
}

/// Removes the private root `root` and everything in it. Refuses unless
/// `root` is a Codex or an agy root of `invocation` ([`root_kind`]); never
/// follows a symlink (a link is unlinked, never descended into) and never
/// crosses onto another device. Already gone is success; an error leaves the
/// rest for a retry.
pub(crate) fn remove(root: &Path, invocation: &str) -> std::io::Result<()> {
    let (parent, _) = root_kind(root, invocation)?;
    let parent = match walk(parent) {
        Ok(parent) => parent,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let device = fstat(&parent)?.st_dev;
    match remove_entry(parent.as_fd(), OsStr::new(invocation), device, 0) {
        Err(Errno::ENOENT) | Ok(()) => Ok(()),
        Err(errno) => Err(errno.into()),
    }
}

/// Which launch a private root served.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RootKind {
    /// `<stage cache>/native/<invocation>`, holding a Codex home copy.
    Codex,
    /// `<agy root>/runs/<invocation>`, an agy run directory.
    Agy,
}

/// The directory holding the private root `root` and its kind, or why
/// [`remove`] refuses `root`: `invocation` must be an invocation id and `root`
/// the absolute `.../native/<invocation>` or `.../agy/runs/<invocation>`.
pub(super) fn root_kind<'a>(
    root: &'a Path,
    invocation: &str,
) -> std::io::Result<(&'a Path, RootKind)> {
    let refused = |why: &str| {
        let detail = format!("refusing to remove {}: {why}", root.display());
        std::io::Error::new(std::io::ErrorKind::InvalidInput, detail)
    };
    if crate::native_worker::ids::validate_invocation_id(invocation).is_err() {
        return Err(refused("not an invocation id"));
    }
    let not_a_root = || refused("not a native/<invocation> or agy/runs/<invocation> root");
    let parent = root.parent().filter(|_| root.is_absolute());
    let Some(parent) = parent.filter(|_| root.file_name() == Some(OsStr::new(invocation))) else {
        return Err(not_a_root());
    };
    let named = |path: &Path, name: &str| path.file_name() == Some(OsStr::new(name));
    if named(parent, NATIVE_DIR) {
        return Ok((parent, RootKind::Codex));
    }
    let agy = parent.parent().is_some_and(|agy| named(agy, AGY_ROOT_DIR));
    if named(parent, AGY_RUNS_DIR) && agy {
        return Ok((parent, RootKind::Agy));
    }
    Err(not_a_root())
}

/// After `Released`, removes the private root `mac` names (a no-op without
/// a macOS identity or when it is already gone); any other verdict keeps it.
/// A Codex root's rollouts are first moved into the host Codex sessions tree
/// (`rollouts`); an agy run root is removed without reading anything in it,
/// so nothing its worker wrote reaches a host tree. `Err` names a failed move
/// or removal after a proven release: the caller keeps the record unreleased
/// (`Quiescence::Unverified` with this text) and the root with every rollout
/// not yet moved, so a later recovery pass or operator release retries.
pub(crate) fn reclaim(
    mac: Option<&MacIdentity>,
    quiescence: Quiescence,
) -> Result<Quiescence, String> {
    let host = crate::provider_data::codex_discovery::codex_root(None);
    let host_sessions = host.map(|root| root.join("sessions"));
    reclaim_into(mac, quiescence, host_sessions.as_deref())
}

/// [`reclaim`] moving the rollouts below `host_sessions`.
pub(crate) fn reclaim_into(
    mac: Option<&MacIdentity>,
    quiescence: Quiescence,
    host_sessions: Option<&Path>,
) -> Result<Quiescence, String> {
    let (Quiescence::Released, Some(mac)) = (&quiescence, mac) else {
        return Ok(quiescence);
    };
    let removal_failed = |error: std::io::Error| {
        format!(
            "no process of the boundary is left, but its private root {} could not be \
             removed ({error}); a release retries the removal",
            mac.scratch_root.display()
        )
    };
    // A root `remove` refuses is never read either.
    let (_, kind) = root_kind(&mac.scratch_root, &mac.invocation).map_err(removal_failed)?;
    if kind == RootKind::Codex {
        rollouts::move_rollouts(&mac.scratch_root, host_sessions).map_err(|error| {
            format!(
                "no process of the boundary is left, but the Codex rollouts in its private \
                 root {} could not be moved to the host sessions tree ({error}); the root is \
                 kept and a release retries the move",
                mac.scratch_root.display()
            )
        })?;
    }
    remove(&mac.scratch_root, &mac.invocation)
        .map(|()| Quiescence::Released)
        .map_err(removal_failed)
}

/// Removes `name` under `parent` without following it; a directory with its
/// contents, refusing (`EXDEV`) any directory on another device than
/// `device`.
fn remove_entry(
    parent: BorrowedFd<'_>,
    name: &OsStr,
    device: libc::dev_t,
    depth: usize,
) -> nix::Result<()> {
    let status = fstatat(parent, name, AtFlags::AT_SYMLINK_NOFOLLOW)?;
    if kind(status.st_mode) != SFlag::S_IFDIR {
        return unlinkat(parent, name, UnlinkatFlags::NoRemoveDir);
    }
    if status.st_dev != device {
        return Err(Errno::EXDEV);
    }
    if depth >= MAX_DEPTH {
        return Err(Errno::ELOOP);
    }
    let mut directory = open_directory(parent, name)?;
    if fstat(&directory)?.st_dev != device {
        return Err(Errno::EXDEV);
    }
    fchmod(&directory, Mode::S_IRWXU)?;
    for child in entries(&mut directory)? {
        match remove_entry(directory.as_fd(), &child, device, depth + 1) {
            Err(Errno::ENOENT) | Ok(()) => {}
            Err(errno) => return Err(errno),
        }
    }
    unlinkat(parent, name, UnlinkatFlags::RemoveDir)
}

#[cfg(test)]
#[path = "private_root_agy_tests.rs"]
mod agy_tests;
