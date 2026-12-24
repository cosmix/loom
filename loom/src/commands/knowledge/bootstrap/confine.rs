//! Running bootstrap's `claude` under a loom capsule: the completion marker,
//! the confined start, the dry-run command and the removal of what the
//! capsule preparation left behind.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::claude::{commands_may_read, ClaudeOutcome, AGENT_TEAMS_ENV};
use crate::orchestrator::terminal::launch::{
    cleanup_session_settings, prepare_operator_capsule, OperatorCapsule,
};
use crate::process::sign_in::SESSION_KEY_ENV;

const REFUSAL: &str = "bootstrap runs Claude only under a loom capsule; this host cannot supply \
                       one; nothing was started (--structural-only runs without a model)";

/// The completion marker's name in the session's scratch directory.
const MARKER: &str = "bootstrap.done";

/// The variables whose values the dry run prints, besides the locations
/// `commands_may_read` allows. Every other value could be a secret.
const PRINTABLE_NAMES: [&str; 15] = [
    "HOME",
    "PATH",
    "USER",
    "LOGNAME",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TERM",
    "SHELL",
    "TMPDIR",
    "XDG_RUNTIME_DIR",
    "LOOM_BIN",
    "LOOM_HOOK_PATH",
    "LOOM_DOCS_ROOT",
    "LOOM_OPERATOR_CAPSULE",
];

/// A prepared capsule. Dropping it removes the capsule file and the scratch
/// directory, unless the dry run keeps them.
pub(super) struct Confinement {
    capsule: OperatorCapsule,
    repo_root: PathBuf,
    keep: bool,
}

impl Confinement {
    /// An error means `claude` cannot be confined: start nothing.
    pub(super) fn prepare(repo_root: &Path) -> Result<Self> {
        let capsule = prepare_operator_capsule(repo_root).context(REFUSAL)?;
        Ok(Self::new(repo_root, capsule))
    }

    pub(super) fn new(repo_root: &Path, capsule: OperatorCapsule) -> Self {
        Self {
            capsule,
            repo_root: repo_root.to_path_buf(),
            keep: false,
        }
    }

    /// The marker path: the capsule lets the session write its scratch
    /// directory and nothing under `.loom/`.
    pub(super) fn marker(&self) -> PathBuf {
        self.capsule.scratch_dir.join(MARKER)
    }

    fn argv(&self, args: &[String]) -> Vec<String> {
        self.capsule.args.iter().chain(args).cloned().collect()
    }

    /// Run the session, then remove the capsule and scratch directory.
    pub(super) fn run(
        self,
        claude_path: &Path,
        repo_root: &Path,
        args: &[String],
    ) -> Result<ClaudeOutcome> {
        crate::claude::run_foreground_isolated(
            claude_path,
            repo_root,
            &self.argv(args),
            &self.marker(),
            &self.capsule.env,
        )
    }

    /// Keep the capsule's files and return the lines `--dry-run` prints, after
    /// warning on stderr when the command takes values from the shell.
    pub(super) fn dry_run(mut self, claude_path: &Path, args: &[String]) -> String {
        self.keep = true;
        if let Some(warning) = self.exposure_warning() {
            eprintln!("{warning}");
        }
        format!(
            "capsule: {}\n{}",
            self.capsule.settings_path,
            self.command_line(claude_path, args)
        )
    }

    /// One line naming the variables the printed command takes from the shell,
    /// whose values pasting it exposes; `None` when it takes none.
    pub(super) fn exposure_warning(&self) -> Option<String> {
        let names: Vec<_> = self
            .capsule
            .env
            .iter()
            .map(|(name, _)| name.to_string_lossy())
            .filter(|name| !may_print(name))
            .collect();
        (!names.is_empty()).then(|| {
            format!(
                "warning: pasting this command puts the values of {} in the arguments of env, \
                 which other users of this machine can read until claude starts",
                names.join(", ")
            )
        })
    }

    /// The command that starts the same session from a shell: in the checkout,
    /// under `env -i`.
    pub(super) fn command_line(&self, claude_path: &Path, args: &[String]) -> String {
        let mut words = vec!["env".to_string(), "-i".to_string()];
        words.extend(self.capsule.env.iter().map(assignment));
        words.push(format!("{AGENT_TEAMS_ENV}=1"));
        words.push(quote(&claude_path.to_string_lossy()));
        words.extend(self.argv(args).iter().map(|arg| quote(arg)));
        let root = quote(&self.repo_root.to_string_lossy());
        format!("cd {root} && {}", words.join(" "))
    }
}

impl Drop for Confinement {
    fn drop(&mut self) {
        if self.keep {
            return;
        }
        let work_dir = self.repo_root.join(".loom").join("work");
        cleanup_session_settings(&work_dir, &self.capsule.session_id);
        if let Err(error) = remove_scratch(&self.capsule.scratch_dir) {
            eprintln!("warning: {error:#}");
        }
    }
}

fn remove_scratch(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(error).with_context(|| format!("failed to remove {}", dir.display()))
        }
        _ => Ok(()),
    }
}

/// `NAME=value`, or for a value that could be a secret `NAME="$NAME"`, which
/// takes it from the shell the command is pasted into. The API key is read
/// from whichever of its two variables that shell holds it in.
fn assignment((name, value): &(OsString, OsString)) -> String {
    let name = name.to_string_lossy();
    if may_print(&name) {
        return format!("{name}={}", quote(&OsStr::to_string_lossy(value)));
    }
    if name == SESSION_KEY_ENV {
        return format!("{name}=\"${{{name}:-$ANTHROPIC_API_KEY}}\"");
    }
    format!("{name}=\"${name}\"")
}

fn may_print(name: &str) -> bool {
    PRINTABLE_NAMES.contains(&name) || commands_may_read(name)
}

fn quote(word: &str) -> String {
    shell_escape::escape(Cow::from(word)).into_owned()
}
