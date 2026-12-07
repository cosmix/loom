//! Blob reads for one startup reindex: thousands of versions share one
//! `git cat-file --batch` process and one docs root lookup.
use std::path::Path;

use anyhow::{bail, Result};

use super::{oid, path_in_docs, removed_path};
use crate::fs::docs_root::{docs_root_for, DocsRoot};
use crate::git::runner::{BatchObject, CatFileBatch};
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::live::versions::VersionId;

/// The docs root is read once: a `loom docs move` during a reindex is seen by the next.
pub(in crate::plan_server::live::versions) struct RecoveryReader {
    batch: CatFileBatch,
    docs: DocsRoot,
}

impl RecoveryReader {
    pub(in crate::plan_server::live::versions) fn start(root: &Path) -> Result<Self> {
        Ok(Self {
            docs: docs_root_for(root)?,
            batch: CatFileBatch::start(root, MAX_EDIT_BYTES as u64)?,
        })
    }

    /// What `blob_text`, or `removed_text` when `removed`, reads for `rel` at `commit`.
    pub(in crate::plan_server::live::versions) fn text(
        &mut self,
        commit: &VersionId,
        rel: &Path,
        removed: bool,
    ) -> Result<String> {
        let path = path_in_docs(&self.docs, rel)?;
        let path = if removed { removed_path(&path) } else { path };
        let spec = format!("{}:{path}", oid(&commit.0)?);
        match self.batch.read(&spec)? {
            BatchObject::Blob(bytes) => Ok(String::from_utf8(bytes)?),
            BatchObject::TooLarge(_) => bail!("document exceeds 1 MiB"),
            BatchObject::Missing => bail!("version blob {spec} is missing"),
            BatchObject::NotBlob(kind) => bail!("version path {spec} is a {kind}"),
        }
    }
}
