//! The filesystem half of `loom docs move`: read every input it rewrites
//! before the first rename, rename the tree, write the rewrites, and undo all
//! of it when a write fails.

use std::ffi::OsString;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use super::rewrite;
use crate::fs::cache_io::atomic_write;
use crate::fs::docs_root::DocsRoot;

/// One file the move rewrites: where it lives after the rename, its content
/// before the move, and its new content.
pub(super) struct Rewrite {
    label: &'static str,
    path: PathBuf,
    original: String,
    content: String,
    /// The file's permission mode, which a rewrite and a restore both keep.
    mode: u32,
}

/// How the tree was renamed, so it can be renamed back.
pub(super) enum Moved {
    /// The whole root, into an absent target.
    Whole,
    /// These top-level entries, in order, into an existing target.
    Entries(Vec<OsString>),
}

#[cfg(test)]
thread_local! {
    static FAULT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Make the step named `point` (`rename:<entry>`, `rename`, `write:<label>`, `settings`)
/// fail on this thread; `None` clears it.
#[cfg(test)]
pub(super) fn inject_fault(point: Option<&str>) {
    FAULT.with(|fault| *fault.borrow_mut() = point.map(str::to_owned));
}

/// The test seam: an injected failure at `point`, otherwise nothing.
pub(super) fn fault(point: &str) -> io::Result<()> {
    #[cfg(test)]
    if FAULT.with(|fault| fault.borrow().as_deref() == Some(point)) {
        return Err(io::Error::other(format!("injected failure at {point}")));
    }
    let _ = point;
    Ok(())
}

/// The UTF-8 content and permission mode of the regular file at `path`, `None`
/// when it is absent. A symlink or any other non-file refuses: the move would
/// write through it.
fn read_regular(path: &Path) -> Result<Option<(String, u32)>> {
    let mode = match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("inspecting {}", path.display())),
        Ok(meta) if !meta.file_type().is_file() => {
            bail!(
                "{} is not a regular file; loom docs move refuses to rewrite it",
                path.display()
            )
        }
        Ok(meta) => meta.permissions().mode(),
    };
    std::fs::read_to_string(path)
        .map(|content| Some((content, mode)))
        .with_context(|| format!("reading {} (it must be UTF-8 text)", path.display()))
}

/// The directories on the way to the summary store must be real directories,
/// not symlinks: `read_dir` through one would rewrite files outside the repo.
/// A missing one means there are no summaries.
fn check_summaries_path(repo_root: &Path, summaries: &Path) -> Result<bool> {
    let mut prefix = repo_root.to_path_buf();
    for part in summaries.components() {
        prefix.push(part);
        match std::fs::symlink_metadata(&prefix) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => {
                return Err(error).with_context(|| format!("inspecting {}", prefix.display()))
            }
            Ok(meta) if !meta.file_type().is_dir() => bail!(
                "{} is not a real directory (a symlink or a file); loom docs move refuses to \
                 rewrite summaries through it",
                prefix.display()
            ),
            Ok(_) => {}
        }
    }
    Ok(true)
}

/// Every regular `*.md` file below `dir`, never following a symlink. An entry
/// that is neither a directory nor a regular file refuses the move.
fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let entries = std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))?;
    for entry in entries {
        let entry = entry.with_context(|| format!("reading {}", dir.display()))?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            markdown_files(&path, out)?;
        } else if !kind.is_file() {
            bail!(
                "{} is not a regular file or directory; loom docs move refuses to move summaries holding it",
                path.display()
            );
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
    Ok(())
}

/// Read `path` now; when `compute` changes its content, record a rewrite that
/// writes the result to `after` once the tree has moved.
fn plan_one(
    out: &mut Vec<Rewrite>,
    label: &'static str,
    path: &Path,
    after: PathBuf,
    compute: impl FnOnce(&str) -> Result<Option<String>>,
) -> Result<()> {
    let Some((original, mode)) = read_regular(path)? else {
        return Ok(());
    };
    if let Some(content) = compute(&original)? {
        out.push(Rewrite {
            label,
            path: after,
            original,
            content,
            mode,
        });
    }
    Ok(())
}

/// Read and rewrite, in memory, every input the move changes. Any read or
/// parse failure refuses before the first rename.
pub(super) fn collect(repo_root: &Path, old: &DocsRoot, new: &DocsRoot) -> Result<Vec<Rewrite>> {
    let mut out = Vec::new();
    let gitignore = repo_root.join(".gitignore");
    plan_one(
        &mut out,
        "gitignore",
        &gitignore,
        gitignore.clone(),
        |text| Ok(rewrite::gitignore(text, old, new)),
    )?;
    let config = repo_root.join(".loom").join("config.toml");
    plan_one(&mut out, "config", &config, config.clone(), |text| {
        rewrite::prose_roots(text, old, new)
    })?;
    let mut summaries = Vec::new();
    if check_summaries_path(repo_root, &old.summaries())? {
        markdown_files(&repo_root.join(old.summaries()), &mut summaries)?;
    }
    summaries.sort();
    let old_dir = repo_root.join(old.path());
    for summary in summaries {
        let after = repo_root
            .join(new.path())
            .join(summary.strip_prefix(&old_dir)?);
        plan_one(&mut out, "summary", &summary, after, |text| {
            Ok(rewrite::summary_front(text, old, new))
        })?;
    }
    let refs = repo_root
        .join(".loom")
        .join("work")
        .join("target-guard.refs");
    plan_one(&mut out, "refs", &refs, refs.clone(), |text| {
        Ok(rewrite::guard_refs(text, old, new))
    })?;
    Ok(out)
}

/// Rename `old_dir` to `new_dir`: one rename into an absent target, otherwise
/// entry by entry, renaming completed entries back when one fails.
pub(super) fn rename_tree(old_dir: &Path, new_dir: &Path) -> Result<Moved> {
    if !path_exists(new_dir)? {
        fault("rename")
            .and_then(|()| std::fs::rename(old_dir, new_dir))
            .with_context(|| format!("renaming {} to {}", old_dir.display(), new_dir.display()))?;
        return Ok(Moved::Whole);
    }
    let mut names = std::fs::read_dir(old_dir)
        .with_context(|| format!("reading {}", old_dir.display()))?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<io::Result<Vec<_>>>()?;
    names.sort();
    let mut done = Vec::new();
    for name in names {
        let point = format!("rename:{}", name.to_string_lossy());
        if let Err(error) =
            fault(&point).and_then(|()| std::fs::rename(old_dir.join(&name), new_dir.join(&name)))
        {
            let error = anyhow!(error).context(format!(
                "moving {} into {}",
                old_dir.join(&name).display(),
                new_dir.display()
            ));
            return Err(match undo_rename(old_dir, new_dir, &Moved::Entries(done)) {
                Ok(()) => error.context("the entries already moved were put back"),
                Err(undo) => {
                    error.context(format!("putting the moved entries back failed: {undo:#}"))
                }
            });
        }
        done.push(name);
    }
    Ok(Moved::Entries(done))
}

/// Rename the tree back: the single rename, or the entries in reverse order.
pub(super) fn undo_rename(old_dir: &Path, new_dir: &Path, moved: &Moved) -> Result<()> {
    match moved {
        Moved::Whole => std::fs::rename(new_dir, old_dir).with_context(|| {
            format!(
                "renaming {} back to {}",
                new_dir.display(),
                old_dir.display()
            )
        }),
        Moved::Entries(names) => {
            if !path_exists(old_dir)? {
                std::fs::create_dir(old_dir)
                    .with_context(|| format!("recreating {}", old_dir.display()))?;
            }
            for name in names.iter().rev() {
                std::fs::rename(new_dir.join(name), old_dir.join(name))
                    .with_context(|| format!("moving {} back", new_dir.join(name).display()))?;
            }
            Ok(())
        }
    }
}

/// Write `content` atomically, then give the file `mode`: the atomic write
/// publishes a new file at `0o666` under the umask, which would otherwise widen
/// or narrow the mode of a private config.
fn write_with_mode(path: &Path, content: &str, mode: u32) -> Result<()> {
    atomic_write(path, content)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
        .with_context(|| format!("restoring the mode of {}", path.display()))
}

/// Write every rewrite in order. On a failure, restore the files already
/// written from their content before the move, and return the error naming the
/// failed file and step. The failed file is not restored: each write is atomic,
/// so it still holds its old content, and writing it again could only fail
/// again and mask the real cause.
pub(super) fn write_all(rewrites: &[Rewrite]) -> Result<()> {
    for (index, rewrite) in rewrites.iter().enumerate() {
        let written = fault(&format!("write:{}", rewrite.label))
            .map_err(anyhow::Error::from)
            .and_then(|()| write_with_mode(&rewrite.path, &rewrite.content, rewrite.mode));
        if let Err(error) = written {
            let error = error.context(format!(
                "rewriting {} ({} step)",
                rewrite.path.display(),
                rewrite.label
            ));
            return Err(match restore(&rewrites[..index]) {
                Ok(()) => error,
                Err(undo) => error.context(format!("restoring rewritten files failed: {undo:#}")),
            });
        }
    }
    Ok(())
}

/// Put back the content every rewrite held before the move, newest first.
pub(super) fn restore(rewrites: &[Rewrite]) -> Result<()> {
    let mut first_error = None;
    for rewrite in rewrites.iter().rev() {
        if let Err(error) = write_with_mode(&rewrite.path, &rewrite.original, rewrite.mode) {
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or(Ok(()), Err)
}

/// Whether anything exists at `path`, without following a symlink.
fn path_exists(path: &Path) -> Result<bool> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("inspecting {}", path.display())),
    }
}

#[cfg(test)]
mod tests;
