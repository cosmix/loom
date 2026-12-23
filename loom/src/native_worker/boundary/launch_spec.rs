//! What a boundary runs: the provider program, its arguments, how its package
//! and its home are exposed, and what of the worktree stays read-only.
use std::ffi::OsString;
use std::path::PathBuf;

/// One provider process to start inside the boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderLaunch {
    /// The provider executable as found on the host.
    pub program: PathBuf,
    /// The arguments handed to `program`, after the launcher's own.
    pub args: Vec<OsString>,
    /// How the executable and what ships with it are exposed.
    pub package: PackageKind,
    /// The provider's state directory and how it reaches the boundary.
    pub home: HomeKind,
    /// Variables added to the boundary's environment after its allowlist.
    pub extra_env: Vec<(String, String)>,
    /// Worktree entry names that stay read-only inside the boundary.
    pub protected: Vec<String>,
    /// Whether the worktree is writable inside the boundary.
    pub worktree_writable: bool,
}

/// How the provider executable is exposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageKind {
    /// A codex binary: a standalone release binds whole, any other layout
    /// binds the executable alone; the npm/bun launcher script resolves to the
    /// native binary it bundles.
    CodexRelease,
    /// The canonical executable file alone, bound read-only at its own path.
    /// A script is refused.
    Executable,
}

/// The provider's state directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeKind {
    /// Host `~/.codex`. Linux: a private tmpfs inside the boundary, onto
    /// which only `sessions/`, the auth files and `AGENTS.md` are bound from
    /// this path. macOS: hidden; the auth files and `AGENTS.md` are copied
    /// into the private invocation root.
    Codex { codex_home: PathBuf },
    /// The private agy run directory `<loom user dir>/agy/runs/<run id>`.
    /// Linux: its `.gemini` is bound read-write at `<HOME>/.gemini` and
    /// `HOME` stays the host's. macOS: `HOME` is the run directory.
    Agy { run_dir: PathBuf },
}

impl ProviderLaunch {
    /// `codex app-server` with the host Codex home `codex_home`.
    pub fn codex(codex_home: PathBuf, codex_program: PathBuf, subagents: bool) -> Self {
        Self {
            program: codex_program,
            args: super::app_server_args(subagents),
            package: PackageKind::CodexRelease,
            home: HomeKind::Codex { codex_home },
            extra_env: Vec::new(),
            protected: vec![".codex".to_string()],
            worktree_writable: true,
        }
    }
}
