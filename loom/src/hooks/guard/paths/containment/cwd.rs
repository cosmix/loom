use std::path::{Path, PathBuf};

use crate::hooks::guard::context::Context;
use crate::parser::shell_lex::{Command, Parsed, Terminator};

use super::normalize::physical_directory;
use super::scratch::expansion_allowed;
use super::Resolver;

pub(crate) struct Tracked {
    pub dirs: Vec<Option<PathBuf>>,
    pub scratch_expand: bool,
}

impl Tracked {
    pub(crate) fn dir(&self, command: usize) -> Option<&Path> {
        self.dirs.get(command)?.as_deref()
    }
}

pub(crate) fn track(ctx: &Context<'_>, parsed: &Parsed) -> Tracked {
    let scratch_expand = expansion_allowed(parsed);
    let resolver = Resolver::new(ctx, scratch_expand);
    let tainted = parsed.commands.iter().any(|command| command.depth > 0);
    let mut dirs = Vec::with_capacity(parsed.commands.len());
    let mut cwd = start_dir(ctx);
    let mut dead = false;
    let mut prev = None;
    let mut unverified = false;
    let mut cdpath = false;

    for command in &parsed.commands {
        dirs.push(cwd.clone());
        cdpath |= command
            .words
            .iter()
            .chain(command.redirects.iter().filter_map(|r| r.target.as_ref()))
            .any(|word| word.value.contains("CDPATH"));
        if !dead && changes_directory(command) {
            cwd = if tainted || cdpath {
                None
            } else {
                let base = cwd.as_deref().unwrap_or(Path::new(""));
                cd_target(&resolver, base, command, prev)
            };
            dead = cwd.is_none();
            if let Some(target) = &cwd {
                unverified |= prev == Some(Terminator::And)
                    || (command.terminator == Terminator::And && !target.is_dir());
            }
        }
        if unverified && (command.terminator != Terminator::And || !command.redirects.is_empty()) {
            cwd = None;
            dead = true;
        }
        prev = Some(command.terminator);
    }
    Tracked {
        dirs,
        scratch_expand,
    }
}

fn start_dir(ctx: &Context<'_>) -> Option<PathBuf> {
    if let Some(start) = ctx.cwd().map(Path::new).filter(|path| path.is_absolute()) {
        match physical_directory(start) {
            Ok(Some(physical)) => return Some(physical),
            Ok(None) => {}
            Err(_) => return None,
        }
    }
    ctx.process_dir().map(Path::to_path_buf)
}

fn changes_directory(command: &Command) -> bool {
    command
        .words
        .iter()
        .any(|word| matches!(word.value.as_str(), "cd" | "pushd" | "popd"))
        || command
            .words
            .first()
            .is_some_and(|word| matches!(word.value.as_str(), "eval" | "source" | "."))
}

fn cd_target(
    resolver: &Resolver<'_>,
    base: &Path,
    command: &Command,
    prev: Option<Terminator>,
) -> Option<PathBuf> {
    let [cd, target] = command.words.as_slice() else {
        return None;
    };
    if cd.value != "cd"
        || !target.is_plain()
        || !target.substitutions.is_empty()
        || target.value.starts_with('-')
        || !command.redirects.is_empty()
        || !matches!(
            prev,
            None | Some(Terminator::Semi | Terminator::Newline | Terminator::And)
        )
    {
        return None;
    }
    let target = resolver.normalize_word(base, &target.value)?;
    match command.terminator {
        Terminator::And | Terminator::End => Some(target),
        Terminator::Semi | Terminator::Newline if target.is_dir() => Some(target),
        _ => None,
    }
}
