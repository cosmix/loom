//! Classify room messages with the hosted role and chat input rules.

use std::ops::Range;

use crate::context::untrusted::is_combining_mark;
use crate::plan_server::hosted::access::{permits, Action, FeatureRole};
use crate::plan_session::input::{sanitize, slash_line};

const CLAUDE: &str = "@claude";
const EDITORS_ONLY: &str = "Only editors and owners can address Claude.";

#[derive(Debug, PartialEq, Eq)]
pub enum Addressing {
    ToClaude,
    ToPeople { note: Option<String> },
}

/// `opens_with_claude` marks a chat opening that addresses Claude by design (an offer);
/// every other message addresses Claude only through `@claude` or a slash command.
pub fn classify(text: &str, opens_with_claude: bool, role: FeatureRole) -> Addressing {
    let directed = opens_with_claude
        || claude_mentions(text).next().is_some()
        || slash_line(&sanitize(text)).is_some();
    if directed && permits(role, Action::AddressClaude, false) {
        return Addressing::ToClaude;
    }
    Addressing::ToPeople {
        note: directed.then(|| EDITORS_ONLY.to_owned()),
    }
}

pub(super) fn claude_mentions(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    text.match_indices('@').filter_map(|(start, _)| {
        let end = start + CLAUDE.len();
        let candidate = text.get(start..end)?;
        let before = text[..start].chars().next_back();
        (candidate.eq_ignore_ascii_case(CLAUDE)
            && !before.is_some_and(|c| mention_char(c) || is_combining_mark(c))
            && !continues(&text[end..]))
        .then_some(start..end)
    })
}

fn mention_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '@')
}

/// Whether the text after `@claude` makes it a longer name: a word character, a combining
/// mark (`@claude` + U+0301 is another name), or a dot joining another word (`@claude.com`).
/// A sentence's closing dot (`@claude.`, `@claude. Next`) ends the mention.
fn continues(rest: &str) -> bool {
    let mut chars = rest.chars();
    match chars.next() {
        Some('.') => chars
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_'),
        Some(c) => mention_char(c) || is_combining_mark(c),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addresses(text: &str) -> bool {
        claude_mentions(text).next().is_some()
    }

    #[test]
    fn test_claude_mentions_end_at_sentence_punctuation() {
        for text in [
            "@claude",
            "hi @claude.",
            "@claude. Next",
            "@Claude, look",
            "(@claude)",
        ] {
            assert!(addresses(text), "{text}");
        }
    }

    #[test]
    fn test_claude_mentions_exclude_longer_names() {
        for text in [
            "mail @claude.com",
            "@claude.team ping",
            "@claude\u{301}",
            "@claudette",
            "@claude_bot",
            "me@claude",
            "e\u{301}@claude",
        ] {
            assert!(!addresses(text), "{text}");
        }
    }
}
