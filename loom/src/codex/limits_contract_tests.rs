//! Contract `codex-deadline-has-one-source`: the codex unit deadline and the
//! forwarder's Bash timeout come from `crate::codex::limits`, and the
//! forwarding script and forwarder agent file carry exactly those figures.

use regex::Regex;

use crate::codex::limits::{UNIT_DEADLINE_MS, WRAPPER_WAIT_MS};
use crate::native_worker::ids::NATIVE_DEADLINE_SECS;

fn repo_file(relative: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

fn number(text: &str) -> u64 {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits.parse().expect("a decimal figure")
}

fn check_forward_script(script: &str) {
    let timeout = Regex::new(r"--timeout-ms[ =]+(\d+)").expect("regex");
    let figures: Vec<u64> = timeout
        .captures_iter(script)
        .map(|c| number(&c[1]))
        .collect();
    assert_eq!(
        figures.len(),
        2,
        "codex-forward.sh must pass exactly two --timeout-ms arguments, found {figures:?}"
    );
    for figure in &figures {
        assert_eq!(*figure, UNIT_DEADLINE_MS, "--timeout-ms {figure} drifted");
    }
    let diagnostic = Regex::new(r"(\d[\d_,]*) ms unit deadline").expect("regex");
    for caps in diagnostic.captures_iter(script) {
        assert_eq!(
            number(&caps[1]),
            UNIT_DEADLINE_MS,
            "diagnostic {}",
            &caps[0]
        );
    }
}

/// Sentences split at a full stop followed by whitespace, a blank line, or a
/// new list item, with the line breaks inside a sentence joined.
fn sentences(markdown: &str) -> Vec<String> {
    let breaks = Regex::new(r"\.\s+|\n\s*\n|\n\s*[-*] ").expect("regex");
    breaks
        .split(markdown)
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

fn check_forwarder_agent(agent: &str) {
    let waits = Regex::new(r"waits at most `?(\d[\d_,]*)`? ms").expect("regex");
    for caps in waits.captures_iter(agent) {
        assert_eq!(
            number(&caps[1]),
            UNIT_DEADLINE_MS,
            "wait figure {}",
            &caps[0]
        );
    }
    let ticked = Regex::new(r"`(\d[\d_,]*)`").expect("regex");
    let mention = Regex::new(r"(?i)\btimeout\b").expect("regex");
    let mut matched = 0;
    for sentence in sentences(agent).iter().filter(|s| mention.is_match(s)) {
        let stripped = waits.replace_all(sentence, "");
        for caps in ticked.captures_iter(&stripped) {
            assert_eq!(
                number(&caps[1]),
                WRAPPER_WAIT_MS,
                "Bash timeout figure in {sentence:?}"
            );
            matched += 1;
        }
    }
    assert!(
        matched > 0,
        "loom-codex-forwarder.md names no Bash timeout figure"
    );
}

#[test]
fn codex_deadline_has_one_source() {
    assert_eq!(UNIT_DEADLINE_MS, NATIVE_DEADLINE_SECS * 1000);
    assert_eq!(WRAPPER_WAIT_MS, UNIT_DEADLINE_MS + 60_000);
    check_forward_script(&repo_file("loom-hooks/codex-forward.sh"));
    check_forwarder_agent(&repo_file("agents/loom-codex-forwarder.md"));
}
