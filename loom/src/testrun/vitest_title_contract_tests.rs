//! Contract (D3): the vitest single-test filter for a test written with
//! spaces selects the full title whether vitest joins its parts with ` > `
//! or with a space, and nothing longer.

use regex::Regex;
use tempfile::TempDir;

use crate::testrun::registry;

/// The `-t` pattern of `command`: the text between ` -t '` and the closing quote.
fn title_pattern(command: &str) -> &str {
    let start = command
        .find(" -t '")
        .unwrap_or_else(|| panic!("no -t filter in `{command}`"))
        + " -t '".len();
    let rest = &command[start..];
    let end = rest
        .find('\'')
        .unwrap_or_else(|| panic!("unterminated -t filter in `{command}`"));
    &rest[..end]
}

#[test]
fn a_test_written_with_spaces_selects_both_title_joins() {
    let adapter = registry::by_name("vitest").expect("the vitest adapter is registered");
    let dir = TempDir::new().unwrap();
    let command = adapter.single_test_command(
        "src/a.test.ts",
        "ChatPanel rooms shows the queue",
        dir.path(),
    );

    let pattern = title_pattern(&command);
    let regex = Regex::new(pattern).unwrap_or_else(|error| panic!("`{pattern}`: {error}"));

    for title in [
        "ChatPanel > rooms > shows the queue",
        "ChatPanel rooms shows the queue",
    ] {
        assert!(regex.is_match(title), "`{pattern}` misses `{title}`");
    }
    for title in [
        "ChatPanel rooms shows the queue twice",
        "xChatPanel rooms shows the queue",
        "ChatPanel > rooms",
    ] {
        assert!(!regex.is_match(title), "`{pattern}` selects `{title}`");
    }
}
