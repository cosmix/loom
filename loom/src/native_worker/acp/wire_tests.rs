// constructed from ACP RFDs "subagents" and "token-usage", 2026-12-20; not observed
use serde_json::json;

use super::initialize;

#[test]
fn off_sends_todays_initialize() {
    assert_eq!(
        initialize(1, "0.1.0", false),
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": 1,
                "clientCapabilities": {},
                "clientInfo": {"name": "loom", "version": "0.1.0"}
            }
        })
    );
}

#[test]
fn on_opts_in_at_version_1() {
    let off = initialize(7, "test-version", false);
    let on = initialize(7, "test-version", true);
    assert_eq!(on["params"]["protocolVersion"], 1);
    assert_eq!(
        on["params"]["clientCapabilities"],
        json!({"subagents": {}, "session": {"tokenUsage": {}}})
    );
    let mut expected = off;
    expected["params"]["clientCapabilities"] =
        json!({"subagents": {}, "session": {"tokenUsage": {}}});
    assert_eq!(on, expected);
}
