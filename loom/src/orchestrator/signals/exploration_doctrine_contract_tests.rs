//! Frozen contract: Codex may take bounded exploration; open-ended work stays with Claude.
//!
//! The test checks the plan-writer SKILL.md and its `codex-implementers.md` reference,
//! normalizing whitespace and case and stripping `> ` quote prefixes.
//!
//! Every surface must license bounded exploration ("bounded explor…", tied to "owned" files or
//! files "it owns") and keep open-ended exploration and debugging with Claude. The reference
//! reserves unknown-cause debugging, failing-test convergence (or iteration on failing tests),
//! verification, review and planning. The reference also names the "navigation kit".
//! No surface may keep the old blanket reservation or hand debugging to Codex.

use super::test_prose::PLAN_WRITER_SKILL;

const CODEX_REFERENCE: &str =
    include_str!("../../../../skills/loom-plan-writer/references/codex-implementers.md");

/// Collapse whitespace, drop markdown quote markers and lowercase.
fn normalize(text: &str) -> String {
    let unquoted: Vec<&str> = text
        .lines()
        .map(|line| line.trim_start().trim_start_matches("> "))
        .collect();
    unquoted
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn assert_has(name: &str, text: &str, phrase: &str) {
    assert!(
        text.contains(phrase),
        "surface {name} lacks {phrase:?}: {text}"
    );
}

fn assert_lacks(name: &str, text: &str, phrase: &str) {
    assert!(
        !text.contains(phrase),
        "surface {name} still carries {phrase:?}"
    );
}

/// Claude's full reserved list, required on the surfaces that enumerate reserved work.
fn assert_full_reservation(name: &str, text: &str) {
    for phrase in [
        "unknown-cause debugging",
        "verification",
        "review",
        "planning",
    ] {
        assert_has(name, text, phrase);
    }
    assert!(
        text.contains("failing-test convergence") || text.contains("failing tests"),
        "surface {name} does not reserve failing-test convergence for Claude: {text}"
    );
}

/// Wording that sends all exploration (or debugging) to one lane.
const OLD_WORDING: [&str; 7] = [
    "planning, exploration, debugging and iteration on failing tests",
    "claude fits exploration,",
    "exploration, fixture-backed test convergence, ui design, and debugging license claude",
    "always does verification, review, planning, exploration, debugging",
    "codex may take debugging",
    "codex takes debugging",
    "codex may take unknown-cause debugging",
];

#[test]
fn codex_may_take_bounded_exploration_and_debugging_stays_with_claude() {
    // (name, text, requires the full reservation and navigation kit)
    let surfaces = [
        ("plan-writer SKILL.md", PLAN_WRITER_SKILL, false),
        ("codex-implementers.md", CODEX_REFERENCE, true),
    ];
    for (name, raw, full) in surfaces {
        let text = normalize(raw);
        assert_has(name, &text, "bounded explor");
        assert!(
            text.contains("owned") || text.contains("it owns"),
            "surface {name} does not tie bounded exploration to owned files: {text}"
        );
        assert_has(name, &text, "open-ended exploration");
        assert_has(name, &text, "debugging");
        if full {
            assert_full_reservation(name, &text);
            assert_has(name, &text, "navigation kit");
        }
        for old in OLD_WORDING {
            assert_lacks(name, &text, old);
        }
    }
}
