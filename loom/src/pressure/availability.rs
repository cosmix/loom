//! Whether the Codex half of a pressure round can run on this host.

use std::path::{Path, PathBuf};

use super::codex_run::codex_skill_installed;

/// The Codex binary to run, or why no Codex review is possible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodexAvailability {
    Ready(PathBuf),
    Missing(MissingCodex),
}

/// The part of the Codex installation that is absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingCodex {
    Binary,
    Skill,
}

impl MissingCodex {
    /// The sentence shown to the user.
    pub fn reason(self) -> &'static str {
        match self {
            MissingCodex::Binary => "The codex CLI is not installed.",
            MissingCodex::Skill => {
                "Codex's pressure skill is not installed under $CODEX_HOME/skills/pressure/."
            }
        }
    }
}

impl CodexAvailability {
    /// Look up the Codex binary and its pressure skill.
    pub fn detect() -> Self {
        Self::from_parts(
            crate::codex::find_codex_path().ok(),
            codex_skill_installed(),
        )
    }

    /// A missing binary wins over a missing skill.
    pub fn from_parts(binary: Option<PathBuf>, skill: bool) -> Self {
        match binary {
            None => Self::Missing(MissingCodex::Binary),
            Some(_) if !skill => Self::Missing(MissingCodex::Skill),
            Some(path) => Self::Ready(path),
        }
    }

    /// The binary to run, when Codex is ready.
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Ready(path) => Some(path),
            Self::Missing(_) => None,
        }
    }

    /// Why Codex cannot run, when it cannot.
    pub fn missing_reason(&self) -> Option<&'static str> {
        match self {
            Self::Ready(_) => None,
            Self::Missing(missing) => Some(missing.reason()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_parts_prefers_the_missing_binary() {
        let codex = PathBuf::from("/usr/bin/codex");
        assert_eq!(
            CodexAvailability::from_parts(None, false),
            CodexAvailability::Missing(MissingCodex::Binary)
        );
        assert_eq!(
            CodexAvailability::from_parts(None, true),
            CodexAvailability::Missing(MissingCodex::Binary)
        );
        assert_eq!(
            CodexAvailability::from_parts(Some(codex.clone()), false),
            CodexAvailability::Missing(MissingCodex::Skill)
        );
        let ready = CodexAvailability::from_parts(Some(codex.clone()), true);
        assert_eq!(ready.path(), Some(codex.as_path()));
        assert_eq!(ready.missing_reason(), None);
    }
}
