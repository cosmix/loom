//! Reading, listing and deleting the draft files under `<runtime>/kickoffs`.
//!
//! Only `<canonical uuid>.json` names are ever read, so a temp file or a stray name is
//! ignored, and a session id never becomes a path before it passed [`canonical`].

use std::fs;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

use super::delete::held_by_head;
use super::{canonical, encode, Draft, MAX_FILE_BYTES};
use crate::fs::plan_lifecycle::{DONE_PREFIX, IN_PROGRESS_PREFIX, RETIRED_PREFIX};
use crate::fs::safe_fs::{safe_open_dirfd, safe_remove_in_workdir, safe_replace_outside_workdir};
use crate::fs::safe_read::read_bounded;
use crate::plan_server::context::PlanContext;
use crate::planning::slug::plan_slug;

/// The directory of the draft files, inside the runtime directory.
pub(super) const DIR: &str = "kickoffs";

/// How long a draft is kept after its last change.
const KEEP_DAYS: i64 = 30;

pub(super) struct Files {
    dir: PathBuf,
    root: PathBuf,
}

impl Files {
    pub(super) fn new(ctx: &PlanContext) -> Files {
        Files {
            dir: ctx.runtime().dir.join(DIR),
            root: ctx.root().to_path_buf(),
        }
    }

    /// The file of `session`, which must be canonical.
    pub(super) fn path(&self, session: &str) -> PathBuf {
        self.dir.join(format!("{session}.json"))
    }

    /// The draft of `session`. A missing file is `None`; one that cannot be read, exceeds the
    /// read cap, does not parse or breaks a cap is skipped with a warning and left in place.
    pub(super) fn load(&self, session: &str) -> Option<Draft> {
        if !canonical(session) || fs::symlink_metadata(self.path(session)).is_err() {
            return None;
        }
        let name = format!("{session}.json");
        let bytes = match read_bounded(&self.dir, Path::new(&name), MAX_FILE_BYTES) {
            Ok(bytes) => bytes,
            Err(error) => return skipped(session, &format!("{error:#}")),
        };
        let draft: Draft = match serde_json::from_slice(&bytes) {
            Ok(draft) => draft,
            Err(error) => return skipped(session, &error),
        };
        if draft.session != session || !draft.within_caps() {
            return skipped(session, &"it names another session or breaks a limit");
        }
        Some(draft)
    }

    /// The session ids of the draft files, in no order.
    pub(super) fn sessions(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let names = entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
        let sessions = names.filter_map(|name| name.strip_suffix(".json").map(str::to_owned));
        sessions.filter(|session| canonical(session)).collect()
    }

    /// Delete the file of `session`; false when it was not there or could not go.
    pub(super) fn remove(&self, session: &str) -> bool {
        if !canonical(session) || fs::symlink_metadata(self.path(session)).is_err() {
            return false;
        }
        let name = format!("{session}.json");
        let removed = safe_open_dirfd(&self.dir)
            .and_then(|dirfd| safe_remove_in_workdir(dirfd.as_raw_fd(), Path::new(&name)));
        if let Err(error) = &removed {
            tracing::warn!(session, "kickoff draft not removed: {error:#}");
        }
        removed.is_ok()
    }

    /// Landed when the finished session's target exists, a locked plan spelling exists, or the
    /// draft is not live and its target is committed at HEAD. The git check runs last, so a draft
    /// the cheaper rules decide spawns no process; a git that cannot answer reads as not landed,
    /// which keeps the draft.
    pub(super) fn landed(&self, draft: &Draft) -> bool {
        let Some(target) = draft.target.as_deref() else {
            return false;
        };
        let exists = |rel: &Path| fs::symlink_metadata(self.root.join(rel)).is_ok();
        (draft.finished && exists(Path::new(target)))
            || locked_spellings(Path::new(target))
                .iter()
                .any(|rel| exists(rel))
            || (!draft.live && held_by_head(&self.root, Path::new(target)).unwrap_or(false))
    }

    /// Delete every draft last changed more than [`KEEP_DAYS`] before `now`, then clear the
    /// stored `live` flag of the rest ([`Files::clear_live`]). It runs once at server start,
    /// when no session runs, so the flag (the state the last server left) says nothing and is
    /// ignored. Returns how many drafts were deleted.
    pub(super) fn sweep(&self, now: DateTime<Utc>) -> usize {
        let cutoff = now - chrono::Duration::days(KEEP_DAYS);
        let expired = |draft: &Draft| draft.updated() < cutoff;
        let sessions = self.sessions();
        let drafts = sessions.iter().filter_map(|session| self.load(session));
        let old: Vec<String> = drafts.filter(expired).map(|draft| draft.session).collect();
        let removed = old.iter().filter(|session| self.remove(session)).count();
        self.clear_live();
        removed
    }

    /// Clear the stored `live` flag of every draft that has it set, writing each file back
    /// atomically. It runs once at server start, when no session runs: a crash leaves the flag
    /// true, and [`Files::landed`] would never count that draft's committed target as landed.
    /// A file that cannot be written keeps its flag.
    fn clear_live(&self) {
        let Some(runtime) = self.dir.parent() else {
            return;
        };
        let sessions = self.sessions();
        let drafts = sessions.iter().filter_map(|session| self.load(session));
        for mut draft in drafts.filter(|draft| draft.live) {
            draft.live = false;
            let written = encode::within_cap(&draft).and_then(|bytes| {
                safe_replace_outside_workdir(&self.path(&draft.session), runtime, &bytes)
            });
            if let Err(error) = written {
                tracing::warn!(session = %draft.session, "kickoff draft keeps its live flag: {error:#}");
            }
        }
    }
}

fn skipped(session: &str, why: &dyn std::fmt::Display) -> Option<Draft> {
    tracing::warn!(session, "kickoff draft skipped: {why}");
    None
}

/// For a plan `target`, every locked file name the plan can have: the `IN_PROGRESS-`, `DONE-`
/// and `RETIRED-` spellings beside it and under `archive/`, and the bare spelling under
/// `archive/`. `target` itself is not one. A target that is not a plan file (a feature's
/// `index.md`) has none.
pub(super) fn locked_spellings(target: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    let (Some(dir), Some(name)) = (target.parent(), target.file_name().and_then(|n| n.to_str()))
    else {
        return all;
    };
    let Some(slug) = plan_slug(name) else {
        return all;
    };
    all.push(dir.join("archive").join(format!("PLAN-{slug}.md")));
    for prefix in [IN_PROGRESS_PREFIX, DONE_PREFIX, RETIRED_PREFIX] {
        let file = format!("{prefix}PLAN-{slug}.md");
        all.push(dir.join(&file));
        all.push(dir.join("archive").join(file));
    }
    all
}
