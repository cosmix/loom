//! Contract: a pressure start refuses an agy effort its model does not offer, and an unknown
//! agy model, before any step runs.

use super::*;

fn slots(agy_model: &str, agy_effort: &str) -> PressureSlots {
    PressureSlots {
        rounds: 2,
        claude_model: CLAUDE_MODELS[0].into(),
        claude_effort: ALLOWED_REASONING_EFFORTS[0].into(),
        codex_model: CODEX_MODELS[0].into(),
        codex_effort: CODEX_EFFORTS[0].into(),
        agy_model: agy_model.into(),
        agy_effort: agy_effort.into(),
        address_model: CLAUDE_MODELS[0].into(),
        address_effort: ALLOWED_REASONING_EFFORTS[0].into(),
    }
}

#[test]
fn agy_effort_must_suit_model() {
    assert_eq!(
        validate_slots(&slots("gemini-4-carbon", "xhigh")),
        Err("invalid_model".to_owned())
    );
    assert_eq!(validate_slots(&slots("gemini-4-neon", "xhigh")), Ok(()));
    assert_eq!(
        validate_slots(&slots("gemini-9-unknown", "high")),
        Err("invalid_model".to_owned())
    );
}
