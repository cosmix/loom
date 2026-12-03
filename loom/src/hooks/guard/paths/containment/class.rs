use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::hooks::guard::context::Context;

use super::current_worktree;
use super::normalize::{physical_directory, physical_prefix};
use super::scratch::scratch_root;
use super::worktree::split_worktree;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PathClass {
    State,
    Sibling,
    Worktree,
    Scratch,
    Outside,
}

pub(crate) struct Resolver<'a> {
    pub(super) ctx: &'a Context<'a>,
    pub(super) scratch_expand: bool,
    scratch: Option<PathBuf>,
    checkout: Option<Checkout>,
}

impl<'a> Resolver<'a> {
    pub(crate) fn new(ctx: &'a Context<'a>, scratch_expand: bool) -> Self {
        Self {
            ctx,
            scratch_expand,
            scratch: scratch_root(ctx),
            checkout: current_worktree(ctx).and_then(|root| Checkout::new(&root)),
        }
    }

    pub(in crate::hooks::guard::paths) fn scratch_root(&self) -> Option<&Path> {
        self.scratch.as_deref()
    }

    pub(crate) fn path_class(&self, abs: &Path) -> PathClass {
        if !abs.is_absolute() {
            return PathClass::Outside;
        }
        if let Some(class) = self
            .checkout
            .as_ref()
            .and_then(|checkout| checkout.class(abs))
        {
            return class;
        }
        if self.scratch_root().is_some_and(|root| {
            abs.starts_with(root)
                && self
                    .checkout
                    .as_ref()
                    .is_none_or(|checkout| !root.starts_with(&checkout.repo))
        }) {
            PathClass::Scratch
        } else {
            PathClass::Outside
        }
    }

    pub(crate) fn path_in_main_checkout(&self, abs: &Path) -> bool {
        let Some(checkout) = &self.checkout else {
            return false;
        };
        checkout.repo != Path::new("/")
            && abs.starts_with(&checkout.repo)
            && !self.ctx.var("HOME").is_some_and(|home| {
                physical_directory(Path::new(&home))
                    .ok()
                    .flatten()
                    .is_some_and(|home| home.starts_with(&checkout.repo))
            })
            && self.path_class(abs) == PathClass::Outside
    }
}

struct Checkout {
    repo: PathBuf,
    worktree: PathBuf,
    id: OsString,
    siblings: PathBuf,
    state: [PathBuf; 4],
}

impl Checkout {
    fn new(root: &Path) -> Option<Self> {
        let (repo, id, _) = split_worktree(root)?;
        let repo = physical_or_lexical(repo.to_path_buf());
        let work = repo.join(".loom/work");
        let git = repo.join(".git");
        Some(Self {
            worktree: physical_or_lexical(root.to_path_buf()),
            id: id.to_os_string(),
            siblings: physical_or_lexical(repo.join(".worktrees")),
            state: [
                physical_or_lexical(work.clone()),
                physical_or_lexical(git.clone()),
                work,
                git,
            ],
            repo,
        })
    }

    fn class(&self, abs: &Path) -> Option<PathClass> {
        if self.state.iter().any(|root| abs.starts_with(root)) {
            return Some(PathClass::State);
        }
        let rel = abs.strip_prefix(&self.siblings).ok();
        if let Some(id) = rel.and_then(|path| path.components().next()) {
            let id = id.as_os_str();
            if id != self.id && self.siblings.join(id) != self.worktree {
                return Some(PathClass::Sibling);
            }
        }
        abs.starts_with(&self.worktree)
            .then_some(PathClass::Worktree)
    }
}

fn physical_or_lexical(path: PathBuf) -> PathBuf {
    physical_prefix(&path).unwrap_or(path)
}
