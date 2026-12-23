use super::*;

#[test]
fn the_observed_529_row_matches() {
    assert!(classify_text(
        Some("server_error"),
        "API Error: 529 Overloaded. Please try again."
    ));
    assert!(classify_text(Some("SERVER_ERROR"), "API Error: 529"));
}
#[test]
fn server_error_without_an_overload_is_no_throttle() {
    assert!(!classify_text(
        Some("server_error"),
        "Internal server error"
    ));
}
#[test]
fn a_rate_limit_matches() {
    assert!(classify_text(None, "Rate limit reached for requests"));
    assert!(classify_text(Some("rate_limit_error"), "boom"));
}
#[test]
fn http_429_matches() {
    assert!(classify_text(
        None,
        "exceeded retry limit, last status: 429"
    ));
    assert!(classify_text(None, "status (429)"));
}
#[test]
fn a_429_inside_a_number_or_id_is_no_throttle() {
    assert!(!classify_text(
        None,
        "prompt is too long: 204291 tokens > 200000 maximum"
    ));
    assert!(!classify_text(None, "request id req_011CW429abc"));
}
#[test]
fn a_529_inside_a_number_or_id_is_no_throttle() {
    assert!(!classify_text(
        Some("server_error"),
        "API Error: 500 Internal server error. request_id: req_011CX529abKq"
    ));
    assert!(!classify_text(
        Some("server_error"),
        "API Error: 500 Internal server error after 15290 ms"
    ));
}
#[test]
fn too_many_requests_matches() {
    assert!(classify_text(None, "429 Too Many Requests"));
    assert!(classify_text(None, "TOO-MANY-REQUESTS"));
}
#[test]
fn a_usage_limit_matches() {
    assert!(classify_text(None, "You've hit your usage limit."));
}
#[test]
fn quota_exceeded_matches() {
    assert!(classify_text(None, "Quota exceeded for model"));
    assert!(classify_text(None, "quota-exceeded"));
}
#[test]
fn overloaded_without_a_code_matches() {
    assert!(classify_text(None, "The model is overloaded"));
}
#[test]
fn resource_exhausted_matches() {
    assert!(classify_text(None, "RESOURCE_EXHAUSTED"));
    assert!(classify_text(Some("RESOURCE_EXHAUSTED"), "boom"));
}
#[test]
fn a_model_at_capacity_matches() {
    assert!(classify_text(
        None,
        "Selected model is at capacity. Please try a different model."
    ));
}
#[test]
fn high_demand_matches() {
    assert!(classify_text(
        None,
        "We're currently experiencing high demand, which may cause temporary errors."
    ));
}
#[test]
fn an_exhausted_resource_sentence_matches() {
    assert!(classify_text(
        None,
        "Resource has been exhausted (e.g. check quota)."
    ));
}
#[test]
fn a_code_alone_can_match() {
    assert!(classify_text(Some("429"), "boom"));
    assert!(!classify_text(Some("-32000"), "boom"));
}
#[test]
fn authentication_failed_is_never_a_throttle() {
    assert!(!classify_text(
        Some("authentication_failed"),
        "Login reached its time limit · Please run /login"
    ));
    assert!(!classify_text(Some("authentication_failed"), "rate limit"));
}
#[test]
fn network_errors_are_no_throttle() {
    for text in [
        "API Error: Connection error. Can't reach the API server",
        "Connection lost mid-response",
        "stream disconnected before completion",
    ] {
        assert!(!classify_text(None, text));
    }
}
#[test]
fn text_past_the_examined_prefix_is_not_read() {
    assert!(!classify_text(
        None,
        &format!("{}rate limit", "x".repeat(MAX_EXAMINED_BYTES))
    ));
    assert!(!classify_text(
        None,
        &format!("a{}rate limit", "é".repeat(2048))
    ));
}
#[test]
fn the_table_has_one_test_per_row() {
    assert_eq!(MARKERS.len(), 11);
}
