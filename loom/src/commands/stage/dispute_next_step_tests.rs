use std::path::Path;

use super::{next_step, queued_report, relayed_next_step};

#[test]
fn next_step_sends_the_session_to_the_verdict_wait() {
    let text = next_step("s1", "with the verdict applied");

    for needle in [
        "loom stage verdict s1 --wait 540",
        "in the foreground",
        "timeout longer than 540 s",
        "pending",
        "with the verdict applied",
    ] {
        assert!(text.contains(needle), "missing `{needle}` in: {text}");
    }
    assert!(!text.contains("turn is over"), "{text}");
    assert!(!text.contains("this session may end now"), "{text}");
}

/// A relayed or queued filing is not applied yet, so each says how to see it applied first.
#[test]
fn an_unapplied_filing_is_confirmed_before_the_verdict_wait() {
    let successor = "with the verdict applied";
    let relayed = relayed_next_step("s1", successor, "abc123");
    let queued = queued_report("s1", successor, Path::new("spool.jsonl"));

    for (text, confirm) in [
        (relayed, "loom request status abc123 --wait 90"),
        (queued, "Run `loom status` until"),
    ] {
        let confirmed = text.find(confirm).expect(confirm);
        let wait = text
            .find("loom stage verdict s1 --wait 540")
            .expect("names the verdict wait");
        assert!(confirmed < wait, "{text}");
        assert!(text.contains("Do not end your turn"), "{text}");
        assert!(!text.contains("is now in NeedsAdjudication"), "{text}");
    }
}
