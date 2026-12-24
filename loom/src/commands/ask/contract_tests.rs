//! Contract: `loom ask` resolves a Codex model against the listed models.

use super::*;

#[test]
fn an_unknown_codex_model_is_refused() {
    let request = AskRequest {
        question: "q".into(),
        backend: Backend::Codex,
        model: Some("gpt-9-nova".into()),
        effort: "low".into(),
        timeout: Duration::from_secs(1),
    };

    let error = request
        .model()
        .expect_err("an unlisted codex model must be refused");

    assert!(
        format!("{error:#}").contains("unknown codex model"),
        "{error:#}"
    );
}
