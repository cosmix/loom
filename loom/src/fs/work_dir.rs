use anyhow::{bail, Context, Result};
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use crate::fs::knowledge::KnowledgeDir;

mod config;
pub(crate) mod config_sections;
mod discovery;
pub use config::{load_config, load_config_required, Config};
pub(crate) use config_sections::ModelsConfig;
pub use config_sections::{
    configured_effort, insert_key, lane_effort_key, load_lane_efforts, read_config,
    read_context_config, read_plan_config, read_plan_sandbox, read_pressure_config,
    read_remote_control_config, remove_key, resolve_context_ceiling_tokens,
    resolve_stage_model_effort, update_config, write_config, write_context_config,
    write_plan_sandbox, write_remote_control_config, PlanConfig, PressureConfig,
};

mod context_config;
pub use context_config::ContextConfig;

/// Directory holding loom's per-project data; `work/` is one of its children,
/// `cache/` (written by `loom map`) another.
const LOOM_DIR: &str = ".loom";
/// The state root's own name under [`LOOM_DIR`].
const WORK_DIR: &str = "work";
/// The state root's subdirectories, created by `WorkDir::load` when missing. `terminal-history`
/// exists from the start: session capsules deny it, and the sandbox skips a missing deny path.
#[rustfmt::skip]
pub const STATE_SUBDIRS: [&str; 11] = [
    "signals", "handoffs", "archive", "stages", "sessions", "crashes", "memory",
    "wrappers", "pids", "logs", "terminal-history",
];

pub struct WorkDir {
    root: PathBuf,
}

impl WorkDir {
    /// Resolve the workspace for `base_path`, picking the root exactly once.
    ///
    /// Whatever root resolves is the workspace for reads AND writes. The only
    /// state root is `<repo>/.loom/work`; a `.work/` directory is ordinary
    /// project content and never adopted, so `initialize()` on a fresh repo
    /// lands at `.loom/work`.
    pub fn new<P: AsRef<Path>>(base_path: P) -> Result<Self> {
        let temp_dir = std::env::temp_dir();
        let temp_root = temp_dir.canonicalize().unwrap_or(temp_dir);
        Ok(Self::resolve(base_path.as_ref(), Some(&temp_root)))
    }

    /// The resolution `new` wraps. `temp_root` is a parameter (rather than
    /// read from `std::env::temp_dir()` here) so tests can supply their own
    /// without mutating the process-wide `TMPDIR`.
    fn resolve(base: &Path, temp_root: Option<&Path>) -> Self {
        // `base` itself first, uncanonicalized: callers passing "." (see
        // `commands/status.rs`) get a root relative to it, as they always have.
        if let Some(root) = discovery::workspace_at(base) {
            return Self { root };
        }

        // Search upward for a workspace, bounded at the enclosing repository
        // and (when `base` sits under it) at the OS temp root: a TMPDIR in a
        // checkout (`<repo>/target/tmp`) sits below its `.git`, so the repo-root
        // bound alone would walk into the checkout's workspace (`discovery::walk_up`).
        let mut fallback = base.to_path_buf();
        if let Ok(abs) = base.canonicalize() {
            if let Some(repo_root) = discovery::nearest_git_root(&abs) {
                let floor = temp_root.filter(|t| abs.starts_with(t));
                if let Some(root) = discovery::walk_up(&abs, repo_root, floor) {
                    return Self { root };
                }
                fallback = discovery::fallback_root(&abs, repo_root, floor, fallback);
            }
        }

        if discovery::base_names_state_root(base) {
            return Self {
                root: base.to_path_buf(),
            };
        }

        Self {
            root: fallback.join(LOOM_DIR).join(WORK_DIR),
        }
    }

    pub fn initialize(&self) -> Result<()> {
        if self.root.exists() {
            bail!("{} already exists", self.root.display());
        }

        // Recursive: the `.loom/` parent may not exist yet.
        let mut root_builder = fs::DirBuilder::new();
        root_builder.recursive(true).mode(0o700);
        root_builder
            .create(&self.root)
            .with_context(|| format!("Failed to create {}", self.root.display()))?;

        self.ensure_layout()
    }

    /// Adopt a state directory that already exists on disk but holds no
    /// orchestration state — e.g. a phantom directory a stale `LOOM_WORK_DIR`
    /// pin caused a hook to materialize against a since-deleted workspace.
    /// `commands/init/execute.rs` decides when that is actually safe (no
    /// `config.toml`, no stage/session files) before calling this.
    ///
    /// Requires `self.root` to already exist — bails otherwise, unlike
    /// `initialize()`, which requires the opposite and creates it. Never
    /// creates the root itself, so a caller's `InitGuard` must not delete a
    /// directory this call did not create.
    pub fn adopt_existing(&self) -> Result<()> {
        if !self.root.exists() {
            bail!("{} does not exist; nothing to adopt", self.root.display());
        }

        self.ensure_layout()
    }

    /// The layout work both `initialize()` and `adopt_existing()` need once
    /// `self.root` exists: the private-mode subdirectories, the README, and
    /// the knowledge directory. Idempotent — skips anything already present,
    /// so `adopt_existing()` can call it against a state root that already
    /// holds some (but not all) of this layout.
    fn ensure_layout(&self) -> Result<()> {
        for subdir in &STATE_SUBDIRS {
            let path = self.root.join(subdir);
            if path.exists() {
                continue;
            }
            let mut builder = fs::DirBuilder::new();
            builder.mode(0o700);
            builder
                .create(&path)
                .with_context(|| format!("Failed to create {subdir} directory"))?;
        }

        if !self.root.join("README.md").exists() {
            self.create_readme()?;
        }

        // Initialize knowledge directory with template files.
        // KnowledgeDir expects the project root, two hops above the state
        // root, which is why this goes through `project_root()` rather than a
        // bare `parent()`.
        if let Some(project_root) = self.project_root() {
            KnowledgeDir::new(project_root)?.initialize()?;
        }

        Ok(())
    }

    pub fn load(&self) -> Result<()> {
        if !self.root.exists() {
            bail!(
                "{} does not exist. Run 'loom init' first.",
                self.root.display()
            );
        }

        self.validate_structure()?;

        Ok(())
    }

    fn validate_structure(&self) -> Result<()> {
        for dir in &STATE_SUBDIRS {
            let path = self.root.join(dir);
            if !path.exists() {
                // Auto-create missing directories instead of failing, at the
                // same 0o700 mode `initialize()`/`ensure_layout()` use — a
                // plain `create_dir` would land these at the process umask
                // instead, inside an otherwise-0700 state root.
                let mut builder = fs::DirBuilder::new();
                builder.mode(0o700);
                builder
                    .create(&path)
                    .with_context(|| format!("Failed to create missing directory: {dir}"))?;
            }
        }

        Ok(())
    }

    fn create_readme(&self) -> Result<()> {
        let readme_content = r#"# loom Work Directory

This directory is managed by loom CLI and contains:

- `signals/` - Inter-agent communication
- `handoffs/` - Context handoff records
- `archive/` - Archived entities
- `stages/` - Stage definitions and status
- `sessions/` - Active session tracking
- `crashes/` - Crash reports and diagnostics
- `logs/` - Per-session captured stderr (`<session-id>.stderr.log`)

Do not manually edit these files unless you know what you're doing.
"#;

        fs::write(self.root.join("README.md"), readme_content).context("Failed to create README.md")
    }

    pub fn signals_dir(&self) -> PathBuf {
        self.root.join("signals")
    }

    pub fn handoffs_dir(&self) -> PathBuf {
        self.root.join("handoffs")
    }

    pub fn archive_dir(&self) -> PathBuf {
        self.root.join("archive")
    }

    pub fn stages_dir(&self) -> PathBuf {
        self.root.join("stages")
    }

    pub fn sessions_dir(&self) -> PathBuf {
        self.root.join("sessions")
    }

    pub fn crashes_dir(&self) -> PathBuf {
        self.root.join("crashes")
    }

    /// Path to `.loom/work/disputes/` — adjudication artifacts. See
    /// `models/dispute.rs` for the per-id directory schema.
    pub fn disputes_dir(&self) -> PathBuf {
        self.root.join("disputes")
    }

    /// Path to `.loom/work/plan_versions/` — plan amendment snapshots and
    /// audit log. Populated by the Stage 3 plan-amendment pipeline.
    pub fn plan_versions_dir(&self) -> PathBuf {
        self.root.join("plan_versions")
    }

    /// Get the config.toml path
    pub fn config_path(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    /// Ensure a subdirectory exists, creating it if needed
    ///
    /// # Arguments
    /// * `name` - The subdirectory name relative to the state root
    ///
    /// # Returns
    /// The full path to the directory
    pub fn ensure_dir(&self, name: &str) -> Result<PathBuf> {
        let dir = self.root.join(name);
        fs::create_dir_all(&dir).with_context(|| format!("Failed to create {name} directory"))?;
        Ok(dir)
    }

    /// Load and parse config.toml
    ///
    /// # Returns
    /// * `Ok(Some(Config))` - Config loaded and parsed successfully
    /// * `Ok(None)` - Config file doesn't exist
    /// * `Err(_)` - Failed to read or parse config
    pub fn load_config(&self) -> Result<Option<Config>> {
        load_config(&self.root)
    }

    /// Load config.toml, returning an error if it doesn't exist
    pub fn load_config_required(&self) -> Result<Config> {
        load_config_required(&self.root)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The project root holding this state directory.
    ///
    /// Two hops up from `.loom/work`. Every caller goes through here (or
    /// [`Self::project_root`], its alias) so the hop count exists in exactly
    /// one place.
    pub fn repo_root(&self) -> Option<&Path> {
        discovery::repo_root_of(&self.root)
    }

    /// Get the project root.
    pub fn project_root(&self) -> Option<&Path> {
        self.repo_root()
    }

    /// The docs root of the project holding this state directory. A layout
    /// naming no project root has the default root.
    pub fn docs_root(&self) -> Result<crate::fs::docs_root::DocsRoot> {
        match self.project_root() {
            Some(project_root) => crate::fs::docs_root::docs_root_for(project_root),
            None => Ok(crate::fs::docs_root::DocsRoot::default()),
        }
    }

    /// Get the main project root by following symlinks.
    ///
    /// In a worktree the state root is a symlink into the main repo's:
    /// `.loom/work -> ../../../.loom/work`. This method resolves that symlink
    /// to find the true main repository root.
    ///
    /// - If the state root is a symlink, follows it and applies the state
    ///   root's hop count to the resolved path.
    /// - Otherwise returns the regular project root (same as `project_root()`).
    pub fn main_project_root(&self) -> Option<PathBuf> {
        if self.root.is_symlink() {
            // Read the symlink target
            if let Ok(link_target) = fs::read_link(&self.root) {
                // If the symlink is relative, resolve it against the directory
                // holding the link itself.
                let resolved = if link_target.is_relative() {
                    self.root.parent()?.join(&link_target)
                } else {
                    link_target
                };

                // Canonicalize to get the absolute path
                if let Ok(canonical) = resolved.canonicalize() {
                    return discovery::repo_root_of(&canonical).map(|p| p.to_path_buf());
                }
            }
            None
        } else {
            // Not a symlink, return regular project root
            self.project_root().map(|p| p.to_path_buf())
        }
    }
}

#[cfg(test)]
mod tests;
