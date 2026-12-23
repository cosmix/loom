//! Contracts for the agy lane's stage-signal section: it appears only when the
//! stage lists agy, carries the native-unit doctrine when the lane is native,
//! states how the daemon places units when unavailable, and leaves the Codex
//! section byte-identical for every lane list and state.

use sha2::{Digest, Sha256};

use super::format::format_signal_content;
use super::tests::{create_test_session, create_test_stage, create_test_worktree};
use super::types::EmbeddedContext;
use crate::agy::AgyLane;
use crate::codex::CodexLane;
use crate::models::stage::{Implementer, Implementers};

const AGY_HEADING: &str = "## Agy Implementers";
const CODEX_HEADING: &str = "## Codex Implementers";

fn signal(lanes: &[Implementer], codex_lane: CodexLane, agy_lane: AgyLane) -> String {
    let implementers = Implementers::new(lanes.to_vec());
    let mut stage = create_test_stage();
    stage.implementers = implementers.clone();
    let context = EmbeddedContext {
        implementers,
        codex_lane,
        agy_lane,
        ..EmbeddedContext::default()
    };
    format_signal_content(
        &create_test_session(),
        &stage,
        &create_test_worktree(),
        &[],
        None,
        None,
        &context,
    )
}

/// The signal text after the agy heading; panics when the heading is missing.
fn after_agy_heading(signal: &str) -> &str {
    let at = signal
        .find(AGY_HEADING)
        .unwrap_or_else(|| panic!("signal has no {AGY_HEADING:?} section:\n{signal}"));
    &signal[at + AGY_HEADING.len()..]
}

/// From the Codex heading to the next `\n## `, exclusive.
fn codex_section(signal: &str) -> &str {
    let at = signal
        .find(CODEX_HEADING)
        .unwrap_or_else(|| panic!("signal has no {CODEX_HEADING:?} section:\n{signal}"));
    let rest = &signal[at..];
    let end = rest[1..].find("\n## ").map_or(rest.len(), |i| i + 1);
    &rest[..end]
}

fn unavailable_codex() -> CodexLane {
    CodexLane::Unavailable("codex CLI not found".into())
}

#[test]
fn agy_stage_gets_agy_launch_doctrine() {
    use Implementer::{Agy, Claude};
    let text = signal(&[Agy, Claude], unavailable_codex(), AgyLane::Native);
    for needle in [
        AGY_HEADING,
        "THE DAEMON STARTS EVERY AGY UNIT",
        "--worker agy:<unit-id>",
    ] {
        assert!(text.contains(needle), "signal lacks {needle:?}:\n{text}");
    }
    for needle in [
        "WAIT with ONE",
        "--provider agy --unit-id",
        CODEX_HEADING,
        "codex:codex-rescue",
    ] {
        assert!(!text.contains(needle), "signal holds {needle:?}:\n{text}");
    }
}

#[test]
fn both_native_lanes_render_each_section_once() {
    use Implementer::{Agy, Claude, Codex};
    let text = signal(&[Codex, Agy, Claude], CodexLane::Native, AgyLane::Native);
    assert_eq!(text.matches(CODEX_HEADING).count(), 1, "{text}");
    assert_eq!(text.matches(AGY_HEADING).count(), 1, "{text}");
    assert!(!text.contains("WAIT with ONE"), "{text}");
}

#[test]
fn agy_unavailable_names_who_places_the_unit() {
    use Implementer::{Agy, Claude};
    let reason = "agy is not signed in for loom; run loom agy login";
    let text = signal(
        &[Agy, Claude],
        CodexLane::Native,
        AgyLane::Unavailable(reason.into()),
    );
    let agy = after_agy_heading(&text);
    for needle in [
        "UNAVAILABLE",
        &format!("Reason: {reason}"),
        "another licensed provider",
    ] {
        assert!(agy.contains(needle), "agy section lacks {needle:?}:\n{agy}");
    }
    for needle in [
        "loom subagents start",
        "gpt-6.1-terra",
        "loom-software-engineer",
    ] {
        assert!(!text.contains(needle), "signal holds {needle:?}:\n{text}");
    }
}

#[test]
fn agy_section_follows_the_list() {
    use Implementer::{Claude, Codex};
    for lanes in [vec![Codex, Claude], vec![Claude]] {
        let text = signal(&lanes, CodexLane::Native, AgyLane::Native);
        assert!(
            !text.contains(AGY_HEADING),
            "{lanes:?} without agy still renders the agy section:\n{text}"
        );
    }
}

/// SHA-256 of the Codex section rendered per lane list:
/// (codex_lane Native, codex_lane Unavailable).
const BASE_DIGESTS: [(&[Implementer], &str, &str); 5] = {
    use Implementer::{Agy, Claude, Codex};
    const UNAVAILABLE: &str = "af871bbba8d029122066da360b4523fd7f8c3689dfed3b8978fb9b939085893f";
    [
        (
            &[Codex],
            "ee9bafb9f6274ea0cad2eeec5e9b838cc292b4d9bc5e2cc36962c821efa83df8",
            UNAVAILABLE,
        ),
        (
            &[Codex, Claude],
            "e3c97014f319dd9704d54ec3bda95f0382f55837a49b395378c3cec5e0daa603",
            UNAVAILABLE,
        ),
        (
            &[Claude, Codex],
            "196d29e1a94228c32156cd0f5e821bb5ddb596cec274b967d06914724475af36",
            UNAVAILABLE,
        ),
        (
            &[Codex, Agy],
            "160e03be24b7b8b4b3da26436d657a91bd83eb8acaf2b8fbf9853eb91d41665a",
            UNAVAILABLE,
        ),
        (
            &[Agy, Codex, Claude],
            "0bd7bcc5b46d550a4944ab6badb564299c9d1aef2db98cf5b310515142dc0768",
            UNAVAILABLE,
        ),
    ]
};

#[test]
fn codex_section_unchanged_for_every_list() {
    let unqualified = || CodexLane::Unavailable("native worker boundary is unqualified".into());
    for (lanes, native, unavailable) in BASE_DIGESTS {
        for (codex_lane, expected) in [(CodexLane::Native, native), (unqualified(), unavailable)] {
            let text = signal(lanes, codex_lane.clone(), AgyLane::Native);
            let section = codex_section(&text);
            let digest = hex::encode(Sha256::digest(section.as_bytes()));
            assert_eq!(
                digest, expected,
                "Codex section changed for {lanes:?} with {codex_lane:?}:\n{section}"
            );
        }
    }
}
