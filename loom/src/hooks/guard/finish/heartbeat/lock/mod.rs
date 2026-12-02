//! The mkdir lock shared by the shell heartbeat and lifecycle writers.

use std::collections::hash_map::RandomState;
use std::ffi::OsStr;
use std::fs::{self, DirBuilder};
use std::hash::BuildHasher;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use nix::errno::Errno;
use nix::sys::signal::kill;
use nix::unistd::Pid;
use regex::Regex;

use super::super::super::context::Context;
use crate::process::run_bounded;

const ATTEMPTS: usize = 200;
const RETRY_DELAY: Duration = Duration::from_millis(10);

pub(super) struct Lock {
    dir: PathBuf,
    owner: PathBuf,
}

impl Lock {
    pub(super) fn acquire(ctx: &Context, dir: &Path) -> Option<Self> {
        if super::is_symlink(dir) {
            return None;
        }
        let created = epoch(SystemTime::now())?;
        let pid = std::process::id();
        let nonce = RandomState::new().hash_one(());
        let owner = dir.join(format!("owner.{pid}.{created}.{nonce}"));
        let stale_after = ctx
            .var("LOOM_HEARTBEAT_LOCK_STALE_SECONDS")
            .as_deref()
            .and_then(decimal)
            .unwrap_or(30);
        for _ in 0..ATTEMPTS {
            if mkdir(dir).is_ok() {
                if publish(dir, &owner) {
                    return Some(Self {
                        dir: dir.into(),
                        owner,
                    });
                }
            } else {
                recover(ctx, dir, stale_after);
            }
            thread::sleep(RETRY_DELAY);
        }
        None
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if is_real_directory(&self.dir) && fs::remove_dir(&self.owner).is_ok() {
            let _ = fs::remove_dir(&self.dir);
        }
    }
}

fn mkdir(path: &Path) -> io::Result<()> {
    DirBuilder::new().mode(0o700).create(path)
}

fn is_real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

fn is_owner(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b"owner.")
}

fn publish(dir: &Path, owner: &Path) -> bool {
    if mkdir(owner).is_err() {
        return false;
    }
    // A reclaimer can remove an empty directory just before publication.
    // If publication landed in a successor's directory, defer to its owner.
    let alone = fs::read_dir(dir).is_ok_and(|mut entries| {
        entries.all(|entry| {
            entry.is_ok_and(|entry| !is_owner(&entry.file_name()) || entry.path() == owner)
        })
    }) && is_real_directory(owner);
    if !alone {
        let _ = fs::remove_dir(owner);
        let _ = fs::remove_dir(dir);
    }
    alone
}

fn recover(ctx: &Context, dir: &Path, stale_after: u64) {
    if !is_real_directory(dir) {
        return;
    }
    let (Some(now), Ok(entries)) = (epoch(SystemTime::now()), fs::read_dir(dir)) else {
        return;
    };
    let mut has_owner = false;
    for entry in entries {
        let Ok(entry) = entry else {
            return;
        };
        if is_owner(&entry.file_name()) {
            has_owner = true;
            if owner_is_abandoned(ctx, &entry.path(), now, stale_after) {
                let _ = fs::remove_dir(entry.path());
            }
        }
    }
    if has_owner || empty_lock_is_stale(dir, now, stale_after) {
        // rmdir also checks that no successor has published in the meantime.
        let _ = fs::remove_dir(dir);
    }
}

fn empty_lock_is_stale(dir: &Path, now: u64, stale_after: u64) -> bool {
    fs::symlink_metadata(dir)
        .ok()
        .filter(fs::Metadata::is_dir)
        .and_then(|meta| epoch(meta.modified().ok()?))
        .is_some_and(|mtime| old_enough(mtime, now, stale_after))
}

fn owner_is_abandoned(ctx: &Context, owner: &Path, now: u64, stale_after: u64) -> bool {
    let Some((pid, created)) = owner_identity(owner) else {
        return false;
    };
    is_real_directory(owner)
        && old_enough(created, now, stale_after)
        && (kill(Pid::from_raw(pid), None) == Err(Errno::ESRCH)
            || pid_started_after(ctx, pid, created, now))
}

fn owner_identity(owner: &Path) -> Option<(i32, u64)> {
    let mut fields = owner
        .file_name()?
        .to_str()?
        .strip_prefix("owner.")?
        .split('.');
    let pid = i32::try_from(decimal(fields.next()?)?).ok()?;
    let created = decimal(fields.next()?)?;
    let nonce = fields.next()?;
    (pid > 0
        && !nonce.is_empty()
        && nonce.bytes().all(|b| b.is_ascii_digit())
        && fields.next().is_none())
    .then_some((pid, created))
}

fn old_enough(created: u64, now: u64, stale_after: u64) -> bool {
    now.checked_sub(created)
        .is_some_and(|age| age >= stale_after)
}

fn epoch(time: SystemTime) -> Option<u64> {
    Some(time.duration_since(UNIX_EPOCH).ok()?.as_secs())
}

fn decimal(text: &str) -> Option<u64> {
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn pid_started_after(ctx: &Context, pid: i32, created: u64, now: u64) -> bool {
    let Some(mut ps) = ctx.command_for("ps") else {
        return false;
    };
    ps.env("LC_ALL", "C")
        .args(["-o", "etime=", "-p", &pid.to_string()]);
    let Some(output) = run_bounded(&mut ps, Duration::from_secs(1))
        .ok()
        .and_then(|result| result.completed())
        .filter(|output| output.status.success())
    else {
        return false;
    };
    // Allow five seconds for clock skew and rounding between the two clocks.
    elapsed_seconds(&output.stdout)
        .and_then(|elapsed| now.checked_sub(elapsed))
        .is_some_and(|started| started > created.saturating_add(5))
}

fn elapsed_seconds(output: &[u8]) -> Option<u64> {
    static ELAPSED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\A(?:([0-9]+)-)?(?:([0-9]+):)?([0-9]+):([0-9]+)\z")
            .expect("ps elapsed time format")
    });
    let text: String = std::str::from_utf8(output)
        .ok()?
        .split_whitespace()
        .collect();
    let fields = ELAPSED.captures(&text)?;
    [86400, 3600, 60, 1]
        .into_iter()
        .enumerate()
        .try_fold(0u64, |sum, (i, unit)| {
            let value = decimal(fields.get(i + 1).map_or("0", |field| field.as_str()))?;
            sum.checked_add(value.checked_mul(unit)?)
        })
}

#[cfg(test)]
mod tests;
