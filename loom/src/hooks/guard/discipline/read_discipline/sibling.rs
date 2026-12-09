//! Advisory for whole reads already requested by another agent in the session.

use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

use super::session_ledger;
use crate::fs::safe_fs::open_read_no_follow;

const MIN_LINES: usize = 200;
const LEDGER_LIMIT: usize = 20;

/// `outline` runs only once a sibling hit is confirmed, so a quiet read never pays for it.
pub(super) fn request(
    path: &str,
    file: &Path,
    lines: usize,
    own: &Path,
    outline: impl FnOnce() -> Option<String>,
) -> Option<String> {
    if lines <= MIN_LINES {
        return None;
    }
    let absolute = file.to_str()?;
    let mtime = DateTime::<Utc>::from(fs::metadata(file).ok()?.modified().ok()?)
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string();
    if latest_full_read(own, path, absolute, &mtime).is_some() {
        return None;
    }

    let dir = own.parent()?;
    let mut count = 0;
    let mut latest = None;
    for ledger in ledgers(dir, own)? {
        let Some((timestamp, sibling_lines)) = latest_full_read(&ledger, path, absolute, &mtime)
        else {
            continue;
        };
        count += 1;
        if latest
            .as_ref()
            .is_none_or(|(newest, _, _)| timestamp >= *newest)
        {
            latest = Some((timestamp, sibling_lines, ledger));
        }
    }

    let (_, sibling_lines, ledger) = latest?;
    session_ledger::append(
        &dir.join("_shared.tsv"),
        &[absolute, &lines.to_string(), &(count + 1).to_string()],
    );
    warning(path, &sibling_lines, &ledger, count, outline)
}

/// The advisory text for a confirmed sibling hit: who read the file, how many
/// others did, and either the inlined outline rows or the command that prints them.
fn warning(
    path: &str,
    sibling_lines: &str,
    ledger: &Path,
    count: usize,
    outline: impl FnOnce() -> Option<String>,
) -> Option<String> {
    let agent = ledger.file_stem()?.to_string_lossy();
    let who = if agent == "main" {
        "the main agent".to_owned()
    } else {
        format!("agent {agent}")
    };
    let more = if count > 1 {
        format!(" and {} other agent(s)", count - 1)
    } else {
        String::new()
    };
    let requested =
        format!("{path} ({sibling_lines} lines) was requested whole by {who}{more} (an attempt, not proof of delivery) and is unchanged since");
    Some(match outline() {
        Some(rows) => {
            format!("{requested}. Outline: {rows}\nRead only the range you need with offset/limit.")
        }
        None => format!(
            "{requested} - run `loom map --outline {path}`, then Read only the range you need with offset/limit."
        ),
    })
}

fn ledgers(dir: &Path, own: &Path) -> Option<impl Iterator<Item = PathBuf>> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            if path == own
                || entry.file_name().to_string_lossy().starts_with('_')
                || path.extension().is_none_or(|ext| ext != "tsv")
                || !entry.file_type().ok()?.is_file()
            {
                return None;
            }
            Some((entry.metadata().ok()?.modified().ok()?, path))
        })
        .collect();
    entries.sort_unstable_by(|(a, ap), (b, bp)| b.cmp(a).then_with(|| ap.cmp(bp)));
    Some(entries.into_iter().take(LEDGER_LIMIT).map(|(_, path)| path))
}

fn latest_full_read(
    ledger: &Path,
    path: &str,
    absolute: &str,
    mtime: &str,
) -> Option<(String, String)> {
    let file = open_ledger(ledger)?;
    BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .filter_map(|row| {
            let mut fields = row.split('\t');
            let name = fields.next()?;
            let kind = fields.next()?;
            let lines = fields.next()?;
            let stamp = fields.next()?;
            (kind == "full" && (name == path || name == absolute) && stamp >= mtime)
                .then(|| (stamp.to_string(), lines.to_string()))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
}

fn open_ledger(path: &Path) -> Option<File> {
    if !fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let file = open_read_no_follow(path).ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}
