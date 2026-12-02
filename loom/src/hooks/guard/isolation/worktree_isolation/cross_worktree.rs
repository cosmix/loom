use regex::Regex;

use crate::hooks::guard::paths::containment::{Resolver, Tracked};
use crate::parser::shell_lex::Parsed;

use super::policy::{Policy, PolicyError};
use super::{allowed_target, starts_with_match, tokens};

pub(super) fn crosses(
    parsed: &Parsed,
    tracked: &Tracked,
    resolver: &Resolver<'_>,
    policy: &Policy,
    stage: &str,
) -> Result<bool, PolicyError> {
    let marker = &policy.worktree_marker;
    let own = Regex::new(&format!(r"(?:{marker}){}(?:/|$)", regex::escape(stage)))
        .map_err(|_| PolicyError::InvalidPattern)?;

    Ok(tokens(parsed).any(|(index, word)| {
        let value = &word.value;
        let mentions_worktree = if word.is_plain() {
            marker.is_match(value)
        } else {
            starts_with_match(marker, value)
        };
        if !mentions_worktree || own.is_match(value) {
            return false;
        }

        let allowed_absolute = value.starts_with('/')
            && word.substitutions.is_empty()
            && tracked
                .dir(index)
                .and_then(|dir| resolver.normalize_word(dir, value))
                .is_some_and(|path| allowed_target(resolver.path_class(&path)));
        !allowed_absolute
    }))
}
