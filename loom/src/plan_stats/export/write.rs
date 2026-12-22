//! The create-new writer of the export file.

use std::fs::OpenOptions;
use std::os::fd::OwnedFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::fs::safe_replace::create_new::publish_new_in_dir;

use super::types::StatsExport;

pub(super) fn write_export(out: &Path, export: &StatsExport) -> Result<()> {
    let name = out
        .file_name()
        .with_context(|| format!("{} has no file name", out.display()))?;
    // `Path` drops a trailing separator or `/.`, which would write a file the user named
    // as a directory.
    if !out
        .as_os_str()
        .as_encoded_bytes()
        .ends_with(name.as_encoded_bytes())
    {
        bail!(
            "{} ends in a path separator; --out must name a file",
            out.display()
        );
    }
    let parent = out
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    // O_DIRECTORY refuses anything else at once; a plain open of a FIFO blocks.
    let dir: OwnedFd = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY)
        .open(parent)
        .with_context(|| format!("cannot open parent directory for {}", out.display()))?
        .into();

    let mut bytes = serde_json::to_vec_pretty(export)
        .with_context(|| format!("cannot encode export for {}", out.display()))?;
    bytes.push(b'\n');
    let written = publish_new_in_dir(&dir, name, &bytes, 0o600)
        .with_context(|| format!("cannot write {}", out.display()))?;
    if !written {
        bail!(
            "{} already exists; loom stats export never replaces a file, choose another --out",
            out.display()
        );
    }
    Ok(())
}
