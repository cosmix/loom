//! The docs root a request works under.

use anyhow::Result;

use super::context::PlanContext;
use super::request::ApiResponse;
use crate::fs::docs_root::{docs_root_for, DocsRoot, DEFAULT_DOCS_ROOT};

impl PlanContext {
    /// The project's docs root. Resolved per call, never cached: `loom docs move` changes it
    /// under a running server. A handler resolves it once and passes it down.
    pub(crate) fn docs_root(&self) -> Result<DocsRoot> {
        docs_root_for(self.root())
    }

    /// [`Self::docs_root`] for a handler that answers with an [`ApiResponse`]: a conflict or an
    /// invalid preference becomes a 500 naming the cause.
    pub(crate) fn docs_root_or_respond(&self) -> Result<DocsRoot, ApiResponse> {
        self.docs_root()
            .map_err(|error| ApiResponse::error(500, "docs_root", &format!("{error:#}")))
    }
}

/// The docs root's name for `GET /api/server` and `hello`. A root that cannot be resolved (a
/// conflict, an invalid preference) is logged and reported as the default, so the page still
/// loads.
pub(super) fn docs_root_name(resolved: Result<DocsRoot>) -> String {
    match resolved {
        Ok(docs_root) => docs_root.name().to_owned(),
        Err(error) => {
            tracing::warn!("the docs root cannot be resolved: {error:#}");
            DEFAULT_DOCS_ROOT.to_owned()
        }
    }
}
