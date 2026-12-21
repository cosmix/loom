//! Contracts for the agy lane's stage-signal section: it appears only when the
//! stage lists agy, carries the launch doctrine when the lane is native, shares one
//! watch with a native Codex lane, routes to Claude when the lane is unavailable,
//! and leaves the Codex section byte-identical for every lane list and state.

use sha2::{Digest, Sha256};

use super::format::format_signal_content;
use super::tests::{create_test_session, create_test_stage, create_test_worktree};
use super::types::EmbeddedContext;
use crate::agy::AgyLane;
use crate::codex::CodexLane;
use crate::models::stage::{Implementer, Implementers};

const AGY_HEADING: &str = "## Agy Implementers";
const CODEX_HEADING: &str = "## Codex Implementers";
const WAIT_BULLET: &str = "WAIT with ONE background";
const SHORT_FORM: &str = "follow every rule of the Codex Implementers section";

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
        "loom subagents start --provider agy",
        "--worker agy:<unit-id>",
        "--model gemini-helium",
        "--model gemini-4-neon --effort medium",
        WAIT_BULLET,
    ] {
        assert!(text.contains(needle), "signal lacks {needle:?}:\n{text}");
    }
    for needle in [CODEX_HEADING, "--provider codex", "codex:codex-rescue"] {
        assert!(!text.contains(needle), "signal holds {needle:?}:\n{text}");
    }
}

#[test]
fn both_native_lanes_share_one_watch() {
    use Implementer::{Agy, Claude, Codex};
    let text = signal(&[Codex, Agy, Claude], CodexLane::Native, AgyLane::Native);
    assert_eq!(text.matches(CODEX_HEADING).count(), 1, "{text}");
    assert_eq!(text.matches(AGY_HEADING).count(), 1, "{text}");
    assert_eq!(text.matches(WAIT_BULLET).count(), 1, "{text}");
    let agy = after_agy_heading(&text);
    for needle in [
        SHORT_FORM,
        "loom subagents start --provider agy",
        "--worker agy:<unit-id>",
    ] {
        assert!(agy.contains(needle), "agy section lacks {needle:?}:\n{agy}");
    }
}

#[test]
fn agy_full_doctrine_when_codex_unavailable() {
    use Implementer::{Agy, Codex};
    let text = signal(&[Codex, Agy], unavailable_codex(), AgyLane::Native);
    let agy = after_agy_heading(&text);
    assert!(
        agy.contains(WAIT_BULLET),
        "agy section lacks the wait:\n{agy}"
    );
    assert!(agy.contains("--worker agy:<unit-id>"), "{agy}");
    assert!(
        !agy.contains(SHORT_FORM),
        "agy section points at unavailable Codex rules:\n{agy}"
    );
}

#[test]
fn agy_unavailable_routes_to_claude() {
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
        "loom-software-engineer",
        "loom-software-developer",
    ] {
        assert!(agy.contains(needle), "agy section lacks {needle:?}:\n{agy}");
    }
    for needle in ["loom subagents start", "gpt-6.1-terra"] {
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

#[test]
fn agy_intro_names_no_default_lane() {
    use Implementer::{Agy, Claude};
    let text = signal(&[Agy, Claude], unavailable_codex(), AgyLane::Native);
    let agy = after_agy_heading(&text);
    for needle in ["PER SUBAGENT", "no lane is first or default"] {
        assert!(agy.contains(needle), "agy section lacks {needle:?}:\n{agy}");
    }
}

/// SHA-256 of the Codex section rendered at the stage base, per lane list:
/// (codex_lane Native, codex_lane Unavailable).
const BASE_DIGESTS: [(&[Implementer], &str, &str); 5] = {
    use Implementer::{Agy, Claude, Codex};
    const UNAVAILABLE: &str = "2d95a378f2a0e087c664eca8a81a11184f10b07b54bb6bda2314a3fa60e01c8f";
    [
        (
            &[Codex],
            "307706d07b3035f0e02a9e48bac1ef35937fc5b5305bc5721af11c598ed8f78c",
            UNAVAILABLE,
        ),
        (
            &[Codex, Claude],
            "5b5ba49ba073d259c7b36212e11de23684b1828c79dbab6d06a5bb8580adc173",
            UNAVAILABLE,
        ),
        (
            &[Claude, Codex],
            "aa45dafed96383d5a6a5ff5f8df2c3f77b83ff5630bb7ebac9f126634ba2d3e4",
            UNAVAILABLE,
        ),
        (
            &[Codex, Agy],
            "508d88446354b372a7579a0f011fbae29dba738ae4a3ac0b08d974bb0417a306",
            UNAVAILABLE,
        ),
        (
            &[Agy, Codex, Claude],
            "c8ac1a35e2e10448da2418c769c7e8ec61a9382fb9e5c2d04d1d2627dcde9990",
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
