//! The kept checkout of a stage's base that the freeze job runs contracts in.
//!
//! Threat model. Read: the contract and harness files the caller names, once
//! each and through no link, from the stage worktree the implementers write;
//! nothing else of that worktree is read, a scaffold target included. Where: a
//! checkout of the base and a build cache under loom's own `stage-freeze`
//! directory, never the checkout `loom check --at-base` keeps nor the stage's
//! cache (`stage_cache::base_checkout`). Kept: a restore puts every file laid
//! here (`freeze_base_lay`) back to the base's and leaves ignored build output,
//! so the next freeze of the stage at this base is warm.
//!
//! Run: the plan's provision entries, which may use the network, then by the
//! caller the contracts, which are the writer's code and may leave any ignored
//! file in the checkout or the cache. A provision entry must never run what a
//! contract left (a planted `.venv/bin/python`), so the entries run only in a
//! checkout and a cache made fresh for them, before any contract has. A stamp
//! beside the checkout ([`BaseDirs::stamp`]) then records which entries ran. A
//! later freeze with the same entries finds it and provisions nothing; a stamp
//! that is missing or names other entries costs the checkout and its cache.
//! A confined run may write its checkout, its cache and its private scratch,
//! so it cannot write the stamp. A plan that sets `command_confinement:
//! inherit` gives its contracts no boundary at all, and none here either.

use std::collections::BTreeSet;
use std::os::fd::AsRawFd;
use std::path::{Component, Path, PathBuf};

use anyhow::{anyhow, ensure, Context, Result};

use super::child_base::{provision_checkout, provision_snapshot};
use super::freeze_run::prefix_of;
use crate::fs::safe_fs::{safe_create_new, safe_open_dirfd, safe_remove_empty_dir_in_workdir};
use crate::fs::safe_read::{is_not_found, read_to_string_no_follow};
use crate::models::stage::Stage;
use crate::stage_cache::base_checkout::{discard, ensure_freeze_dirs, restore_paths, BaseDirs};
use crate::stage_cache::StageCache;
use crate::stage_service::contracts::{locate, Site};
use crate::utils::sha256_hex;
use crate::verify::contracts::freeze::BASE_UNAVAILABLE_MARK;
use crate::verify::criteria::stage_cache_for;
use crate::verify::impact_tests::base::{common_dir, BaseCheckout};

/// Hex digits of the base commit an error shows.
const SHORT_COMMIT: usize = 12;

/// Most bytes of a stamp loom reads: a sha256 in hex.
const STAMP_MAX_BYTES: u64 = 64;

/// The base checkout of one freeze job, with its own build cache.
pub(super) struct FreezeCheckout {
    pub(super) checkout: BaseCheckout,
    cache: StageCache,
    /// Every path written or removed here, for the restore.
    pub(super) overlaid: Vec<String>,
    /// Those of `overlaid` that are the writer's deletions.
    pub(super) removed: Vec<String>,
    /// The directories made for `overlaid`, relative to the checkout.
    pub(super) made_dirs: BTreeSet<PathBuf>,
    /// The repository's common git directory, for the restore.
    common: String,
    base: String,
    /// The stage's working directory from the repository root, resolved in the
    /// worktree, which scaffold paths are relative to; "" at the root.
    pub(super) prefix: String,
}

impl FreezeCheckout {
    /// Check out `base` for `stage` and provision it, or reuse the provisioned
    /// checkout an earlier freeze restored. The error of a base that cannot be
    /// checked out or provisioned starts with [`BASE_UNAVAILABLE_MARK`].
    pub(super) fn prepare(work_dir: &Path, stage: &Stage, base: &str) -> Result<FreezeCheckout> {
        let entries = provision_snapshot(work_dir)?;
        let wanted = sha256_hex(&serde_json::to_vec(&entries)?);
        Self::prepare_with(work_dir, stage, base, &wanted, |short, checkout, cache| {
            provision_checkout(&entries, short, checkout, cache)
        })
    }

    /// [`Self::prepare`] with the entries' digest `wanted` and the `provision`
    /// that runs them, called only for a fresh checkout and cache.
    pub(super) fn prepare_with(
        work_dir: &Path,
        stage: &Stage,
        base: &str,
        wanted: &str,
        provision: impl FnOnce(&str, &BaseCheckout, &StageCache) -> Result<()>,
    ) -> Result<FreezeCheckout> {
        ensure!(
            crate::validation::lower_hex(base, &[40, 64]),
            "{BASE_UNAVAILABLE_MARK}{base:?} is no commit id"
        );
        let short = &base[..SHORT_COMMIT];
        let unavailable = |error: anyhow::Error| {
            anyhow!("{BASE_UNAVAILABLE_MARK}{short} could not be checked out: {error:#}")
        };
        let site = locate(work_dir, stage)?;
        let cache = stage_cache_for(work_dir, &stage.id).map_err(unavailable)?;
        let (made, dirs, warm) =
            Self::check_out(&cache, &site, base, wanted).map_err(unavailable)?;
        if !warm {
            provision(short, &made.checkout, &made.cache)?;
        }
        write_stamp(&dirs.stamp(), wanted).map_err(unavailable)?;
        Ok(made)
    }

    /// The checkout, its directories and whether both it and the cache are the
    /// ones an earlier freeze provisioned for `wanted`; when not, both are
    /// fresh. The stamp is taken away first and written again only once the
    /// checkout is provisioned, so a job killed in between leaves none.
    fn check_out(
        cache: &StageCache,
        site: &Site,
        base: &str,
        wanted: &str,
    ) -> Result<(Self, BaseDirs, bool)> {
        let mut dirs = ensure_freeze_dirs(cache, base)?;
        let stamped = read_stamp(&dirs.stamp()).as_deref() == Some(wanted);
        discard(&dirs.stamp())?;
        if !stamped {
            discard(&dirs.checkout)?;
        }
        let checkout = BaseCheckout::kept(&dirs.checkout, &site.worktree_root, base)?;
        // A checkout a killed run left dirty was made again just now.
        let warm = stamped && checkout.reused();
        if !warm {
            discard(dirs.cache.root())?;
            dirs = ensure_freeze_dirs(cache, base)?;
        }
        let made = Self {
            checkout,
            cache: dirs.cache.clone(),
            overlaid: Vec::new(),
            removed: Vec::new(),
            made_dirs: BTreeSet::new(),
            common: common_dir(&site.worktree_root)?,
            base: base.to_string(),
            prefix: prefix_of(site)?,
        };
        Ok((made, dirs, warm))
    }

    /// The directory a contract of `working_dir` runs in; the checkout's top
    /// for `""` and `"."`.
    pub(super) fn run_root(&self, working_dir: &str) -> PathBuf {
        let mut root = self.checkout.root().to_path_buf();
        let components = Path::new(working_dir).components();
        root.extend(components.filter(|component| matches!(component, Component::Normal(_))));
        root
    }

    /// The freeze's own build cache, which no stage session or worker writes.
    pub(super) fn cache(&self) -> &StageCache {
        &self.cache
    }

    /// Put every file laid or removed here back to the base's, trying each
    /// one, then remove the directories made for them that are empty again;
    /// the first error is returned. Ignored build output stays.
    pub(super) fn restore_base(self) -> Result<()> {
        let root = self.checkout.root();
        let restored = restore_paths(root, &self.common, &self.base, &self.overlaid);
        restored.and(self.remove_made_dirs())
    }

    /// Left in place, an empty directory would keep a later freeze from laying
    /// a file at its path, and git reports none.
    fn remove_made_dirs(&self) -> Result<()> {
        let root = safe_open_dirfd(self.checkout.root())?;
        // A directory sorts before what it holds.
        for dir in self.made_dirs.iter().rev() {
            match safe_remove_empty_dir_in_workdir(root.as_raw_fd(), dir) {
                Err(error) if !is_not_found(&error) => {
                    return Err(error).context("cannot clear the base checkout");
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// The digest in the stamp at `path`; `None` for a stamp that is missing or no
/// file loom wrote.
fn read_stamp(path: &Path) -> Option<String> {
    read_to_string_no_follow(path, STAMP_MAX_BYTES).ok()
}

fn write_stamp(path: &Path, digest: &str) -> Result<()> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        anyhow::bail!("{} names no stamp", path.display());
    };
    safe_create_new(parent, Path::new(name), digest.as_bytes())
        .with_context(|| format!("cannot write {}", path.display()))
}
