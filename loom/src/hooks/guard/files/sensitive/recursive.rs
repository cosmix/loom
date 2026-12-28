//! What a search that walks a directory reads in it.

pub(super) mod exclusions;
pub(super) mod types;

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::DirEntry;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::super::super::context::Context;
use super::judge::{Closed, Judge};
use super::links::read_paths;
use crate::fs::sensitive::{sensitive_files_near, LinkReach};
use crate::process::run_bounded;

const GIT_BOUND: Duration = Duration::from_secs(2);

/// The files held to git's ignore rules in one deeper walk; a search finding
/// only ignored ones up to here is let through.
const IGNORABLE: usize = 64;

/// The files collected when the user listed extra ones: the refusal names what
/// leaves all of them out.
const LISTED: usize = 256;

/// One search of a directory.
pub(super) struct Walk<'a> {
    pub(super) root: &'a Path,
    /// Whether the search's own filters let it read the file at this path below
    /// the root, given what closes it.
    pub(super) reads: &'a dyn Fn(&str, Closed) -> bool,
    /// It leaves out what git ignores.
    pub(super) skips_ignored: bool,
    /// It goes below the root's own entries.
    pub(super) deep: bool,
    /// It follows the links it meets on the way down.
    pub(super) follows: bool,
}

/// The sensitive files `walk` reads, by their paths below its root: all those
/// directly in it, else the first one further down. With extra files listed, all
/// of them.
pub(super) fn reached(judge: &Judge, ctx: &Context, walk: &Walk) -> Vec<String> {
    let mut names = unignored(ctx, walk, direct(judge, walk));
    if judge.policy().has_extras() {
        if walk.deep {
            let mut below = unignored(ctx, walk, below(judge, walk));
            below.retain(|name| !names.contains(name));
            names.append(&mut below);
        }
        return names;
    }
    if names.is_empty() && walk.deep {
        names = unignored(ctx, walk, below(judge, walk));
        names.truncate(1);
    }
    names
}

fn direct(judge: &Judge, walk: &Walk) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(walk.root) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| Some((judge.closed(&entry.path())?, entry)))
        .filter_map(|(closed, entry)| Some((read_name(walk, &entry)?, closed)))
        .filter(|(name, closed)| (walk.reads)(name, *closed))
        .map(|(name, _)| name)
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The name under which `walk` reads the root's own `entry`. A walk that
/// follows no link reads one only where its target is a file of the root.
fn read_name(walk: &Walk, entry: &DirEntry) -> Option<String> {
    let name = |name: &OsStr| name.to_string_lossy().into_owned();
    let link = entry.file_type().ok()?.is_symlink();
    if walk.follows || !link {
        return Some(name(&entry.file_name()));
    }
    let target = entry.path().canonicalize().ok()?;
    let beside = target.parent() == Some(walk.root.canonicalize().ok()?.as_path());
    target.file_name().filter(|_| beside).map(name)
}

fn below(judge: &Judge, walk: &Walk) -> Vec<String> {
    let Ok(root) = walk.root.canonicalize() else {
        return Vec::new();
    };
    let reach = if walk.follows {
        LinkReach::Anywhere
    } else {
        LinkReach::WithinRoot
    };
    let relative = |file: &Path| {
        let below = file.strip_prefix(&root).unwrap_or(file);
        below.to_string_lossy().into_owned()
    };
    let reads = |file: &Path| {
        let closed = judge.closed(file);
        closed.is_some_and(|closed| (walk.reads)(&relative(file), closed))
    };
    let extras = judge.policy().has_extras();
    // Without ignore rules the first hit settles it.
    let files = match (extras, walk.skips_ignored) {
        (true, _) => LISTED,
        (false, true) => IGNORABLE,
        (false, false) => 1,
    };
    let mut found: Vec<PathBuf> = sensitive_files_near(&root, judge.policy(), reach, files, &reads);
    if walk.follows && (walk.skips_ignored || extras) && !found.is_empty() {
        // Ignore rules and exclusions hold for the path a file is read by, a
        // link's own.
        found = read_paths(&root, found);
    }
    found.iter().map(|file| relative(file)).collect()
}

/// `names` without those the search skips as ignored; all of them when git
/// cannot say.
fn unignored(ctx: &Context, walk: &Walk, mut names: Vec<String>) -> Vec<String> {
    if walk.skips_ignored && !names.is_empty() {
        let ignored = ignored(ctx, walk.root, &names).unwrap_or_default();
        names.retain(|name| !ignored.contains(name));
    }
    names
}

/// The `names` below `root` that git's ignore rules leave out, tracked or not,
/// as ripgrep reads those rules. `None` outside a repository, on a failure, and
/// for an ignored `root`: named outright, it is searched all the same.
fn ignored(ctx: &Context, root: &Path, names: &[String]) -> Option<HashSet<String>> {
    let mut git = ctx.command_for("git")?;
    git.env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .args(["-c", "core.fsmonitor=false", "-c", "core.quotePath=false"])
        .arg("-C")
        .arg(root)
        .args(["check-ignore", "--no-index", "--", "."])
        // A path outside the repository would make git refuse them all.
        .args(names.iter().filter(|name| Path::new(name).is_relative()));
    let output = run_bounded(&mut git, GIT_BOUND).ok()?.completed()?;
    // Exit 1 (none ignored) and 128 (no repository) leave every name.
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let ignored: HashSet<String> = text.lines().map(str::to_owned).collect();
    (!ignored.contains(".")).then_some(ignored)
}
