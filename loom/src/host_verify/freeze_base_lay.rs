//! What a freeze writes over its base checkout: the writer's files as read
//! once from the stage worktree, the deletions among them, and loom's own
//! scaffold edits. Everything here follows no symbolic link, in the worktree
//! the implementers write or in the checkout a contract may have written.

use std::fs::File;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};

use super::freeze_base::FreezeCheckout;
use super::freeze_run::from_repo_root;
use crate::fs::safe_fs::{
    open_safely, safe_create_dir_all_in_workdir, safe_open_dirfd, safe_remove_in_workdir,
    safe_write_with_mode_in_workdir,
};
use crate::fs::safe_read::{is_not_found, read_open_bounded};
use crate::utils::sha256_hex;
use crate::verify::contracts::collection::{ScaffoldEdit, ScaffoldModule};
use crate::verify::contracts::store::{validate_relative, MAX_FROZEN_FILE_BYTES};

/// The owner's execute bit, the one mode bit git tracks.
const EXECUTABLE: u32 = 0o100;

/// One writer file as read once from the stage worktree.
pub(super) struct Overlay {
    /// Relative to the repository root.
    pub path: String,
    pub bytes: Vec<u8>,
    pub sha256: String,
    /// Whether its owner may execute it.
    pub executable: bool,
}

impl FreezeCheckout {
    /// Delete `paths`, files of the base the writer deleted, and remember them
    /// for [`Self::moved`] and the restore. One already absent is no error.
    pub(super) fn remove(&mut self, paths: &[String]) -> Result<()> {
        let root = safe_open_dirfd(self.checkout.root())?;
        for path in paths {
            self.overlaid.push(path.clone());
            self.removed.push(path.clone());
            match safe_remove_in_workdir(root.as_raw_fd(), Path::new(path)) {
                Err(error) if !is_not_found(&error) => {
                    return Err(error)
                        .with_context(|| format!("cannot remove {path} from the base checkout"));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Write `files` over the checkout, then make loom's own `scaffold` edits
    /// in its base files. An edit whose target is among `files` is skipped:
    /// those bytes already hold the writer's declaration.
    pub(super) fn lay(&mut self, files: &[Overlay], scaffold: &[ScaffoldEdit]) -> Result<()> {
        for file in files {
            self.write(&file.path, &file.bytes, file.executable)?;
        }
        for edit in scaffold {
            self.apply(files, edit)?;
        }
        Ok(())
    }

    /// The paths of `files` whose copy here is no longer the one laid (other
    /// bytes, another executable bit, gone, or no plain file loom may read),
    /// and the removed paths where something stands again.
    pub(super) fn moved(&self, files: &[Overlay]) -> Result<Vec<String>> {
        let root = safe_open_dirfd(self.checkout.root())?;
        let holds = |file: &&Overlay| {
            read_plain(&root, &file.path).is_ok_and(|(bytes, executable)| {
                executable == file.executable && sha256_hex(&bytes) == file.sha256
            })
        };
        let changed = files.iter().filter(|file| !holds(file));
        let stands = |path: &&String| {
            let found = self.checkout.root().join(path).symlink_metadata();
            found.is_ok_and(|meta| !meta.is_dir())
        };
        let back = self.removed.iter().filter(stands);
        Ok(changed
            .map(|file| &file.path)
            .chain(back)
            .cloned()
            .collect())
    }

    fn apply(&mut self, files: &[Overlay], edit: &ScaffoldEdit) -> Result<()> {
        let rooted = |path: &String| from_repo_root(&self.prefix, path);
        let laid = |path: &String| files.iter().any(|file| file.path == *path);
        match edit {
            ScaffoldEdit::Declare { path, module } => {
                let path = rooted(path);
                if laid(&path) {
                    return Ok(());
                }
                let root = safe_open_dirfd(self.checkout.root())?;
                let (mut text, executable) = read_plain(&root, &path)
                    .with_context(|| format!("cannot read the base's {path}"))?;
                if !text.is_empty() && !text.ends_with(b"\n") {
                    text.push(b'\n');
                }
                text.extend_from_slice(declaration(module).as_bytes());
                self.write(&path, &text, executable)
            }
            ScaffoldEdit::CreateRoot { paths, modules } => {
                let paths: Vec<String> = paths.iter().map(rooted).collect();
                if paths.iter().any(laid) {
                    return Ok(());
                }
                let path = paths.first().context("a scaffold edit names no file")?;
                let text: String = modules.iter().map(declaration).collect();
                self.write(path, text.as_bytes(), false)
            }
        }
    }

    /// Write `bytes` to `path` below the checkout, making missing directories,
    /// and remember both for the restore. The file is 0755 when `executable`
    /// and 0644 otherwise, whatever the base gives it: a contract may run a
    /// script by path, and one without the writer's bit would exit 126, a red
    /// that says nothing about the behaviour.
    fn write(&mut self, path: &str, bytes: &[u8], executable: bool) -> Result<()> {
        self.overlaid.push(path.to_string());
        let relative = Path::new(path);
        let mut written = || {
            let root = safe_open_dirfd(self.checkout.root())?;
            if let Some(parent) = relative.parent().filter(|p| !p.as_os_str().is_empty()) {
                let missing = missing_directories(self.checkout.root(), parent);
                self.made_dirs.extend(missing);
                safe_create_dir_all_in_workdir(root.as_raw_fd(), parent, 0o755)?;
            }
            let mode = if executable { 0o755 } else { 0o644 };
            safe_write_with_mode_in_workdir(root.as_raw_fd(), relative, bytes, mode)
        };
        written().with_context(|| format!("cannot write {path} in the base checkout"))
    }
}

/// `dir`, relative to `root`, and each directory above it that does not exist.
fn missing_directories(root: &Path, dir: &Path) -> Vec<PathBuf> {
    dir.ancestors()
        .take_while(|dir| !dir.as_os_str().is_empty())
        .filter(|dir| root.join(dir).symlink_metadata().is_err())
        .map(Path::to_path_buf)
        .collect()
}

/// `module` as the scaffold declares it, on lines of its own.
fn declaration(module: &ScaffoldModule) -> String {
    let attribute = if module.test_only {
        "#[cfg(test)]\n"
    } else {
        ""
    };
    format!("{attribute}mod {};\n", module.name)
}

/// Read each of `paths`, relative to the repository root, once from
/// `worktree`, following no link at any component: the bytes returned are the
/// ones hashed, laid and run. Exactly the paths given are read.
pub(super) fn read_overlays(worktree: &Path, paths: &[String]) -> Result<Vec<Overlay>> {
    let root = safe_open_dirfd(worktree)?;
    paths
        .iter()
        .map(|path| {
            check_path(path)?;
            let (bytes, executable) = read_plain(&root, path)
                .with_context(|| format!("cannot read '{path}' in the stage worktree"))?;
            Ok(Overlay {
                path: path.clone(),
                sha256: sha256_hex(&bytes),
                bytes,
                executable,
            })
        })
        .collect()
}

/// The bytes of the plain file `path` below `root` and whether its owner may
/// execute it, both from one descriptor.
fn read_plain(root: &OwnedFd, path: &str) -> Result<(Vec<u8>, bool)> {
    let relative = Path::new(path);
    let flags = libc::O_RDONLY | libc::O_NONBLOCK;
    let file = File::from(open_safely(root.as_raw_fd(), relative, flags, 0)?);
    let mode = file.metadata()?.permissions().mode();
    let bytes = read_open_bounded(file, relative, MAX_FROZEN_FILE_BYTES)?;
    Ok((bytes, mode & EXECUTABLE != 0))
}

/// Refuse a path that is not plain names joined by single slashes, so that one
/// file has one spelling: [`validate_relative`] drops an inner `.` or `//`.
fn check_path(path: &str) -> Result<()> {
    validate_relative(path)?;
    let plain = |name: &str| !matches!(name, "" | ".") && !name.contains('\0');
    ensure!(
        path.split('/').all(plain),
        "{path:?} is not a plain relative path"
    );
    Ok(())
}
