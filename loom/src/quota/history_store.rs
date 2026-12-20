//! Crash-safe bounded persistence for quota history rows.

use super::{
    continuity, decode_history, history_path_in, provider_index, stored_observation, StoredPoint,
};
use crate::fs::locking::locked_dir_update;
use crate::fs::safe_read::{is_not_found, read_to_string_bounded};
use crate::quota::cache;
use crate::quota::model::ProviderQuota;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

const MAX_HISTORY_BYTES: usize = 16 * 1024 * 1024;
const HISTORY_RETENTION_SECS: i64 = 30 * 24 * 60 * 60;
pub(super) const PROVIDERS: [&str; 3] = ["claude", "codex", "agy"];

struct HistoryFile {
    provider: &'static str,
    rows: Vec<StoredPoint>,
    changed: bool,
}

pub(super) fn record_successful_observation(
    work_root: &Path,
    provider: &str,
    quota: &ProviderQuota,
) -> Result<()> {
    record_observation_at(
        work_root,
        provider,
        quota,
        chrono::Utc::now().timestamp(),
        MAX_HISTORY_BYTES,
    )
}

pub(super) fn record_observation_at(
    work_root: &Path,
    provider: &str,
    quota: &ProviderQuota,
    now: i64,
    max_bytes: usize,
) -> Result<()> {
    let Some(index) = provider_index(provider) else {
        bail!("unknown quota history provider");
    };
    let provider = PROVIDERS[index];
    if quota.observed_at <= 0 {
        eprintln!("quota: {provider}: ignored nonpositive history observation");
        return Ok(());
    }

    let dir = ensure_history_dir(work_root)?;
    locked_dir_update(&dir, || {
        let mut files = load_history_files(&dir)?;
        bound_history(&mut files, now, max_bytes)?;
        let observation = stored_observation(quota);

        if should_skip_observation(files[index].rows.last(), &observation, provider) {
            return write_history_files(&dir, &files);
        }
        if history_bytes(std::slice::from_ref(&observation))? > max_bytes {
            eprintln!("quota: {provider}: ignored oversized history observation");
            return write_history_files(&dir, &files);
        }

        files[index].rows.push(observation);
        files[index].changed = true;
        bound_history(&mut files, now, max_bytes)?;
        write_history_files(&dir, &files)
    })
}

/// The history file's text, `Ok(None)` when it (or its directory) is absent,
/// and an error for a symlink, a non-regular file, an oversized file, or a
/// read failure. `read_to_string_bounded` opens without following a symlink
/// and without blocking, so a FIFO at the history path fails here instead of
/// stalling the status collector or the token tracker.
pub(super) fn read_history_body(path: &Path) -> Result<Option<String>> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        bail!("unsafe quota history file");
    };
    match read_to_string_bounded(dir, Path::new(name), MAX_HISTORY_BYTES) {
        Ok(body) => Ok(Some(body)),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(error.context("failed to read quota history")),
    }
}

fn should_skip_observation(last: Option<&StoredPoint>, next: &StoredPoint, provider: &str) -> bool {
    let Some(last) = last else {
        return false;
    };
    if next.observed_at <= last.observed_at {
        eprintln!("quota: {provider}: ignored nonmonotonic history observation");
        return true;
    }
    continuity(last, next) == super::HistoryContinuity::SameReset
        && last.windows == next.windows
        && last.plan == next.plan
}

fn ensure_history_dir(work_root: &Path) -> Result<PathBuf> {
    let quota_dir = cache::quota_dir(work_root);
    crate::fs::cache_io::create_dir(&quota_dir)?;
    let dir = quota_dir.join("history");
    crate::fs::cache_io::reject_symlink(&dir)?;
    crate::fs::cache_io::create_dir(&dir)?;
    let metadata = std::fs::symlink_metadata(&dir)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        bail!("quota history path is not a directory");
    }
    Ok(dir)
}

fn load_history_files(dir: &Path) -> Result<Vec<HistoryFile>> {
    PROVIDERS
        .iter()
        .map(|provider| load_history_file(dir, provider))
        .collect()
}

fn load_history_file(dir: &Path, provider: &'static str) -> Result<HistoryFile> {
    let path = history_path_in(dir, provider);
    let Some(body) = read_history_body(&path)? else {
        return Ok(HistoryFile {
            provider,
            rows: Vec::new(),
            changed: false,
        });
    };
    Ok(HistoryFile {
        provider,
        rows: decode_history(&body).rows,
        changed: false,
    })
}

fn bound_history(files: &mut [HistoryFile], now: i64, max_bytes: usize) -> Result<()> {
    let cutoff = now.saturating_sub(HISTORY_RETENTION_SECS);
    for file in files.iter_mut() {
        let row_count = file.rows.len();
        file.rows.retain(|row| row.observed_at >= cutoff);
        file.changed |= file.rows.len() != row_count;
    }
    let mut bytes = total_history_bytes(files)?;
    let mut starts = vec![0; files.len()];
    while bytes > max_bytes {
        let Some(index) = oldest_file_index(files, &starts) else {
            break;
        };
        let row = &files[index].rows[starts[index]];
        bytes = bytes.saturating_sub(history_bytes(std::slice::from_ref(row))?);
        starts[index] += 1;
    }
    for (file, start) in files.iter_mut().zip(starts) {
        if start > 0 {
            file.rows.drain(0..start);
            file.changed = true;
        }
    }
    Ok(())
}

/// The file whose next row has the strictly smallest `observed_at`; ties go
/// to the lowest index.
fn oldest_file_index(files: &[HistoryFile], starts: &[usize]) -> Option<usize> {
    let mut oldest: Option<(usize, i64)> = None;
    for (index, (file, start)) in files.iter().zip(starts).enumerate() {
        let Some(row) = file.rows.get(*start) else {
            continue;
        };
        if oldest.is_none_or(|(_, observed_at)| row.observed_at < observed_at) {
            oldest = Some((index, row.observed_at));
        }
    }
    oldest.map(|(index, _)| index)
}

fn total_history_bytes(files: &[HistoryFile]) -> Result<usize> {
    files.iter().try_fold(0_usize, |total, file| {
        total
            .checked_add(history_bytes(&file.rows)?)
            .context("quota history size overflow")
    })
}

fn history_bytes(rows: &[StoredPoint]) -> Result<usize> {
    rows.iter().try_fold(0_usize, |total, row| {
        let row_bytes = serde_json::to_string(row)?.len() + 1;
        total
            .checked_add(row_bytes)
            .context("quota history size overflow")
    })
}

fn write_history_files(dir: &Path, files: &[HistoryFile]) -> Result<()> {
    for file in files {
        if file.changed {
            let path = history_path_in(dir, file.provider);
            crate::fs::cache_io::reject_symlink(&path)?;
            crate::fs::cache_io::atomic_write(&path, &serialize_rows(&file.rows)?)?;
        }
    }
    Ok(())
}

fn serialize_rows(rows: &[StoredPoint]) -> Result<String> {
    let mut body = String::new();
    for row in rows {
        body.push_str(&serde_json::to_string(row)?);
        body.push('\n');
    }
    Ok(body)
}
