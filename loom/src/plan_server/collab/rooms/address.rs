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

/// What the room says about a message before its words are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// A chat opening that addresses Claude by design (an offer).
    Offer,
    /// The sender is in conversation with Claude here (`in_conversation`).
    WithClaude,
    AmongPeople,
}

/// Who a room's messages can be for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    /// A hosted room: people talk to each other and to Claude.
    People,
    /// A solo planner has one author, so every message is for Claude.
    ClaudeOnly,
}

/// `@claude`, a slash command and an offer opening address Claude outright; a commenter or
/// viewer who does so is told why Claude stays silent. An untagged message reaches Claude
/// when the sender is in conversation with Claude and the words name no one else.
pub fn classify(
    text: &str,
    standing: Standing,
    role: FeatureRole,
    audience: Audience,
) -> Addressing {
    if audience == Audience::ClaudeOnly {
        return Addressing::ToClaude;
    }
    let directed = standing == Standing::Offer
        || claude_mentions(text).next().is_some()
        || slash_line(&sanitize(text)).is_some();
    let continues = standing == Standing::WithClaude && !names_someone(text);
    if (directed || continues) && permits(role, Action::AddressClaude, false) {
        return Addressing::ToClaude;
    }
    Addressing::ToPeople {
        note: directed.then(|| EDITORS_ONLY.to_owned()),
    }
}

/// Whether `sender`'s next untagged message continues a conversation with Claude. `said` is
/// the chat's standing messages in order, each as its author and whether it addressed Claude.
/// True while nobody else has written in the chat, and right after the sender's own message
/// to Claude. Talk between people is never read as a request: the sender names Claude again
/// once someone else has spoken.
pub fn in_conversation<'a, P: PartialEq + 'a>(
    said: impl Iterator<Item = (&'a P, bool)> + Clone,
    sender: &P,
) -> bool {
    said.clone().all(|(author, _)| author == sender)
        || said
            .last()
            .is_some_and(|(author, to_claude)| to_claude && author == sender)
}

/// Whether the text has an `@name` that is not `@claude`: a message that calls a person in
/// is talk between people.
fn names_someone(text: &str) -> bool {
    let claude: Vec<usize> = claude_mentions(text).map(|m| m.start).collect();
    text.match_indices('@').any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + 1..].chars().next();
        !claude.contains(&start)
            && !before.is_some_and(|c| mention_char(c) || is_combining_mark(c))
            && after.is_some_and(char::is_alphanumeric)
    })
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
    fn test_untagged_message_reaches_claude_only_in_conversation() {
        use FeatureRole::{Commenter, Editor};
        let to = |text, standing, role| {
            classify(text, standing, role, Audience::People) == Addressing::ToClaude
        };
        assert!(to("what is left to do?", Standing::WithClaude, Editor));
        assert!(to("write to me@example.com", Standing::WithClaude, Editor));
        assert!(!to("what is left to do?", Standing::AmongPeople, Editor));
        for text in ["@dana what is left?", "ask @claudette", "hi @Sam"] {
            assert!(!to(text, Standing::WithClaude, Editor), "{text}");
        }
        assert!(to("@dana and @claude, look", Standing::AmongPeople, Editor));
        assert_eq!(
            classify(
                "what is left to do?",
                Standing::WithClaude,
                Commenter,
                Audience::People
            ),
            Addressing::ToPeople { note: None }
        );
    }

    #[test]
    fn test_conversation_holds_alone_or_right_after_own_request() {
        let (ada, bo) = ("ada", "bo");
        let with = |said: &[(&'static str, bool)], sender| {
            in_conversation(said.iter().map(|(who, to)| (who, *to)), &sender)
        };
        assert!(with(&[], ada));
        assert!(with(&[(ada, false), (ada, true)], ada));
        assert!(with(&[(ada, false)], ada));
        assert!(with(&[(bo, false), (ada, true)], ada));
        assert!(!with(&[(ada, true)], bo));
        assert!(!with(&[(ada, true), (bo, false)], ada));
        assert!(!with(&[(bo, false), (ada, false)], ada));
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
