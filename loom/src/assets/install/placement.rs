//! Placing the embedded skill directories, shared by the Claude, Codex and agy
//! installs: each puts the same skill trees under a resident `skills/` root
//! or a catalog root, and differs only in the client's own skills it adds.

use anyhow::{ensure, Context, Result};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path};

use crate::assets::Asset;
use crate::skills::{is_core_skill, SkillLayout};

/// How many skills one client got in each of its two roots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillCounts {
    pub resident: usize,
    pub catalogued: usize,
}

/// Every skill directory loom may place in `<codex>/skills`, under either
/// layout: each shared skill, each command skill and each Codex-only one.
pub(crate) fn codex_skill_dir_names() -> BTreeSet<&'static str> {
    use crate::assets::{CODEX_SKILLS, COMMAND_SKILLS, SKILLS};
    [SKILLS, COMMAND_SKILLS, CODEX_SKILLS]
        .into_iter()
        .flat_map(skill_names)
        .collect()
}

/// Install the `shared` skills and one client's `own` ones. An own skill is
/// always resident and replaces the shared skill of the same name; a shared
/// one is resident when it is core or `layout` is `All`, else catalogued.
///
/// Only directories the two tables name are touched, so a skill the operator
/// added under another name survives.
pub(super) fn install_skills(
    skills_dir: &Path,
    catalog_dir: &Path,
    shared: &[Asset],
    own: &[Asset],
    layout: SkillLayout,
) -> Result<SkillCounts> {
    let own_names = skill_names(own);
    let mut counts = SkillCounts {
        resident: 0,
        catalogued: 0,
    };
    for name in skill_names(shared).union(&own_names) {
        let is_own = own_names.contains(name);
        let in_skills = is_own || layout == SkillLayout::All || is_core_skill(name);
        let source = if is_own { own } else { shared };
        place_skill(name, source, skills_dir, catalog_dir, in_skills)?;
        if in_skills {
            counts.resident += 1;
        } else {
            counts.catalogued += 1;
        }
    }
    if layout == SkillLayout::All {
        remove_empty_catalog(catalog_dir)?;
    }
    Ok(counts)
}

/// The distinct skill names in an asset table (the first path component).
fn skill_names(assets: &[Asset]) -> BTreeSet<&'static str> {
    assets
        .iter()
        .filter_map(|(path, _)| path.split_once('/').map(|(name, _)| name))
        .collect()
}

/// Write `name` into its chosen root and clear it out of the other one.
///
/// The destination is written before the other location is removed, so a
/// failed write never leaves the skill missing from both roots.
///
/// A symlinked destination is unlinked and replaced by a real directory, the
/// opposite of the doctrine files, which are deliberately written through their
/// link. The two differ because a skill directory is pruned: following the link
/// would let `prune_dir` delete files outside the tree loom was asked to write.
pub(in crate::assets) fn place_skill(
    name: &str,
    assets: &[Asset],
    skills_dir: &Path,
    catalog_dir: &Path,
    in_skills: bool,
) -> Result<()> {
    let (dest, other) = if in_skills {
        (skills_dir.join(name), catalog_dir.join(name))
    } else {
        (catalog_dir.join(name), skills_dir.join(name))
    };
    if let Some(metadata) = symlink_metadata(&dest)? {
        if !metadata.is_dir() {
            remove_file(&dest)?;
        }
    }
    write_skill(&dest, assets, name)?;
    prune_skill(&dest, assets, name)?;
    remove_any(&other)
}

fn write_skill(root: &Path, assets: &[Asset], name: &str) -> Result<()> {
    for &(path, content) in assets {
        let Some((asset_name, relative)) = path.split_once('/') else {
            continue;
        };
        if asset_name == name {
            let dest = root.join(relative);
            let parent = dest
                .parent()
                .context("Embedded skill destination has no parent directory")?;
            clear_non_directory_ancestors(root, parent)?;
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create {}", parent.display()))?;
            write_skill_file(&dest, content)?;
        }
    }
    Ok(())
}

/// Replace the leaf itself, never following a symlink to an external file.
/// A directory at a file path is an error, leaving it and the other root intact.
fn write_skill_file(dest: &Path, content: &str) -> Result<()> {
    let existing = symlink_metadata(dest)?;
    ensure!(
        !existing.as_ref().is_some_and(fs::Metadata::is_dir),
        "Skill file destination {} is a directory",
        dest.display()
    );
    let parent = dest.parent().context("Skill file has no parent")?;
    let mut temp = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o666))
        .tempfile_in(parent)
        .with_context(|| format!("Failed to create temporary file in {}", parent.display()))?;
    if let Some(metadata) = existing.filter(|metadata| metadata.is_file()) {
        temp.as_file().set_permissions(metadata.permissions())?;
    }
    temp.write_all(content.as_bytes())
        .with_context(|| format!("Failed to write {}", dest.display()))?;
    temp.persist(dest)
        .with_context(|| format!("Failed to replace {}", dest.display()))?;
    Ok(())
}

/// Unlink any non-directory sitting where a subdirectory belongs, between
/// `root` and `parent`, before `create_dir_all` walks the same path.
///
/// `create_dir_all` follows an existing symlinked directory rather than
/// replacing it, so a subdirectory that happens to be a symlink would send
/// every asset under it to wherever the link points, outside the tree loom
/// was asked to write. `place_skill` already applies this unlink-and-replace
/// policy to the skill root itself; this extends it to every component below
/// it, which today's asset table never nests deep enough to exercise, but a
/// future skill with a subdirectory would otherwise hit silently.
fn clear_non_directory_ancestors(root: &Path, parent: &Path) -> Result<()> {
    let relative = parent
        .strip_prefix(root)
        .context("Skill destination parent is not under its root")?;
    // `strip_prefix` only rejects an absolute asset key; a relative one
    // containing a `..` component still lexically "starts with" `root`
    // (`root/..` is itself a real directory), so it passes `strip_prefix` and
    // would send `create_dir_all`/`fs::write` below outside `root` with
    // nothing here to stop them. Requiring every remaining component to be
    // `Normal` closes that gap at runtime, alongside the compile-time
    // `assert_clean_keys` check on the embedded tables themselves.
    ensure!(
        relative
            .components()
            .all(|component| matches!(component, Component::Normal(_))),
        "Skill destination {} escapes its root {} via a non-normal path component",
        parent.display(),
        root.display()
    );
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component);
        if let Some(metadata) = symlink_metadata(&current)? {
            if !metadata.is_dir() {
                remove_any(&current)?;
            }
        }
    }
    Ok(())
}

/// Drop anything under `root` the current asset table no longer ships, so a
/// file removed from a skill upstream does not linger forever.
///
/// Only directories named by the asset table are ever pruned, which keeps an
/// operator's own skill directories out of reach.
fn prune_skill(root: &Path, assets: &[Asset], name: &str) -> Result<()> {
    let keep: BTreeSet<&Path> = assets
        .iter()
        .filter_map(|(path, _)| path.split_once('/'))
        .filter(|(asset_name, _)| *asset_name == name)
        .map(|(_, relative)| Path::new(relative))
        .collect();
    // Without this, a `name` absent from `assets` would prune everything under
    // `root` instead of failing: an emptied directory, not an error.
    ensure!(
        !keep.is_empty(),
        "The asset table ships no files for the skill {name}"
    );
    prune_dir(root, root, &keep)
}

fn prune_dir(dir: &Path, root: &Path, keep: &BTreeSet<&Path>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("Failed to read {}", dir.display()))? {
        let entry = entry.with_context(|| format!("Failed to inspect {}", dir.display()))?;
        let path = entry.path();
        let is_dir = entry
            .file_type()
            .with_context(|| format!("Failed to inspect {}", path.display()))?
            .is_dir();
        if is_dir {
            prune_dir(&path, root, keep)?;
            remove_if_empty(&path)?;
        } else if !keep.contains(path.strip_prefix(root)?) {
            remove_file(&path)?;
        }
    }
    Ok(())
}

fn remove_if_empty(dir: &Path) -> Result<()> {
    let empty = fs::read_dir(dir)
        .with_context(|| format!("Failed to read {}", dir.display()))?
        .next()
        .is_none();
    if empty {
        fs::remove_dir(dir).with_context(|| format!("Failed to remove {}", dir.display()))?;
    }
    Ok(())
}

/// Remove `path` whatever it is: a plain file or a symlink where a skill
/// directory is expected would make `remove_dir_all` fail with `ENOTDIR` and
/// abort the install half-written.
fn remove_any(path: &Path) -> Result<()> {
    let Some(metadata) = symlink_metadata(path)? else {
        return Ok(());
    };
    if metadata.is_dir() {
        fs::remove_dir_all(path).with_context(|| format!("Failed to remove {}", path.display()))
    } else {
        remove_file(path)
    }
}

/// `path`'s own metadata, following no link, and `None` when nothing is there.
pub(super) fn symlink_metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    match path.symlink_metadata() {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Failed to inspect {}", path.display())),
    }
}

fn remove_file(path: &Path) -> Result<()> {
    fs::remove_file(path).with_context(|| format!("Failed to remove {}", path.display()))
}

/// Drop the catalog directory once the `All` layout has emptied it.
///
/// A symlinked catalog is left alone: `is_dir` would follow the link and send
/// `remove_dir` at the link path, which fails with `ENOTDIR`.
fn remove_empty_catalog(catalog_dir: &Path) -> Result<()> {
    if symlink_metadata(catalog_dir)?.is_some_and(|metadata| metadata.is_dir()) {
        remove_if_empty(catalog_dir)?;
    }
    Ok(())
}
