//! Select the adjudicator slot from the frozen contract evidence.

use crate::models::dispute::{AdjudicationSlot, DisputeKind, DisputeRequest, FileReplacement};
use crate::testrun::languages;
use crate::verify::contracts::{
    normalize,
    store::{self, FreezeRecord},
};
use crate::verify::integrity::lost_statements;
use std::{fs, path::Path};

pub(crate) fn slot_for(work_dir: &Path, request: &DisputeRequest) -> AdjudicationSlot {
    if let DisputeKind::Contract { replacements, .. } = &request.kind {
        if keeps_every_assertion(work_dir, &request.stage_id, replacements) {
            return AdjudicationSlot::AssertionEdit;
        }
    }
    request.kind.adjudication_slot()
}

pub(crate) fn keeps_every_assertion(
    work_dir: &Path,
    stage_id: &str,
    replacements: &[FileReplacement],
) -> bool {
    if replacements.is_empty() {
        return false;
    }
    let Ok(Some(record)) = store::load_freeze(work_dir, stage_id) else {
        return false;
    };
    replacements.iter().all(|replacement| {
        languages::for_path(&replacement.file).is_some()
            && record.files.iter().any(|file| {
                file.path == replacement.file
                    && replacement.base_sha256.as_ref() == Some(&file.sha256)
            })
            && read_frozen(work_dir, &record, &replacement.file).is_ok_and(|before| {
                lost_statements(&replacement.file, &before, &replacement.content).is_empty()
            })
    })
}

pub(crate) fn read_frozen(
    work_dir: &Path,
    record: &FreezeRecord,
    file: &str,
) -> Result<String, String> {
    if store::validate_relative(file).is_err() {
        return Err("(frozen file unavailable: unsafe contract file path)".to_string());
    }
    let wanted = normalize(file);
    let Some(recorded) = record
        .files
        .iter()
        .find(|recorded| normalize(&recorded.path) == wanted)
    else {
        return Err("(frozen file unavailable: file absent from freeze record)".to_string());
    };
    let path = store::frozen_file_path_for_record(work_dir, record, &recorded.path);
    let canonical = fs::canonicalize(work_dir)
        .map_err(|_| "(frozen file work directory unavailable)".to_string())?;
    let relative = path
        .strip_prefix(work_dir)
        .map_err(|_| "(frozen file path escapes the work directory)".to_string())?;
    let bytes =
        crate::fs::safe_read::read_bounded(&canonical, relative, store::MAX_FROZEN_FILE_BYTES)
            .map_err(|_| "(frozen file unavailable)".to_string())?;
    String::from_utf8(bytes).map_err(|_| "(frozen file unreadable as UTF-8 text)".to_string())
}

#[cfg(test)]
#[path = "slot_tests.rs"]
mod tests;
