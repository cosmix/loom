//! The managed doctrine documents: `CLAUDE.md`, `AGENTS.md` and `GEMINI.md`.

use anyhow::{bail, Context, Result};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use super::{backup_path, ensure_not_dangling_symlink, placement, InstallPaths};

/// Each doctrine destination with the body it receives.
fn destinations(paths: &InstallPaths) -> [(PathBuf, &'static str); 3] {
    [
        (
            paths.claude_dir.join("CLAUDE.md"),
            crate::assets::CLAUDE_MD_TEMPLATE,
        ),
        (
            paths.codex_dir.join("AGENTS.md"),
            crate::assets::AGENTS_MD_TEMPLATE,
        ),
        (
            paths.gemini_dir.join("GEMINI.md"),
            crate::assets::AGENTS_MD_TEMPLATE,
        ),
    ]
}

/// Refuse a dangling destination, and two destinations that are one file but
/// would receive different bodies: the later write would replace the earlier.
pub(super) fn check_destinations(paths: &InstallPaths) -> Result<()> {
    let mut seen: Vec<((u64, u64), PathBuf, &str)> = Vec::new();
    for (dest, body) in destinations(paths) {
        ensure_not_dangling_symlink(&dest)?;
        if placement::symlink_metadata(&dest)?.is_none() {
            continue;
        }
        let metadata =
            fs::metadata(&dest).with_context(|| format!("Failed to inspect {}", dest.display()))?;
        let file = (metadata.dev(), metadata.ino());
        if let Some((_, other, _)) = seen.iter().find(|(id, _, own)| *id == file && *own != body) {
            bail!(
                "{} and {} are the same file but receive different content; unlink one, then reinstall",
                other.display(),
                dest.display()
            );
        }
        seen.push((file, dest, body));
    }
    Ok(())
}

/// Write the three managed doctrine files, returning any backups they displaced.
pub(in crate::assets) fn install_doctrine(paths: &InstallPaths) -> Result<Vec<PathBuf>> {
    check_destinations(paths)?;
    let mut backups = Vec::new();
    for (dest, body) in destinations(paths) {
        if let Some(backup) = write_managed_file(&dest, body)? {
            backups.push(backup);
        }
    }
    Ok(backups)
}

/// Write the managed document at `dest`, returning the backup it displaced.
///
/// A file still carrying loom's header is loom's own output, so a stale one is
/// refreshed in place: backing it up would preserve nothing but an older copy
/// of the same template. Only a file loom did not write is ever backed up.
///
/// A symlink whose target is gone is refused rather than written through: the
/// write would follow the link and create a file outside the tree loom was
/// asked to install into, with no backup taken and nothing reported.
fn write_managed_file(dest: &Path, body: &str) -> Result<Option<PathBuf>> {
    ensure_not_dangling_symlink(dest)?;
    if placement::symlink_metadata(dest)?.is_none() {
        write_headered(dest, body)?;
        return Ok(None);
    }
    let existing =
        fs::read_to_string(dest).with_context(|| format!("Failed to read {}", dest.display()))?;
    if let Some(existing_body) = managed_body(&existing) {
        if existing_body != body {
            write_headered(dest, body)?;
        }
        return Ok(None);
    }
    back_up_and_replace(dest, body).map(Some)
}

/// Preserve the operator's own file beside itself, then write the managed one.
fn back_up_and_replace(dest: &Path, body: &str) -> Result<PathBuf> {
    let backup = back_up_existing(dest)?;
    write_headered(dest, body)?;
    Ok(backup)
}

/// Move whatever is at `dest` to a fresh backup path, so a caller can then
/// write new content without destroying it. Doctrine files rotate their backup.
///
/// A symlinked destination is copied rather than renamed, and written through:
/// `~/.claude/CLAUDE.md` is commonly a link into a dotfiles repository, and
/// renaming the link would replace it with a regular file, then delete it as a
/// stale backup on the next install. The symlink itself is left in place, so
/// the caller's write lands through it, at the link's target.
fn back_up_existing(dest: &Path) -> Result<PathBuf> {
    remove_old_backups(dest)?;
    let backup = backup_path(dest)?;
    let metadata = dest
        .symlink_metadata()
        .with_context(|| format!("Failed to inspect {}", dest.display()))?;
    let outcome = if metadata.is_symlink() {
        fs::copy(dest, &backup).map(|_| ())
    } else {
        fs::rename(dest, &backup)
    };
    outcome.with_context(|| {
        format!(
            "Failed to back up {} to {}",
            dest.display(),
            backup.display()
        )
    })?;
    Ok(backup)
}

/// The body of a document loom itself wrote, if `content` is one.
///
/// `install.sh` stamps `installed` where this module stamps `updated`; both are
/// loom's own output, and a machine bootstrapped by the script would otherwise
/// have its `CLAUDE.md` backed up as if an operator had written it.
fn managed_body(content: &str) -> Option<&str> {
    let (header, body) = content.split_once("\n\n")?;
    let stamp = header.lines().nth(1)?;
    let managed = ["# claude-loom | updated ", "# claude-loom | installed "]
        .iter()
        .any(|marker| stamp.starts_with(marker));
    (header.starts_with("# ─") && managed).then_some(body)
}

/// Write `body` under loom's managed-file banner.
///
/// The single writer of that banner: `managed_body` recognises files by it, so
/// a second emitter anywhere in the tree would drift out of step with it.
fn write_headered(dest: &Path, body: &str) -> Result<()> {
    let parent = dest
        .parent()
        .context("Managed asset destination has no parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("Failed to create {}", parent.display()))?;
    let timestamp = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S");
    let content = format!(
        "# ───────────────────────────────────────────────────────────\n\
         # claude-loom | updated {timestamp}\n\
         # ───────────────────────────────────────────────────────────\n\n\
         {body}"
    );
    fs::write(dest, content).with_context(|| format!("Failed to write {}", dest.display()))
}

fn remove_old_backups(dest: &Path) -> Result<()> {
    for path in existing_backups(dest)? {
        // Only ever a regular file loom wrote: `remove_file` on a directory
        // fails and would abort the install with the tree half written.
        fs::remove_file(&path).with_context(|| format!("Failed to remove {}", path.display()))?;
    }
    Ok(())
}

/// Doctrine backup files eligible for rotation.
fn existing_backups(dest: &Path) -> Result<Vec<PathBuf>> {
    let parent = dest
        .parent()
        .context("Managed asset destination has no parent directory")?;
    let name = dest
        .file_name()
        .and_then(|name| name.to_str())
        .context("Managed asset destination has no UTF-8 file name")?;
    let prefix = format!("{name}.bak.");
    let mut backups = Vec::new();
    for entry in
        fs::read_dir(parent).with_context(|| format!("Failed to read {}", parent.display()))?
    {
        let entry = entry.with_context(|| format!("Failed to inspect {}", parent.display()))?;
        let file_type = entry
            .file_type()
            .with_context(|| format!("Failed to inspect {}", entry.path().display()))?;
        let file_name = entry.file_name();
        if file_type.is_file() && is_loom_backup(file_name.to_string_lossy().as_ref(), &prefix) {
            backups.push(entry.path());
        }
    }
    Ok(backups)
}

fn is_loom_backup(name: &str, prefix: &str) -> bool {
    let Some(stamp) = name.strip_prefix(prefix) else {
        return false;
    };
    let bytes = stamp.as_bytes();
    bytes.len() == 15
        && bytes[8] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 8 || byte.is_ascii_digit())
}
