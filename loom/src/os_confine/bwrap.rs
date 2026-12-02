//! Bubblewrap command pieces shared by the criteria runner and the native
//! worker boundary. Each launcher keeps its own mount order, which is its
//! policy; these helpers only write the arguments.
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

/// The launcher with its namespaces and private system mounts, before any bind.
/// `share_net` keeps the host network (approved provisioning). `tmpfs_bytes`
/// bounds `/tmp` and `/var/tmp` (bubblewrap 0.10 or later); `None` leaves each
/// the kernel default, half of RAM.
pub(crate) fn base(share_net: bool, tmpfs_bytes: Option<[u64; 2]>) -> Result<Command> {
    let launcher =
        which::which("bwrap").context("confined verification requires bubblewrap (bwrap)")?;
    let mut command = Command::new(launcher);
    command.args(["--die-with-parent", "--unshare-all", "--new-session"]);
    command.args(["--proc", "/proc", "--dev", "/dev"]);
    // Private temporary directories, mounted before any bind so a tree or
    // scratch below them is mounted on top instead of hidden.
    for (index, dir) in ["/tmp", "/var/tmp"].into_iter().enumerate() {
        if let Some(bytes) = tmpfs_bytes {
            command.arg("--size").arg(bytes[index].to_string());
        }
        command.args(["--tmpfs", dir]);
    }
    if share_net {
        command.arg("--share-net");
    }
    Ok(command)
}

/// `path` writable at its own path.
pub(crate) fn bind(command: &mut Command, path: impl AsRef<OsStr>) {
    let path = path.as_ref();
    command.arg("--bind").arg(path).arg(path);
}

/// `path` read-only at its own path.
pub(crate) fn ro_bind(command: &mut Command, path: impl AsRef<OsStr>) {
    let path = path.as_ref();
    command.arg("--ro-bind").arg(path).arg(path);
}

/// Read-only `roots`, and the private Cargo home when `cargo_mount` names one
/// as `(private directory, home path)`. Cargo's sources go read-only over that
/// home, so they bind after it, and the home binds after every other root in
/// case one contains it. `/dev` is the launcher's own device mount.
pub(crate) fn bind_read_roots(
    command: &mut Command,
    roots: &[PathBuf],
    cargo_mount: Option<(PathBuf, &Path)>,
) {
    let (cargo_roots, roots): (Vec<&PathBuf>, Vec<&PathBuf>) = roots
        .iter()
        .filter(|p| p.as_path() != Path::new("/dev"))
        .partition(|root| {
            cargo_mount
                .as_ref()
                .is_some_and(|(_, home)| root.starts_with(home))
        });
    for root in roots {
        ro_bind(command, root);
    }
    if let Some((private, home)) = &cargo_mount {
        command.arg("--bind").arg(private).arg(home);
    }
    for root in cargo_roots {
        ro_bind(command, root);
    }
}

/// The closing arguments: the new root read-only, then `program` and `args`.
/// The remount is not recursive, so every bind keeps the mode it was given.
pub(crate) fn finish<I, S>(command: &mut Command, program: impl AsRef<OsStr>, args: I)
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    command.args(["--remount-ro", "/", "--"]);
    command.arg(program).args(args);
}
