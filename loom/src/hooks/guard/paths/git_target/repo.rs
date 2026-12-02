use std::path::Path;
use std::process::Output;
use std::time::Duration;

use crate::hooks::guard::context::Context;
use crate::process::run_bounded;

use super::super::containment::{PathClass, Resolver};

// A failed probe can lead to init proof. A timeout or unusable output cannot.
pub(super) fn repo_in_scratch(
    ctx: &Context<'_>,
    resolver: &Resolver<'_>,
    dir: &Path,
) -> Option<bool> {
    let output = rev_parse(
        ctx,
        dir,
        &["--show-toplevel", "--absolute-git-dir", "--git-common-dir"],
        None,
    )?;
    if !output.status.success() {
        return Some(false);
    }
    let stdout = std::str::from_utf8(&output.stdout).ok()?;
    let paths: Vec<_> = stdout.split_terminator('\n').collect();
    if paths.len() != 3 || paths.contains(&"") {
        return None;
    }
    Some(paths.iter().all(|path| {
        resolver
            .normalize_path(dir, path)
            .is_some_and(|path| resolver.path_class(&path) == PathClass::Scratch)
    }))
}

pub(super) fn no_repo(ctx: &Context<'_>, resolver: &Resolver<'_>, dir: &Path) -> bool {
    let Some(ancestor) = dir.ancestors().find(|ancestor| ancestor.is_dir()) else {
        return false;
    };
    if resolver.path_class(ancestor) != PathClass::Scratch {
        return false;
    }
    let Some(root) = resolver.scratch_root() else {
        return false;
    };
    // Git ignores a ceiling at its starting directory.
    let ceiling = if ancestor == root {
        root.parent().unwrap_or(Path::new("/"))
    } else {
        root
    };
    if ceiling.as_os_str().as_encoded_bytes().contains(&b':') {
        return false;
    }
    rev_parse(ctx, ancestor, &["--git-dir"], Some(ceiling))
        .is_some_and(|output| output.status.code() == Some(128))
}

fn rev_parse(
    ctx: &Context<'_>,
    dir: &Path,
    args: &[&str],
    ceiling: Option<&Path>,
) -> Option<Output> {
    let mut command = ctx.command_for("git")?;
    command
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .arg("-C")
        .arg(dir)
        .arg("rev-parse")
        .args(args);
    if let Some(ceiling) = ceiling {
        command.env("GIT_CEILING_DIRECTORIES", ceiling);
    }
    run_bounded(&mut command, Duration::from_secs(2))
        .ok()?
        .completed()
}
