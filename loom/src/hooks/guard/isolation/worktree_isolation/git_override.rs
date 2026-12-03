use std::path::{Path, PathBuf};

use crate::hooks::guard::paths::containment::{Resolver, Tracked};
use crate::parser::shell_lex::{Parsed, Word};

use super::allowed_target;
use super::policy::{Policy, TokenMode};

const VALUE_OPTIONS: &[&str] = &[
    "-c",
    "--namespace",
    "--config-env",
    "--attr-source",
    "--super-prefix",
];

pub(super) fn retargets(
    parsed: &Parsed,
    tracked: &Tracked,
    resolver: &Resolver<'_>,
    policy: &Policy,
) -> bool {
    parsed.commands.iter().enumerate().any(|(index, command)| {
        command.invokes("git")
            && git_targets(command.args(), policy)
                .and_then(|targets| targets.check(tracked.dir(index), resolver))
                .is_none()
    }) || parsed.has_plain_word(|word| {
        word.split_once('=')
            .is_some_and(|(name, _)| policy.git_env.iter().any(|item| item == name))
    }) || parsed.commands.iter().any(|command| {
        policy
            .opaque_commands
            .iter()
            .any(|name| command.invokes(name))
    })
}

type Target<'a> = (&'a Word, &'a str);

#[derive(Default)]
struct Targets<'a> {
    chdirs: Vec<Target<'a>>,
    paths: Vec<Target<'a>>,
}

impl Targets<'_> {
    fn check(&self, dir: Option<&Path>, resolver: &Resolver<'_>) -> Option<()> {
        if self.chdirs.is_empty() && self.paths.is_empty() {
            return Some(());
        }
        let mut current = dir?.to_path_buf();
        for &target in &self.chdirs {
            current = resolve(resolver, &current, target)?;
        }
        for &target in &self.paths {
            resolve(resolver, &current, target)?;
        }
        Some(())
    }
}

fn resolve(resolver: &Resolver<'_>, base: &Path, (word, value): Target<'_>) -> Option<PathBuf> {
    // The parser omits substitution bodies from the value. Their output can
    // change the directory even if the remaining text resolves inside it.
    if !word.substitutions.is_empty() {
        return None;
    }
    let path = resolver.normalize_word(base, value)?;
    allowed_target(resolver.path_class(&path)).then_some(path)
}

fn git_targets<'a>(args: &'a [Word], policy: &Policy) -> Option<Targets<'a>> {
    let mut args = args.iter();
    let mut targets = Targets::default();
    while let Some(word) = args.next().filter(|word| word.value.starts_with('-')) {
        let value = word.value.as_str();
        let matched = policy.git_options.iter().find_map(|option| {
            if value == option.flag {
                Some((option.flag.as_str(), None))
            } else if option.token == TokenMode::EqualsOrExact {
                let inline = value.strip_prefix(&option.flag)?.strip_prefix('=')?;
                Some((option.flag.as_str(), Some(inline)))
            } else {
                None
            }
        });
        let Some((flag, inline)) = matched else {
            if VALUE_OPTIONS.contains(&value) {
                args.next();
            }
            continue;
        };
        let target = match inline {
            Some(value) => (word, value),
            None => {
                let next = args.next()?;
                (next, next.value.as_str())
            }
        };
        if flag == "-C" {
            targets.chdirs.push(target);
        } else {
            targets.paths.push(target);
        }
    }
    Some(targets)
}
