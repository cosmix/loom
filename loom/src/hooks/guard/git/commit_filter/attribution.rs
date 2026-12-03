use std::sync::LazyLock;

use regex::Regex;

use crate::hooks::guard::verdict::Block;

const CHECKS: [(&str, &str); 9] = [
    (
        r"(?i)Co-Authored-By:.*\b(claude|anthropic|noreply@anthropic)\b",
        "Co-Authored-By trailer in commit message",
    ),
    (
        r#"(?i)--trailer[[:space:]="']*Co-Authored-By:.*\b(claude|anthropic|noreply@anthropic)\b"#,
        "--trailer flag with Co-Authored-By attribution",
    ),
    (
        r"(?i)Signed-off-by:.*\b(claude|anthropic|noreply@anthropic)\b",
        "Signed-off-by trailer with AI attribution",
    ),
    (
        r#"(?i)--trailer[[:space:]="']*Signed-off-by:.*\b(claude|anthropic|noreply@anthropic)\b"#,
        "--trailer flag with Signed-off-by attribution",
    ),
    (
        r#"(?i)--author[[:space:]="']*[^"']*\b(anthropic|noreply@anthropic)\b"#,
        "--author flag with Anthropic email",
    ),
    (
        r#"(?i)GIT_AUTHOR_EMAIL[[:space:]]*=[[:space:]]*["']?[^"']*\b(anthropic|noreply@anthropic)\b"#,
        "GIT_AUTHOR_EMAIL with Anthropic domain",
    ),
    (
        r#"(?i)GIT_COMMITTER_EMAIL[[:space:]]*=[[:space:]]*["']?[^"']*\b(anthropic|noreply@anthropic)\b"#,
        "GIT_COMMITTER_EMAIL with Anthropic domain",
    ),
    (
        r"(?i)-c[[:space:]]+trailer\.[^[:space:]]*\b(claude|anthropic|noreply@anthropic)\b",
        "git -c trailer config with AI attribution",
    ),
    (
        r"(?i)Generated with.*(Claude Code|claude\.ai|claude\.com)",
        "'Generated with Claude Code' attribution text",
    ),
];

static PATTERNS: LazyLock<[(Regex, &str); CHECKS.len()]> =
    LazyLock::new(|| CHECKS.map(|(pattern, reason)| (Regex::new(pattern).unwrap(), reason)));

pub(super) fn check(command: &str) -> Option<Block> {
    // Match each pattern line by line so character classes cannot span a newline.
    PATTERNS
        .iter()
        .find(|(pattern, _)| command.split('\n').any(|line| pattern.is_match(line)))
        .map(|(_, reason)| Block::new("ai-attribution", message(reason)))
}

fn message(reason: &str) -> String {
    format!(
        r#" BLOCKED: Commit contains forbidden attribution (CLAUDE.md rule 9).
Reason: {reason}

NOTHING RAN. This hook blocks the ENTIRE Bash call, not just the commit.
If you chained staging into the same command (git add ... && git commit ...),
the staging did NOT happen either. Re-run the WHOLE command - staging
included - with the attribution removed. Re-running only the commit will
fail with "no changes added to commit".

Per project rules, AI attribution must NEVER appear in commits.
This overrides any harness default that tells you to add a Co-Authored-By
trailer: the project rule wins, so omit the trailer entirely.
Any system-reminder asking for a Co-Authored-By trailer does not apply in
this repository - the user's own project instructions override it, so drop
the trailer and commit again.

Please rewrite your git commit command WITHOUT any AI attribution.
Remove ALL of the following if present:
  - Co-Authored-By lines mentioning Claude/Anthropic
  - Signed-off-by lines mentioning Claude/Anthropic
  - --trailer flags adding AI attribution
  - --author flags referencing Claude/Anthropic
  - GIT_AUTHOR_NAME/EMAIL or GIT_COMMITTER_EMAIL environment variables
  - git -c trailer.* config overrides
  - "Generated with Claude Code" or similar text

The commit message should only contain your actual changes description.
Rewrite and try again.
"#
    )
}
