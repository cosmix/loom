//! What names a failed impact selection: the id the gate reports and a dispute
//! names, the digest identifying its tests, and the tail of its run's output.
//! The failure record itself is `models::impact`.
//!
//! A selection is one runner's tests in one package, so a failure is judged
//! per selection: the adapters read counts from a run's output, never which
//! test failed.

use anyhow::{bail, Result};
use std::collections::BTreeSet;
use std::path::Path;

use crate::models::dispute::{tail_to_byte_limit, FAILURE_OUTPUT_MAX_BYTES};
use crate::models::impact::MAX_ID_BYTES;
use crate::testrun::{registry, TestTarget};
use crate::utils::sha256_hex;
use crate::verify::criteria::ProbeRun;

/// Lowercase hex SHA-256 identifying a selection: its distinct targets, each
/// as its package-relative file and optional test name, in sorted order, every
/// field length-prefixed. The file is part of the identity because scoped Rust
/// binaries may share a libtest name; order and repeats are not.
pub(crate) fn selection_digest(targets: &[TestTarget]) -> String {
    let distinct: BTreeSet<(&str, Option<&str>)> = targets
        .iter()
        .map(|target| (target.file.as_str(), target.name.as_deref()))
        .collect();
    let mut bytes = Vec::new();
    let mut field = |tag: &[u8], text: &str| {
        bytes.extend_from_slice(tag);
        bytes.extend_from_slice(&(text.len() as u64).to_le_bytes());
        bytes.extend_from_slice(text.as_bytes());
    };
    for (file, name) in distinct {
        field(b"f", file);
        match name {
            Some(name) => field(b"n", name),
            None => field(b"-", ""),
        }
    }
    sha256_hex(&bytes)
}

/// What starts every id; the runner name follows it up to [`ID_SEPARATOR`].
const ID_PREFIX: &str = "IT-";
/// Ends the runner name: no registered runner name holds it (they are
/// lowercase words joined by `-`), so the first one splits an id whatever
/// its package path holds.
const ID_SEPARATOR: char = ':';

/// The id of `runner`'s selection in `package`, checkout-relative:
/// `IT-<runner>:<package>`.
pub fn failure_id(runner: &str, package: &Path) -> String {
    format!(
        "{ID_PREFIX}{runner}{ID_SEPARATOR}{}",
        package_label(package)
    )
}

/// Check that `id` has the shape `failure_id` gives: a registered runner
/// and a package path of printable characters, at most `MAX_ID_BYTES` long.
pub fn check_failure_id(id: &str) -> Result<()> {
    let shape = "IT-<runner>:<package>, as `loom stage complete` lists it";
    let Some((runner, package)) = split_failure_id(id) else {
        bail!("'{id}' is not an impact-test id ({shape})");
    };
    if registry::by_name(runner).is_none() {
        bail!("'{id}' names no test runner loom knows ({shape})");
    }
    if package.is_empty() || id.len() > MAX_ID_BYTES || id.chars().any(char::is_control) {
        bail!("'{id}' is not an impact-test id ({shape})");
    }
    Ok(())
}

/// The runner name and package label of an id of the shape `failure_id` gives.
pub(super) fn split_failure_id(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix(ID_PREFIX)?.split_once(ID_SEPARATOR)
}

/// The package as a note names it: its checkout-relative path, `.` for the root.
pub(super) fn package_label(package: &Path) -> String {
    if package.as_os_str().is_empty() {
        ".".to_string()
    } else {
        package.display().to_string()
    }
}

/// The end of what `run` printed, stdout first: a runner's verdict and its
/// failures come last.
pub(super) fn output_tail(run: &ProbeRun) -> String {
    let combined = match (run.stdout.trim().is_empty(), run.stderr.trim().is_empty()) {
        (_, true) => run.stdout.clone(),
        (true, false) => run.stderr.clone(),
        (false, false) => format!("{}\n--- stderr ---\n{}", run.stdout, run.stderr),
    };
    tail_to_byte_limit(&combined, FAILURE_OUTPUT_MAX_BYTES)
}
