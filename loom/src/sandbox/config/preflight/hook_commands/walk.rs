//! Follow each branch independently so an unknown command cannot hide a
//! writable file earlier or later in the hook.

use std::path::{Path, PathBuf};

use super::super::exec_wrappers::{
    check_followable, interpreter_family, interpreter_option_width, is_shell, runs_inline_code,
    runtime_script, shell_runs_inert, wrapped_command, Reason,
};
use super::paths::{
    check_argument_paths, check_assignment_path, known_path_expansion, locate_word,
};
use super::session_cwd::{cwd_directed, steps, CwdTrack, HookCwd};
use super::{HookScan, WritableRoots};
use crate::parser::shell_lex::{lex, Token, Word};

/// Reserved words that may stand in front of a command in the same step.
pub(super) const PREFIX_WORDS: [&str; 11] = [
    "time", "!", "{", "if", "then", "elif", "else", "while", "until", "do", "function",
];

/// How deep wrappers and inline shell strings may nest in one hook command.
const MAX_NESTING: usize = 8;

#[derive(Default)]
pub(super) struct Walk {
    pub targets: Vec<PathBuf>,
    pub proven: Vec<Reason>,
    pub unverified: Vec<Reason>,
}

#[derive(Clone, Copy)]
struct Context<'a> {
    scan: &'a HookScan<'a>,
    roots: &'a WritableRoots,
    cwd: &'a HookCwd,
    depth: usize,
}

pub(super) fn command_targets(command: &str, scan: &HookScan<'_>, roots: &WritableRoots) -> Walk {
    let mut walk = Walk::default();
    let context = Context {
        scan,
        roots,
        cwd: &HookCwd::Session,
        depth: 0,
    };
    walk.commands(command, context);
    walk
}

impl Walk {
    fn record(&mut self, reason: Reason) {
        if reason.is_proven() {
            self.proven.push(reason);
        } else {
            self.unverified.push(reason);
        }
    }

    fn commands(&mut self, command: &str, context: Context<'_>) {
        let tokens = lex(command);
        if tokens
            .iter()
            .any(|token| matches!(token, Token::Redirect(_) | Token::Control("(" | ")" | ";;")))
        {
            self.record("unsupported shell operator".into());
        }
        // Inline shells inherit the enclosing directory but cannot change it.
        let steps = steps(&tokens);
        let mut track = CwdTrack::new(context.cwd.clone(), &tokens, &steps);
        if steps.is_empty() {
            self.record("no executable".into());
        }
        for (join, command) in steps {
            track.enter(join);
            let current = Context {
                cwd: &track.cwd,
                ..context
            };
            let (index, exec) = self.program_index(&command.words, current);
            let (prefix, words) = command.words.split_at(index);
            self.simple_targets(words, exec, current);
            track.observe(prefix, words, context.scan, context.roots);
            if !exec {
                track.leave(join, words, context.scan);
            }
        }
    }

    /// The shell runs its own builtins, but `exec` and wrappers look them up on PATH.
    fn simple_targets(&mut self, words: &[&Word], exec: bool, context: Context<'_>) {
        let Some((program, args)) = words.split_first() else {
            self.record("no executable".into());
            return;
        };
        if args.iter().any(|word| {
            !word.substitutions.is_empty() || (word.expands && !known_path_expansion(word))
        }) {
            self.record("dynamic shell expansion".into());
        }
        if !exec {
            match shell_runs_inert(&program.value) {
                Ok(true) => return,
                Ok(false) => {}
                Err(reason) => {
                    self.record(reason);
                    // Only the exact spelling is the builtin. `Read` is a PATH
                    // program on a case-insensitive filesystem, followed below.
                    if !program.value.bytes().any(|b| b.is_ascii_uppercase()) {
                        return self.check_builtin_words(&program.value, args, context);
                    }
                }
            }
        }
        self.program_targets(words, context);
    }

    /// `export`, `trap`, `hash` and their like keep what they are given for
    /// later commands. A directory builtin only moves; the words after it are
    /// judged from where it lands.
    fn check_builtin_words(&mut self, name: &str, args: &[&Word], context: Context<'_>) {
        if matches!(name, "cd" | "pushd" | "popd") {
            return;
        }
        let (assignments, others): (Vec<&Word>, Vec<&Word>) = args
            .iter()
            .copied()
            .partition(|word| word.assignment_name().is_some());
        for word in assignments {
            self.check_assignment(word, context);
        }
        self.check_paths(&others, None, self.targets.len(), context);
    }

    /// Even an unsupported program can be a symlink into a writable root.
    /// Keep its original diagnostic if lookup fails, since a shell keyword
    /// need not exist on PATH.
    fn can_follow_program(&mut self, program: &Word, name: &str, context: Context<'_>) -> bool {
        let followable = check_followable(name);
        match locate_word(program, context.scan, context.cwd, true) {
            Ok(path) => self.targets.push(path),
            Err(reason) if followable.is_ok() || reason.is_proven() => self.record(reason),
            Err(_) => {}
        }
        if let Err(reason) = followable {
            self.record(reason);
            return false;
        }
        true
    }

    /// Keep checking literal arguments even if the program or its inner command
    /// cannot be followed. Only this branch's targets have their own diagnostics.
    fn program_targets(&mut self, words: &[&Word], mut context: Context<'_>) {
        if context.depth > MAX_NESTING {
            return self.record("commands are nested too deeply".into());
        }
        let Some((program, args)) = words.split_first() else {
            return self.record("no executable".into());
        };
        // A case-insensitive filesystem runs `NPX` as `npx`.
        let name = program.command_name().to_ascii_lowercase();
        let session_root = context.scan.session_cwd_root;
        if let Some(reason) = cwd_directed(&name, context.cwd, session_root, context.roots) {
            self.record(reason);
        }
        if program.value.starts_with('-') {
            let option = &program.value;
            self.record(format!("option `{option}` where a program belongs").into());
            return self.check_paths(args, None, self.targets.len(), context);
        }
        let start = self.targets.len();
        if !self.can_follow_program(program, &name, context) {
            return self.check_paths(args, None, start, context);
        }
        let inner = if name == "env" {
            self.env_command(args, context).map(Some)
        } else {
            wrapped_command(&name, args)
        };
        let family = interpreter_family(&name);
        let mut own_args = args;
        context.depth += 1;
        match (inner, family) {
            (Ok(Some(inner)), _) => {
                own_args = &args[..args.len() - inner.len()];
                self.program_targets(inner, context);
            }
            (Ok(None), Some(family)) => {
                if let Err(reason) = self.interpreter_targets(family, args, context) {
                    self.record(reason);
                }
            }
            (Ok(None), None) => {}
            (Err(reason), _) => self.record(reason),
        }
        // env_command already checked the assignments and directory options.
        if name != "env" && !runs_builtin_guard(program, args) {
            self.check_paths(own_args, family, start, context);
        }
    }

    fn check_paths(
        &mut self,
        args: &[&Word],
        family: Option<&str>,
        start: usize,
        context: Context<'_>,
    ) {
        let targets = &self.targets[start..];
        if let Err(reason) = check_argument_paths(args, family, targets, context.scan, context.cwd)
        {
            self.record(reason);
        }
    }

    /// The command `env` runs after its environment changes.
    fn env_command<'a, 'w>(
        &mut self,
        mut args: &'a [&'w Word],
        context: Context<'_>,
    ) -> Result<&'a [&'w Word], Reason> {
        while let Some((word, rest)) = args.split_first() {
            let option = word.value.as_str();
            let width = match option {
                "-i" | "--ignore-environment" | "--" => {
                    args = rest;
                    continue;
                }
                "-C" | "--chdir" => 2,
                _ if option.starts_with("-C") || option.starts_with("--chdir=") => 1,
                _ if word.assignment_name().is_some() => {
                    self.check_assignment(word, context);
                    args = rest;
                    continue;
                }
                _ => return Ok(args),
            };
            let options = args.get(..width).ok_or("env names no directory")?;
            // Find the inner program but never credit a wrapper's cd.
            self.record("`env` changes the working directory".into());
            self.check_paths(options, None, self.targets.len(), context);
            args = &args[width..];
        }
        Err("env has no executable".into())
    }

    /// The program's index after reserved words (with the name `function`
    /// takes), leading assignments and `exec`, and whether the program is looked up on PATH.
    fn program_index(&mut self, words: &[&Word], context: Context<'_>) -> (usize, bool) {
        let (mut index, mut assigned, mut exec) = (0, false, false);
        while let Some(word) = words.get(index) {
            if word.assignment_name().is_some() {
                self.check_assignment(word, context);
                assigned = true;
            } else if !word.quoted && PREFIX_WORDS.contains(&word.value.as_str()) {
                // Still reported, but the command behind it is followed. After
                // an assignment the word is a program, not the shell's own.
                if let Err(reason) = check_followable(&word.value) {
                    self.record(reason);
                }
                exec |= assigned;
                let posix = words.get(index + 1).is_some_and(|w| w.value == "-p");
                index += usize::from(word.value == "time" && posix);
                index += usize::from(names_function(words, index));
            } else {
                break;
            }
            index += 1;
        }
        if words
            .get(index)
            .is_some_and(|w| w.value == "exec" && !w.quoted)
        {
            return (index + 1, true);
        }
        (index, exec)
    }

    fn check_assignment(&mut self, word: &Word, context: Context<'_>) {
        if word.expands
            || !word.substitutions.is_empty()
            || matches!(
                word.assignment_name(),
                Some("PATH" | "HOME" | "CLAUDE_PROJECT_DIR")
            )
        {
            self.record("dynamic assignment or path environment override".into());
        }
        if let Err(reason) = check_assignment_path(word, context.scan, context.cwd) {
            self.record(reason);
        }
    }

    /// Follow the script or inline shell. Other inline languages and stdin
    /// leave the interpreter's program unknown.
    fn interpreter_targets(
        &mut self,
        family: &str,
        words: &[&Word],
        context: Context<'_>,
    ) -> Result<(), Reason> {
        let mut index = 0;
        while let Some(word) = words.get(index) {
            if runs_inline_code(family, &word.value) {
                if !is_shell(family) {
                    return Err(format!("inline {family} code cannot be checked").into());
                }
                let code = words.get(index + 1).ok_or("shell names no inline code")?;
                self.commands(&code.value, context);
                return Ok(());
            }
            if !word.value.starts_with('-') {
                let script = runtime_script(family, &words[index..])?;
                let path = locate_word(script, context.scan, context.cwd, false)?;
                self.targets.push(path);
                return Ok(());
            }
            index += interpreter_option_width(family, &word.value).ok_or_else(|| {
                format!(
                    "`{family}` option `{}` is not one this check can follow",
                    word.value
                )
            })?;
        }
        Err(format!("{family} names no script and would read its program from stdin").into())
    }
}

/// Whether the word at `at` is a `function` keyword with a name behind it.
pub(super) fn names_function(words: &[&Word], at: usize) -> bool {
    words[at].value == "function" && at + 1 < words.len()
}

/// Whether `program args` is `<absolute binary> hook run <guard>`, as loom
/// registers its guards. The three words name no file, and a bare argument
/// would otherwise resolve against the repository, so a project with a
/// top-level `hook` or `run` would be refused.
fn runs_builtin_guard(program: &Word, args: &[&Word]) -> bool {
    let [hook, run, name] = args else {
        return false;
    };
    Path::new(&program.value).is_absolute()
        && hook.value == "hook"
        && run.value == "run"
        && crate::hooks::guard::registry::find(&name.value).is_some()
}
