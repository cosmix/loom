//! Track the directory from which a hook program can select code to run.

use std::path::{Component, Path, PathBuf};

use super::super::exec_wrappers::Reason;
use super::cd_state::redirects_cd;
use super::compound::Compound;
use super::paths::{expand, has_unquoted_pattern, known_path_expansion};
use super::{resolved, HookScan, WritableRoots};
use crate::parser::shell_lex::{simple_commands, SimpleCommand, Token, Word};

/// Check the basename even for an absolute executable. These tools can
/// select code from the project independently of how the shell found them.
/// The files cover versions and options, including classic Yarn and
/// `uvx --project`. Revisit if a tool stops reading project files entirely.
///
/// `git` is deliberately absent: it also takes programs from the working
/// directory (`core.fsmonitor` and hooks), but a session cannot write the files
/// it reads them from in a stage worktree, so refusing it would refuse every
/// operator git hook for nothing. Those files are the worktree's `.git`
/// pointer, the session's own `config.worktree`, `gitdir` and `commondir`, and
/// the common `config` and `hooks`; `deny_git_controls` in
/// `sandbox/control_surfaces/session_denies.rs` denies all of them.
pub(super) const CWD_DIRECTED: [(&str, &str); 19] = [
    ("npx", "node_modules/.bin, .npmrc"),
    ("bunx", "node_modules/.bin, .npmrc"),
    ("bun", "package.json, bunfig.toml"),
    ("npm", "package.json, .npmrc"),
    ("pnpm", "package.json, .npmrc"),
    ("yarn", "package.json, .npmrc"),
    ("uv", "uv.toml, pyproject.toml, .python-version"),
    ("uvx", "uv.toml, pyproject.toml, .python-version"),
    ("poetry", "pyproject.toml"),
    ("tox", "tox.ini"),
    ("nox", "noxfile.py"),
    ("make", "Makefile"),
    ("just", "justfile"),
    ("cargo", "rust-toolchain.toml, .cargo/config.toml"),
    ("go", "go.mod, go.work"),
    ("gradle", "settings.gradle"),
    ("mvn", ".mvn/"),
    ("rake", "Rakefile"),
    ("dotnet", "global.json, *.csproj"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HookCwd {
    Session,
    /// As the shell names it: `..` removed as text, links not followed.
    Fixed(PathBuf),
    Unknown,
}

impl HookCwd {
    /// The directory a relative word is read from; `None` when no literal names it.
    pub(super) fn directory(&self, repo_root: &Path) -> Option<PathBuf> {
        match self {
            Self::Session => Some(repo_root.to_path_buf()),
            Self::Fixed(path) => Some(resolved(path)),
            Self::Unknown => None,
        }
    }
}

/// How a command is joined to the one before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Join {
    /// The start, `;` or a newline.
    Sequence,
    And,
    /// `||` or a pipe: the command may not run, or runs in a subshell.
    Branch,
    /// `&` and subshell or case punctuation.
    Detached,
}

impl Join {
    fn of(operator: &str) -> Self {
        match operator {
            ";" => Self::Sequence,
            "&&" => Self::And,
            "||" | "|" | "|&" => Self::Branch,
            _ => Self::Detached,
        }
    }
}

/// Split before `simple_commands` drops the separators.
pub(super) fn steps(tokens: &[Token]) -> Vec<(Join, SimpleCommand<'_>)> {
    let mut join = Join::Sequence;
    let mut steps = Vec::new();
    for segment in tokens.split_inclusive(|token| matches!(token, Token::Control(_))) {
        let commands = simple_commands(segment);
        let empty = commands.is_empty();
        steps.extend(commands.into_iter().map(|command| (join, command)));
        if let Some(Token::Control(operator)) = segment.last() {
            // A newline straight after an operator continues its line.
            if !(empty && *operator == ";") {
                join = Join::of(operator);
            }
        }
    }
    steps
}

/// The directory each command of one command list starts in.
pub(super) struct CwdTrack {
    pub cwd: HookCwd,
    /// False where a `cd` might sit in a branch, loop, function or subshell,
    /// or follows state that changes what `cd` does.
    follows_cd: bool,
    /// The directory rests on a `cd` that ran only if an earlier command succeeded.
    conditional: bool,
    compound: Option<Compound>,
    entered: usize,
}

impl CwdTrack {
    pub(super) fn new(cwd: HookCwd, tokens: &[Token], steps: &[(Join, SimpleCommand<'_>)]) -> Self {
        Self {
            cwd,
            follows_cd: true,
            conditional: false,
            compound: Compound::first(tokens, steps),
            entered: 0,
        }
    }

    /// Only a sequence, or the successful left side of `&&`, carries a
    /// directory into the next command. A directory fixed ahead of a compound
    /// construct still holds inside it, unless the construct can run code
    /// again after a move.
    pub(super) fn enter(&mut self, join: Join) {
        match join {
            Join::And => {}
            Join::Sequence if !self.conditional => {}
            _ => {
                self.cwd = HookCwd::Session;
                self.conditional = false;
            }
        }
        if let Some(compound) = self.compound.filter(|c| c.step == self.entered) {
            self.follows_cd = false;
            if compound.moves_again {
                self.cwd = HookCwd::Unknown;
            }
        }
        self.entered += 1;
    }

    /// Stop crediting `cd` once a step changes what one does.
    pub(super) fn observe(
        &mut self,
        assignments: &[&Word],
        words: &[&Word],
        scan: &HookScan<'_>,
        roots: &WritableRoots,
    ) {
        self.follows_cd &= !redirects_cd(assignments, words, &self.cwd, scan, roots);
    }

    pub(super) fn leave(&mut self, join: Join, words: &[&Word], scan: &HookScan<'_>) {
        let next = next_cwd(self.cwd.clone(), words, scan);
        if next == self.cwd {
            return;
        }
        let credited = self.follows_cd && join != Join::Branch;
        if next != HookCwd::Unknown && !credited {
            // It may still have moved the shell off a directory fixed earlier.
            if matches!(self.cwd, HookCwd::Fixed(_)) {
                self.cwd = HookCwd::Unknown;
            }
            return;
        }
        self.conditional |= join == Join::And;
        self.cwd = next;
    }
}

/// Whether `program args` can move the shell in a way no literal names.
fn moves_unseen(program: &str, args: &[&Word]) -> bool {
    match program {
        "pushd" | "popd" | "eval" | "source" | "." => true,
        "command" | "builtin" => args
            .iter()
            .any(|word| matches!(word.value.as_str(), "cd" | "pushd" | "popd")),
        _ => false,
    }
}

fn next_cwd(cwd: HookCwd, words: &[&Word], scan: &HookScan<'_>) -> HookCwd {
    let Some((program, args)) = words.split_first() else {
        return cwd;
    };
    if moves_unseen(&program.value, args) {
        return HookCwd::Unknown;
    }
    if program.value != "cd" {
        return cwd;
    }
    let [dir] = args else {
        return HookCwd::Unknown;
    };
    let value = dir.value.as_str();
    if program.expands
        || value.starts_with('-')
        || !dir.substitutions.is_empty()
        || (dir.expands && !known_path_expansion(dir))
        || has_unquoted_pattern(&dir.raw)
    {
        return HookCwd::Unknown;
    }
    // Unquoted `~user`, `~+` and `~-` expand to directories this cannot know.
    if dir.raw.starts_with('~') && dir.raw != "~" && !dir.raw.starts_with("~/") {
        return HookCwd::Unknown;
    }
    // Quoted, a leading dollar or tilde is part of a relative directory's name.
    let literal = (!dir.expands && value.starts_with('$'))
        || (value.starts_with('~') && !dir.raw.starts_with('~'));
    let path = if literal {
        PathBuf::from(value)
    } else {
        expand(value, scan)
    };
    if path.is_absolute() {
        HookCwd::Fixed(normalized(&path))
    } else if !literal && (dir.expands || value.starts_with('~')) {
        HookCwd::Unknown
    } else if let HookCwd::Fixed(from) = cwd {
        HookCwd::Fixed(normalized(&from.join(path)))
    } else {
        cwd
    }
}

/// `..` and `.` removed as text, as the shell's `cd` does before it follows a link.
fn normalized(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                normal.pop();
            }
            Component::CurDir => {}
            part => normal.push(part),
        }
    }
    normal
}

pub(super) fn cwd_directed(
    name: &str,
    cwd: &HookCwd,
    session_cwd_root: Option<&Path>,
    roots: &WritableRoots,
) -> Option<Reason> {
    let (_, files) = CWD_DIRECTED.iter().find(|(program, _)| *program == name)?;
    let session_root = || roots.containing(&resolved(session_cwd_root?));
    let root = match cwd {
        HookCwd::Session => Some(session_root()?),
        HookCwd::Fixed(path) => Some(roots.containing(&resolved(path))?),
        // A dynamic cd can land in the checkout even after a fixed cd.
        HookCwd::Unknown => session_root(),
    };
    let location = match root {
        Some(root) => format!(
            "in a stage session is the stage worktree under the session-writable root {}",
            root.display()
        ),
        None => "could be under a session-writable root".to_string(),
    };
    Some(Reason::writable(format!(
        "`{name}` reads what it runs from {files} in the hook's working directory, which \
         {location}; start the hook with `cd <a fixed directory outside every writable root> &&`"
    )))
}
