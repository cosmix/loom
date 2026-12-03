use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::hooks::guard::paths::containment::{Resolver, Tracked};
use crate::parser::shell_lex::{Parsed, Word};

use super::policy::Policy;
use super::{allowed_target, starts_with_match, tokens};

static GLOB_BEFORE_PARENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[*?\[{\x5c][^/]*/(.*/)?\.\.(/|$)").unwrap());

pub(super) fn check<'a>(
    parsed: &'a Parsed,
    tracked: &Tracked,
    resolver: &Resolver<'_>,
    policy: &Policy,
) -> Result<Vec<&'a str>, String> {
    let mut warnings = Vec::new();
    for (index, word) in tokens(parsed) {
        let value = word.value.as_str();
        let part = path_part(value);
        let pair = is_parent_pair(policy, word);
        if !(pair || word.is_plain() && policy.parent_component.is_match(part)) {
            continue;
        }

        let dir = tracked.dir(index);
        if dir.is_none() && !part.starts_with(['/', '~', '$']) {
            if pair {
                warnings.push(value);
            }
            continue;
        }

        let glob_part = part.strip_prefix("${LOOM_SCRATCH_DIR}").unwrap_or(part);
        let resolved = (!GLOB_BEFORE_PARENT.is_match(glob_part) && word.substitutions.is_empty())
            .then(|| resolver.normalize_path(dir.unwrap_or(Path::new("")), part))
            .flatten();
        match resolved {
            Some(path) if !allowed_target(resolver.path_class(&path)) => {
                return Err(format!("{} (from {value})", path.display()));
            }
            None if pair => return Err(format!("{value} (which cannot be resolved)")),
            _ => {}
        }
    }
    Ok(warnings)
}

fn is_parent_pair(policy: &Policy, word: &Word) -> bool {
    if word.is_plain() {
        policy.parent_pair.is_match(&word.value)
    } else {
        starts_with_match(&policy.parent_pair, &word.value)
    }
}

fn path_part(value: &str) -> &str {
    value
        .split_once('=')
        .filter(|(prefix, _)| !prefix.contains('/'))
        .map_or(value, |(_, part)| part)
}
