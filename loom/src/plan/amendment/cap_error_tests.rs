use super::{is_amendment_cap_error, AmendmentCapExceeded};

#[test]
fn cap_error_is_found_through_context() {
    let cap = AmendmentCapExceeded {
        stage_id: "s1".into(),
        applied: 3,
        cap: 3,
    };
    assert_eq!(
        cap.to_string(),
        "amendment cap exceeded: stage 's1' has reached the amendment cap (3 of 3)"
    );

    let err = anyhow::Error::from(cap)
        .context("applying amendment")
        .context("applying verdict");
    assert!(is_amendment_cap_error(&err));
    assert!(!is_amendment_cap_error(&anyhow::anyhow!(
        "amendment cap exceeded: other"
    )));
}
