//! Classify room messages with the hosted role and chat input rules.

use std::ops::Range;

use crate::plan_server::hosted::access::{permits, Action, FeatureRole};
use crate::plan_session::input::{sanitize, slash_line};

const CLAUDE: &str = "@claude";
const EDITORS_ONLY: &str = "Only editors and owners can address Claude.";

#[derive(Debug, PartialEq, Eq)]
pub enum Addressing {
    ToClaude,
    ToPeople { note: Option<String> },
}

pub fn classify(text: &str, to_claude: bool, role: FeatureRole) -> Addressing {
    let directed = to_claude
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
        let after = text[end..].chars().next();
        (candidate.eq_ignore_ascii_case(CLAUDE)
            && !before.is_some_and(mention_char)
            && !after.is_some_and(mention_char))
        .then_some(start..end)
    })
}

fn mention_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '@')
}
