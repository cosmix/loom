//! The `[docs]` section of `~/.loom/config.toml`: the preferred docs root
//! (`docs.root`), the first-level directory holding loom's plans, product docs
//! and knowledge tree. An existing loom tree wins over it; see
//! [`crate::fs::docs_root::resolve_docs_root`].

use anyhow::Result;
use toml_edit::DocumentMut;

use super::{parse, ConfigValue, KeySpec, Origin, UserConfig};
use crate::fs::docs_root::DEFAULT_DOCS_ROOT;

/// The `[docs]` section as the file set it. `root` is the raw string:
/// [`crate::fs::docs_root::docs_root_preference`] validates it, so an invalid
/// hand-edited value surfaces as an error where the root is resolved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct DocsSection {
    root: Option<String>,
}

impl DocsSection {
    /// Parse the `[docs]` keys out of `doc`.
    pub(super) fn parse(doc: &DocumentMut) -> Result<Self> {
        Ok(Self {
            root: parse::get_string(doc, "docs", "root")?,
        })
    }
}

impl UserConfig {
    /// The `docs.root` preference as written, or `None` when unset.
    pub fn docs_root(&self) -> Option<&str> {
        self.docs.root.as_deref()
    }

    /// The typed value and origin for a `docs.*` key, or `None` when `spec`
    /// is not one — the arm `UserConfig::value_of` delegates to.
    pub(super) fn docs_value_of(&self, spec: &KeySpec) -> Option<(ConfigValue, Origin)> {
        match spec.name {
            "docs.root" => Some((
                ConfigValue::Text(self.docs_root().unwrap_or(DEFAULT_DOCS_ROOT).to_owned()),
                self.origin_of(self.docs.root.as_ref()),
            )),
            _ => None,
        }
    }

    /// The `[docs]` block of `loom config --print`. Ends with a single newline —
    /// [`UserConfig::to_toml_string`] supplies the blank line separating sections.
    pub(super) fn docs_toml(&self) -> String {
        format!(
            "[docs]\nroot = {}\n",
            ConfigValue::Text(self.docs_root().unwrap_or(DEFAULT_DOCS_ROOT).to_owned())
                .to_toml_literal(),
        )
    }
}
