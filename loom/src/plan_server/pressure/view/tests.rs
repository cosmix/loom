//! A finished Claude step's closing reply, as the run view carries it.

use super::{closing_reply, REPLY_BYTES, REPLY_CUT};
use crate::plan_session::model::{Item, Turn};
use crate::tokens::TokenUsage;

fn text(markdown: &str) -> Item {
    Item::Text {
        id: "a".into(),
        markdown: markdown.into(),
    }
}

fn turn(items: Vec<Item>) -> Turn {
    Turn {
        id: "t".into(),
        started_at: String::new(),
        duration_ms: Some(1),
        open: false,
        tokens: TokenUsage::default(),
        items,
        changed_files: Vec::new(),
        summaries_rebuilding: Vec::new(),
    }
}

#[test]
fn the_reply_is_the_last_text_that_says_anything() {
    let turns = [
        turn(vec![text("Reading the plan."), text("Five findings.")]),
        turn(vec![
            text("  All five are in the plan now.\n"),
            Item::Thinking {
                id: "th".into(),
                duration_ms: None,
            },
            text("  \n"),
        ]),
    ];
    assert_eq!(
        closing_reply(&turns).as_deref(),
        Some("All five are in the plan now.")
    );
}

#[test]
fn a_session_that_wrote_no_text_has_no_reply() {
    assert_eq!(closing_reply(&[]), None);
    assert_eq!(closing_reply(&[turn(vec![text(" \n")])]), None);
}

#[test]
fn a_reply_at_the_bound_is_kept_whole() {
    let whole = "a".repeat(REPLY_BYTES);
    assert_eq!(closing_reply(&[turn(vec![text(&whole)])]), Some(whole));
}

#[test]
fn a_long_reply_is_cut_on_a_character_boundary_within_the_bound() {
    // Two-byte characters with the bound falling inside one of them.
    let long = format!("a{}", "é".repeat(REPLY_BYTES));
    let reply = closing_reply(&[turn(vec![text(&long)])]).unwrap();
    assert!(reply.len() <= REPLY_BYTES, "{} bytes", reply.len());
    assert!(reply.len() > REPLY_BYTES - 8, "{} bytes", reply.len());
    assert!(reply.ends_with(REPLY_CUT));
    assert!(long.starts_with(reply.trim_end_matches(REPLY_CUT)));
}
