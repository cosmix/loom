use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::hooks::guard::context::Context;
use crate::parser::shell_lex::{Command, Parsed, Terminator, Word};

use super::super::containment::scratch::strip_scratch_prefix;
use super::super::containment::{track, PathClass, Resolver, Tracked};
use super::command::git_options;
use super::repo::{no_repo, repo_in_scratch};

pub(crate) fn targets_scratch_only(ctx: &Context<'_>, parsed: &Parsed) -> bool {
    if !parsed.commands.iter().all(tokens_safe) {
        return false;
    }
    let tracked @ Tracked { scratch_expand, .. } = track(ctx, parsed);
    let resolver = Resolver::new(ctx, scratch_expand);
    // Initializations are only proof for commands reached through the same && chain.
    let mut inits = HashSet::new();
    let mut saw_git = false;
    for (index, command) in parsed.commands.iter().enumerate() {
        match command.program() {
            Some("git") => {
                let Some((dir, init)) = tracked
                    .dir(index)
                    .and_then(|cwd| scratch_segment(&resolver, command, cwd))
                else {
                    return false;
                };
                match repo_in_scratch(ctx, &resolver, &dir) {
                    Some(true) => {}
                    Some(false)
                        if (init || inits.contains(&dir)) && no_repo(ctx, &resolver, &dir) =>
                    {
                        if init {
                            inits.insert(dir);
                        }
                    }
                    _ => return false,
                }
                saw_git = true;
            }
            None
            | Some(
                "cd" | "mkdir" | "true" | ":" | "echo" | "printf" | "touch" | "ls" | "pwd" | "cat",
            ) => {}
            _ => return false,
        }
        if command.terminator != Terminator::And {
            inits.clear();
        }
    }
    saw_git
}

fn tokens_safe(command: &Command) -> bool {
    command
        .words
        .iter()
        .chain(command.redirects.iter().filter_map(|r| r.target.as_ref()))
        .all(|word| {
            let value = word.value.as_str();
            word.substitutions.is_empty()
                && value != "env"
                && !value.starts_with("GIT_")
                && !value.contains('`')
                && !value.split('/').any(|part| part == ".git")
                && !strip_scratch_prefix(value).unwrap_or(value).contains('$')
        })
}

fn scratch_segment(
    resolver: &Resolver<'_>,
    command: &Command,
    cwd: &Path,
) -> Option<(PathBuf, bool)> {
    let args = command.args();
    let prefix = &command.words[..command.words.len() - command.effective().len()];
    if !command.redirects.is_empty()
        || prefix.iter().any(|word| {
            word.value.starts_with('-') || matches!(word.command_name(), "sudo" | "doas" | "xargs")
        })
        || args.iter().any(|word| overrides_repo(&word.value))
        || args.iter().filter(|word| word.value == "-C").count() > 1
    {
        return None;
    }
    let (directory, args) = git_options(args)?;
    let directory = match directory {
        None | Some("") => cwd.to_path_buf(),
        Some(directory) => resolver.normalize_word(cwd, directory)?,
    };

    let (directory, init) = match args {
        [cmd, args @ ..] if cmd.value == "init" => (init_target(resolver, &directory, args)?, true),
        _ => (directory, false),
    };
    (!directory.as_os_str().as_encoded_bytes().contains(&b'\n')
        && resolver.path_class(&directory) == PathClass::Scratch)
        .then_some((directory, init))
}

fn overrides_repo(arg: &str) -> bool {
    arg == "-c"
        || [
            "--git-dir",
            "--work-tree",
            "--namespace",
            "--config-env",
            "--separate-git-dir",
        ]
        .iter()
        .any(|prefix| arg.starts_with(prefix))
}

fn init_target(resolver: &Resolver<'_>, cwd: &Path, args: &[Word]) -> Option<PathBuf> {
    let mut words = args.iter();
    let mut target = None;
    while let Some(word) = words.next() {
        match word.value.as_str() {
            "-q" | "--quiet" => {}
            "-b" | "--initial-branch" => {
                words.next()?;
            }
            option if option.starts_with("--initial-branch=") => {}
            option if option.starts_with('-') => return None,
            path if target.is_none() => target = Some(path),
            _ => return None,
        }
    }
    match target {
        None => Some(cwd.to_path_buf()),
        Some(path) => resolver.normalize_word(cwd, path),
    }
}
