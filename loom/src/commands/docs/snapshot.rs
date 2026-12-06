//! A file `loom docs move` lets another routine edit in place, kept so a
//! failed move can put it back byte for byte.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// A file's bytes and permission mode, or its absence.
pub(super) struct FileSnapshot {
    path: PathBuf,
    /// `None` when the file did not exist.
    state: Option<(Vec<u8>, u32)>,
}

impl FileSnapshot {
    /// Record `path` as it is now. A path that cannot be read refuses the
    /// move before it changes anything.
    pub(super) fn take(path: &Path) -> Result<Self> {
        let state = match std::fs::metadata(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => {
                return Err(error).with_context(|| format!("inspecting {}", path.display()))
            }
            Ok(meta) => {
                let bytes =
                    std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
                Some((bytes, meta.permissions().mode()))
            }
        };
        Ok(Self {
            path: path.to_path_buf(),
            state,
        })
    }

    /// Put the file back: its bytes and mode, or no file at all.
    pub(super) fn restore(&self) -> Result<()> {
        let Some((bytes, mode)) = &self.state else {
            return match std::fs::remove_file(&self.path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    Err(error).with_context(|| format!("removing {}", self.path.display()))
                }
                _ => Ok(()),
            };
        };
        // An unchanged file is left alone: rewriting identical bytes into a
        // read-only file would fail the rollback for no gain.
        let unchanged = std::fs::read(&self.path).is_ok_and(|current| current == *bytes);
        if !unchanged {
            std::fs::write(&self.path, bytes)
                .with_context(|| format!("restoring {}", self.path.display()))?;
        }
        std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(*mode))
            .with_context(|| format!("restoring the mode of {}", self.path.display()))
    }
}
