//! Sensitive project files inside the boundary. A provider here runs with a
//! private home that loads no hook, so nothing but the boundary keeps it from
//! opening a `.env` or a private key of the worktree.
//!
//! Both platforms use one walk (`fs::sensitive::sensitive_files`) and one name
//! rule ([`SensitiveFiles`], with the user's extra and allow lists): Linux
//! binds `/dev/null` over each file found, macOS denies its literal path. A
//! directory the extra list closes as a whole is closed itself: an unreadable
//! empty one is mounted over it on Linux, its subpath is denied on macOS. That
//! also covers files created in it later. A Seatbelt
//! regex would restate the name rule, its template exemptions and the allow
//! globs in a second language that has to be kept in step, so the profile has
//! none.
//!
//! Accepted effects, the same on both platforms:
//! - a tracked file with a sensitive name (a test certificate key, say) cannot
//!   be opened inside, and git there shows it as changed or unreadable;
//! - a file created after the launch outside a closed directory is not masked;
//! - a file the walk skips or does not reach within its bounds is not masked;
//! - a link with a sensitive name masks its target whatever that is called, so
//!   `.env -> .env.example` makes `.env.example` unreadable too.
use std::path::Path;
#[cfg(any(test, target_os = "macos"))]
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::process::Command;

use crate::fs::sensitive::{sensitive_files, LinkReach, SensitiveFiles};

/// Binds `/dev/null` read-only over each sensitive file of the canonical
/// `worktree`, and mounts an empty directory without permissions over each closed
/// one: git then reports it as unreadable, where an empty readable one would
/// pass for deleted files. bubblewrap binds are `nodev`, so opening one fails with
/// "permission denied" while `stat` still works, and a mount point can be
/// neither removed nor renamed inside. Must follow every bind of the worktree
/// or of a path in it, or that bind would expose the file again.
///
/// A file removed between the walk and bubblewrap's mounts: bubblewrap creates
/// a missing mount point, so in a writable worktree an empty file of that name
/// appears on the host and the launch goes on; in a read-only one the worker
/// exits at once with bubblewrap's "Can't create file at <path>" on stderr. The
/// window is the start of one process, and a second launch succeeds.
#[cfg(target_os = "linux")]
pub(super) fn bind(command: &mut Command, worktree: &Path, policy: &SensitiveFiles) {
    for file in sensitive_files(worktree, policy, LinkReach::WithinRoot) {
        if file.is_dir() {
            command.args(["--perms", "0000", "--tmpfs"]).arg(&file);
            command.arg("--remount-ro").arg(file);
        } else {
            command.arg("--ro-bind").arg("/dev/null").arg(file);
        }
    }
}

/// The Seatbelt rules for the sensitive files of the canonical `worktree`,
/// to append after every other rule: each file is neither read nor written, at
/// every spelling of its path; its metadata stays readable, as everywhere.
///
/// Seatbelt matches paths, so a file moved along with a renamed parent would
/// leave its rule behind. The write deny on the file refuses its own rename;
/// the literal write deny on each directory between it and the worktree refuses
/// theirs, and entries below those directories are still created. A path that
/// no profile string can name exactly is logged and left out.
#[cfg(any(test, target_os = "macos"))]
pub(super) fn seatbelt_rules(worktree: &Path, policy: &SensitiveFiles) -> anyhow::Result<String> {
    use crate::os_confine::seatbelt::{quote, rule};

    let (files, unnamed): (Vec<PathBuf>, Vec<PathBuf>) =
        sensitive_files(worktree, policy, LinkReach::WithinRoot)
            .into_iter()
            .partition(|file| file.to_str().is_some() && quote(file).is_ok());
    for file in unnamed {
        tracing::warn!("{file:?} stays readable: a Seatbelt profile cannot name it");
    }
    let mut parents: Vec<PathBuf> = files
        .iter()
        .flat_map(|file| file.ancestors().skip(1))
        .filter(|dir| dir.starts_with(worktree) && *dir != worktree)
        .map(Path::to_path_buf)
        .collect();
    parents.sort();
    parents.dedup();
    let (dirs, files): (Vec<PathBuf>, Vec<PathBuf>) =
        files.into_iter().partition(|file| file.is_dir());
    let mut rules = rule("deny file-read-data file-write*", "literal", &files)?;
    rules.push_str(&rule("deny file-read-data file-write*", "subpath", &dirs)?);
    rules.push_str(&rule("deny file-write*", "literal", &parents)?);
    Ok(rules)
}

#[cfg(test)]
#[path = "sensitive_mask_tests.rs"]
mod tests;
