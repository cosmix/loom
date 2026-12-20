//! The refusals of [`super::profile_with`]: what a spec must hold before a
//! profile is rendered for it.
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::{SeatbeltBoundarySpec, SeatbeltHome, SESSIONS};
use crate::os_confine::roots::overlaps;
use crate::os_confine::seatbelt::{spellings, with_targets};

/// The refusals [`super::profile_with`] documents.
pub(super) fn validate(spec: &SeatbeltBoundarySpec) -> Result<()> {
    let writable = match &spec.home {
        SeatbeltHome::Codex(codex_home) => codex_roots(spec, codex_home)?,
        SeatbeltHome::Agy { run_dir, denied } => agy_roots(spec, run_dir, denied)?,
    };
    let writable: Vec<&PathBuf> = writable.iter().collect();
    refuse_covering("protected", &spec.protected, &writable)?;
    refuse_covering("hidden", &spec.hidden, &writable)?;
    refuse_writable_socket(&spec.proxy_socket, &writable)?;
    let roots = spec
        .read_roots
        .iter()
        .chain(&spec.protected)
        .chain(&spec.hidden);
    absolute(roots)
}

fn absolute<'a>(paths: impl IntoIterator<Item = &'a PathBuf>) -> Result<()> {
    for path in paths {
        anyhow::ensure!(path.is_absolute(), "{} is not absolute", path.display());
    }
    Ok(())
}

/// The roots a Codex spec writes below, once each is a canonical directory,
/// the home holds its sessions directory and no two overlap.
fn codex_roots(spec: &SeatbeltBoundarySpec, codex_home: &Path) -> Result<Vec<PathBuf>> {
    let named = [
        ("worktree", spec.worktree.as_path()),
        ("temp directory", spec.tmp.as_path()),
        ("Codex home", codex_home),
    ];
    for (what, path) in named {
        canonical_dir(what, path)?;
    }
    canonical_dir("Codex sessions directory", &codex_home.join(SESSIONS))?;
    for (index, (what, path)) in named.iter().enumerate() {
        for (other, other_path) in &named[index + 1..] {
            refuse_overlap((what, path), (other, other_path))?;
        }
    }
    Ok(named.map(|(_, path)| path.to_path_buf()).into())
}

/// The roots an agy spec writes below (the temp directory lies below the run
/// directory), once the worktree, the run directory and its `.gemini` are
/// canonical directories, the temp directory lies below the run directory,
/// the worktree and the run directory do not overlap, the worktree neither
/// contains nor lies inside a denied path, and no read root lies inside a
/// denied path unless it is the run directory or below it. A read root that
/// contains a denied path is accepted: the denies render after every read
/// allow.
fn agy_roots(
    spec: &SeatbeltBoundarySpec,
    run_dir: &Path,
    denied: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    absolute(denied)?;
    canonical_dir("worktree", &spec.worktree)?;
    canonical_dir("run directory", run_dir)?;
    canonical_dir("agy state directory", &run_dir.join(".gemini"))?;
    canonical_dir("temp directory", &spec.tmp)?;
    if spec.tmp == run_dir || !spec.tmp.starts_with(run_dir) {
        bail!(
            "the boundary's temp directory {} does not lie below the run directory {}",
            spec.tmp.display(),
            run_dir.display()
        );
    }
    refuse_overlap(("worktree", &spec.worktree), ("run directory", run_dir))?;
    let denied = with_targets(denied);
    for path in &denied {
        if overlaps(&spec.worktree, path) {
            bail!(
                "the worktree {} overlaps the denied path {}",
                spec.worktree.display(),
                path.display()
            );
        }
    }
    for root in &spec.read_roots {
        refuse_denied_read_root(root, run_dir, &denied)?;
    }
    Ok(vec![spec.worktree.clone(), run_dir.to_path_buf()])
}

/// Refuses the read root `root` when, resolved, it is or lies inside one of
/// `denied` and is not `run_dir` or below it: its read allow would render
/// before the deny and be taken away, or, below the run directory's
/// re-allow, expose nothing else.
fn refuse_denied_read_root(root: &Path, run_dir: &Path, denied: &[PathBuf]) -> Result<()> {
    let resolved_root = resolved(root);
    if resolved_root.starts_with(run_dir) {
        return Ok(());
    }
    if let Some(path) = denied
        .iter()
        .find(|path| resolved_root.starts_with(resolved(path)))
    {
        bail!(
            "the read root {} lies inside the denied path {}",
            root.display(),
            path.display()
        );
    }
    Ok(())
}

/// `path` resolved through its longest existing ancestor, so a root named
/// through a symlinked alias, or a path below one not yet created, meets its
/// target; a path with no existing ancestor is kept as given. The same
/// resolution as `os_confine::roots::overlaps`, which answers only whether
/// two paths overlap in either direction.
fn resolved(path: &Path) -> PathBuf {
    for ancestor in path.ancestors() {
        let Ok(canonical) = ancestor.canonicalize() else {
            continue;
        };
        return match path.strip_prefix(ancestor) {
            Ok(rest) if !rest.as_os_str().is_empty() => canonical.join(rest),
            _ => canonical,
        };
    }
    path.to_path_buf()
}

/// Refuses two named roots that are the same path or nest.
fn refuse_overlap(first: (&str, &Path), second: (&str, &Path)) -> Result<()> {
    let ((what, path), (other, other_path)) = (first, second);
    if overlaps(path, other_path) {
        bail!(
            "the boundary's {what} {} and {other} {} overlap",
            path.display(),
            other_path.display()
        );
    }
    Ok(())
}

/// Refuses a proxy socket that, in any spelling or at its target, lies below
/// a writable root: the worker could replace it with its own listener.
fn refuse_writable_socket(socket: &Path, writable: &[&PathBuf]) -> Result<()> {
    anyhow::ensure!(
        socket.is_absolute(),
        "the proxy socket {} is not absolute",
        socket.display()
    );
    let forms = with_targets(&[socket.to_path_buf()]);
    let spelled = forms.iter().flat_map(|form| spellings(form));
    for form in spelled {
        if let Some(root) = writable.iter().find(|root| form.starts_with(root)) {
            bail!(
                "the proxy socket {} lies below the writable {}",
                socket.display(),
                root.display()
            );
        }
    }
    Ok(())
}

/// `path` is an absolute directory reached without a symlink: a writable
/// root named through a link would let its target change under the rules.
fn canonical_dir(what: &str, path: &Path) -> Result<()> {
    let canonical = path
        .canonicalize()
        .with_context(|| format!("resolve the boundary's {what} {}", path.display()))?;
    if canonical != path {
        bail!(
            "the boundary's {what} {} is not canonical (it resolves to {}); a symlinked root is refused",
            path.display(),
            canonical.display()
        );
    }
    anyhow::ensure!(
        canonical.is_dir(),
        "the boundary's {what} {} is not a directory",
        path.display()
    );
    Ok(())
}

/// Refuses a `kind` path that, at its own spelling or its target, is or
/// contains a writable root: its deny would take that root away.
fn refuse_covering(kind: &str, paths: &[PathBuf], writable: &[&PathBuf]) -> Result<()> {
    for path in with_targets(paths) {
        if let Some(root) = writable.iter().find(|root| root.starts_with(&path)) {
            bail!(
                "the {kind} path {} covers the writable root {}",
                path.display(),
                root.display()
            );
        }
    }
    Ok(())
}
