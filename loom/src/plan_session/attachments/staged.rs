//! The uploaded files a session was sent, staged into its own directory.
//!
//! A session's sandbox grants reads of `<session dir>/attachments` alone, never the shared
//! upload store, so one person's session cannot list or read another person's uploads (an
//! upload resolves only for its uploader). Before a message reaches a session, each file chip
//! of its block is hard-linked (else copied) from the store into that directory, and the chip
//! names the staged path. The link outlives the store's 30-day sweep of the original.

use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::parse::parse_unwrapped;
use super::stored;
use crate::fs::safe_fs::{safe_create_dir_all, safe_open_dirfd, safe_write_with_mode_in_workdir};
use crate::fs::safe_read::read_bounded;

/// The directory under a session directory that holds the files sent to it.
const SESSION_FILES_DIR: &str = "attachments";

/// The files sent to the session whose directory is `session_dir`: the one upload directory
/// its sandbox may read.
pub fn session_files(session_dir: &Path) -> PathBuf {
    session_dir.join(SESSION_FILES_DIR)
}

/// Create the session's files directory (0700), empty, so the sandbox grant names a directory
/// that exists from launch.
pub fn create_session_files(session_dir: &Path) -> Result<()> {
    safe_create_dir_all(session_dir, Path::new(SESSION_FILES_DIR), 0o700)
        .with_context(|| format!("cannot create {}", session_files(session_dir).display()))
}

/// `text` as the session in `session_dir` receives it: every file chip of its attachment block
/// that names a file in the upload store `store` is staged into [`session_files`] and names the
/// staged file instead. Chips are read from the block the server formatted, whose user text has
/// its tag lines escaped, so typed text never adds a chip. A chip already naming a staged file
/// is left alone. A chip whose stored file is gone refuses the message: the session could not
/// read it.
pub fn stage_files(text: &str, store: &Path, session_dir: &Path) -> Result<String> {
    let (_, attachments) = parse_unwrapped(text);
    let mut staged = text.to_owned();
    for file in attachments.iter().filter_map(|chip| chip.file.as_ref()) {
        let Some(source) = stored::data_path(store, &file.id, &file.media_type) else {
            continue;
        };
        let from = chip_path(&source)?;
        if !staged.contains(&from) {
            continue;
        }
        let target = stage_one(store, session_dir, &file.id, &source)?;
        staged = staged.replace(&from, &chip_path(&target)?);
    }
    Ok(staged)
}

/// The part of a file chip's header line that names `path`.
fn chip_path(path: &Path) -> Result<String> {
    let path = path
        .to_str()
        .context("an attached file path is not UTF-8")?;
    Ok(format!("] file {path} ("))
}

/// Stage the stored file `source` of `id` into the session's files directory: its new path.
fn stage_one(store: &Path, session_dir: &Path, id: &str, source: &Path) -> Result<PathBuf> {
    let Some((_, sidecar)) = stored::locate(store, id).filter(|(path, _)| path == source) else {
        bail!("the attached file {id} is no longer stored");
    };
    let name = source.file_name().context("a stored file has no name")?;
    create_session_files(session_dir)?;
    let target = session_files(session_dir).join(name);
    link_or_copy(source, &target, store, Path::new(name), sidecar.bytes)?;
    Ok(target)
}

/// Hard-link `source` to `target`, else write a copy (0600, no-follow). A file already there is
/// the same upload: the store is content-addressed.
fn link_or_copy(source: &Path, target: &Path, store: &Path, name: &Path, bytes: u64) -> Result<()> {
    match std::fs::hard_link(source, target) {
        Ok(()) => return Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let meta = std::fs::symlink_metadata(target)?;
            if meta.is_file() {
                return Ok(());
            }
            bail!("{} is not a regular file", target.display());
        }
        Err(error) => tracing::debug!("cannot link {}: {error}; copying", source.display()),
    }
    let limit = usize::try_from(bytes).unwrap_or(usize::MAX);
    let content = read_bounded(store, name, limit)?;
    let dir = target.parent().context("a staged file has no directory")?;
    let dirfd = safe_open_dirfd(dir)?;
    safe_write_with_mode_in_workdir(dirfd.as_raw_fd(), name, &content, 0o600)
        .with_context(|| format!("cannot copy {} to {}", source.display(), target.display()))
}
