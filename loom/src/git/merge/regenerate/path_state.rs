//! What stands at a path of the checkout, read without following a link. The
//! commands that ran there may have put anything at any name.

use std::fs::{Metadata, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};

use super::shown;

/// What stands at one path of the checkout.
pub(super) enum PathState {
    Absent,
    File {
        executable: bool,
        sha256: [u8; 32],
    },
    Link(PathBuf),
    /// Anything loom cannot compare: a directory, a device, a file it cannot
    /// read, a path beneath a linked directory.
    Other,
}

/// `Other` differs from everything, itself included, so a path loom cannot
/// compare counts as changed.
impl PartialEq for PathState {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Absent, Self::Absent) => true,
            (
                Self::File { executable, sha256 },
                Self::File {
                    executable: other_executable,
                    sha256: other_sha256,
                },
            ) => executable == other_executable && sha256 == other_sha256,
            (Self::Link(target), Self::Link(other)) => target == other,
            _ => false,
        }
    }
}

/// What [`find`] sees at a path, no link followed.
pub(super) enum Found {
    Absent,
    File(Metadata),
    Link,
    LinkedParent,
    Other,
}

/// Look at `path` below `root` one component at a time, so that nothing is
/// ever read through a linked directory.
pub(super) fn find(root: &Path, path: &str) -> Result<Found> {
    let mut at = root.to_path_buf();
    let mut parts = Path::new(path).components().peekable();
    while let Some(part) = parts.next() {
        at.push(part);
        let meta = match std::fs::symlink_metadata(&at) {
            Ok(meta) => meta,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Found::Absent),
            Err(error) => {
                return Err(error).with_context(|| format!("cannot inspect {}", shown(path)));
            }
        };
        let last = parts.peek().is_none();
        match (last, meta.is_symlink()) {
            (true, true) => return Ok(Found::Link),
            (true, false) if meta.is_file() => return Ok(Found::File(meta)),
            (false, true) => return Ok(Found::LinkedParent),
            (false, false) if meta.is_dir() => {}
            (false, false) => return Ok(Found::Absent),
            (true, false) => break,
        }
    }
    Ok(Found::Other)
}

pub(super) fn state_of(root: &Path, path: &str) -> PathState {
    let at = root.join(path);
    match find(root, path) {
        Ok(Found::Absent) => PathState::Absent,
        Ok(Found::File(meta)) => match sha256_of(&at) {
            Ok(sha256) => PathState::File {
                executable: is_executable(&meta),
                sha256,
            },
            Err(_) => PathState::Other,
        },
        Ok(Found::Link) => std::fs::read_link(&at).map_or(PathState::Other, PathState::Link),
        Ok(Found::LinkedParent | Found::Other) | Err(_) => PathState::Other,
    }
}

pub(super) fn is_executable(meta: &Metadata) -> bool {
    meta.permissions().mode() & 0o111 != 0
}

/// `O_NONBLOCK` keeps a FIFO put in the file's place from blocking the daemon.
fn sha256_of(path: &Path) -> Result<[u8; 32]> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    ensure!(file.metadata()?.is_file(), "not a regular file");
    let mut hasher = Sha256::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        match file.read(&mut chunk)? {
            0 => break,
            read => hasher.update(&chunk[..read]),
        }
    }
    Ok(hasher.finalize().into())
}
