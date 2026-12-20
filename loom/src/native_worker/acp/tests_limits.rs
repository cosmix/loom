//! Text bounds: no buffer keeps more than `MAX_ACP_TEXT_BYTES`.

use super::test_support::*;
use super::*;
use crate::native_worker::machine::HANDOFF_REPORT_HEADER;

const MARKER: &str = "[report truncated: loom kept the first 1048576 bytes]";

/// Feeds twelve 512 KiB chunks (6 MiB) and checks the cap after each one.
fn feed_big_chunks(machine: &mut AcpMachine, count: usize) {
    let piece = "a".repeat(512 * 1024);
    for _ in 0..count {
        machine.step(chunk(&piece));
        assert!(machine.retained_text_bytes() <= MAX_ACP_TEXT_BYTES);
    }
}

#[test]
fn many_legal_chunks_beyond_the_cap_keep_a_bounded_report() {
    let (mut machine, _) = running();
    feed_big_chunks(&mut machine, 12);
    assert_eq!(machine.retained_text_bytes(), MAX_ACP_TEXT_BYTES);
    let actions = machine.step(ok(TASK_PROMPT, end_turn()));
    let (text, complete) = report(&actions).expect("a stored report");
    assert!(!complete);
    assert!(text.len() <= MAX_ACP_TEXT_BYTES + MARKER.len() + 2);
    assert!(text.ends_with(&format!("\n\n{MARKER}")));
    assert_eq!(
        teardown(&actions),
        Some((
            Outcome::Succeeded,
            "turn completed (report truncated)".into()
        ))
    );
}

#[test]
fn a_short_final_message_after_a_huge_preamble_is_complete() {
    let (mut machine, _) = running();
    feed_big_chunks(&mut machine, 6);
    machine.step(tool_call("call_1"));
    machine.step(chunk("Final."));
    let actions = machine.step(ok(TASK_PROMPT, end_turn()));
    assert_eq!(report(&actions), Some(("Final.".into(), true)));
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Succeeded, "turn completed".into()))
    );
}

#[test]
fn hand_off_report_over_the_cap_is_truncated_and_incomplete() {
    let (mut machine, _) = running();
    machine.step(Input::Deadline);
    machine.step(ok(TASK_PROMPT, stopped("cancelled")));
    feed_big_chunks(&mut machine, 12);
    let actions = machine.step(ok(5, end_turn()));
    let (text, complete) = report(&actions).expect("a stored report");
    assert!(!complete);
    assert!(text.starts_with(&format!("{HANDOFF_REPORT_HEADER}\n\naaa")));
    assert!(text.ends_with(MARKER));
    assert!(text.len() <= HANDOFF_REPORT_HEADER.len() + 2 + MAX_ACP_TEXT_BYTES + MARKER.len() + 2);
    assert_eq!(teardown(&actions).unwrap().0, Outcome::TimedOut);
}

#[test]
fn a_multibyte_chunk_is_cut_at_a_char_boundary() {
    let (mut machine, _) = running();
    machine.step(chunk(&"a".repeat(MAX_ACP_TEXT_BYTES - 1)));
    machine.step(chunk("é and more"));
    assert_eq!(machine.retained_text_bytes(), MAX_ACP_TEXT_BYTES - 1);
    let actions = machine.step(ok(TASK_PROMPT, end_turn()));
    let (text, complete) = report(&actions).unwrap();
    assert!(!complete);
    assert!(text.ends_with(MARKER));
}
