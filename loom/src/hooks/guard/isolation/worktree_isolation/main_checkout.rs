use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::hooks::guard::paths::containment::Resolver;
use crate::parser::shell_lex::{Parsed, Word};

use super::tokens;

static ASSIGNMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([a-zA-Z_][a-zA-Z0-9_]*|--[^/=]+)=").unwrap());
static SHORT_OPTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-[A-Za-z](/|~/)").unwrap());

pub(super) fn target(parsed: &Parsed, resolver: &Resolver<'_>) -> Option<PathBuf> {
    tokens(parsed)
        .filter_map(|(_, word)| path_part(word))
        .filter_map(|part| resolver.normalize_word(Path::new("/"), part))
        .find(|path| resolver.path_in_main_checkout(path))
}

fn path_part(word: &Word) -> Option<&str> {
    let mut value = word.value.as_str();
    if word.is_plain() {
        if let Some(prefix) = ASSIGNMENT.find(value) {
            value = &value[prefix.end()..];
        }
        if SHORT_OPTION.is_match(value) {
            value = &value[2..];
        }
    } else {
        if !value.starts_with('/') {
            return None;
        }
        value = value
            .split([' ', '\t', '\n', '\r', '\x0b', '\x0c'])
            .next()?;
    }
    (value.starts_with('/') || value.starts_with("~/")).then_some(value)
}
