//! The solo planner's chat store: the hosted schema in its own directory, so neither mode ever
//! opens the other's database.

use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use anyhow::{bail, Context, Result};

use super::{schema, Records};

pub(crate) const SOLO_DIR: &str = "solo";

/// Opens `<runtime_dir>/solo/records.sqlite` with every schema part. A `solo` entry that is a
/// symlink or is not a directory is refused, and nothing is created behind it.
pub(crate) fn open(runtime_dir: &Path) -> Result<Records> {
    let dir = runtime_dir.join(SOLO_DIR);
    match fs::symlink_metadata(&dir) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => bail!(
            "solo records path is not a plain directory: {}",
            dir.display()
        ),
        Err(error) if error.kind() == ErrorKind::NotFound => DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .with_context(|| format!("create {}", dir.display()))?,
        Err(error) => return Err(error).with_context(|| format!("inspect {}", dir.display())),
    }
    Records::open(&dir, &schema::all_parts())
}
