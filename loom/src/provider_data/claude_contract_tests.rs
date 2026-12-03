//! Contracts for Claude usage parsing and the resident token count (plan stage 7).

use serde_json::json;

use crate::provider_data::claude::parse;

#[test]
fn resident_counts_split_cache_creation() {
    let usage = json!({
        "input_tokens": 10,
        "cache_read_input_tokens": 5,
        "cache_creation": {
            "ephemeral_5m_input_tokens": 100,
            "ephemeral_1h_input_tokens": 50
        }
    });
    let (parsed, _) = parse(&usage);
    assert_eq!(parsed.resident(), 165);
}

fn split_usage(flat: Option<u64>, five_minute: u64, one_hour: u64) -> serde_json::Value {
    let mut usage = json!({
        "cache_creation": {
            "ephemeral_5m_input_tokens": five_minute,
            "ephemeral_1h_input_tokens": one_hour
        }
    });
    if let Some(flat) = flat {
        usage["cache_creation_input_tokens"] = json!(flat);
    }
    usage
}

/// `(cache_creation, ephemeral_5m, ephemeral_1h, conflict)` for one usage object.
fn reconciled(usage: &serde_json::Value) -> (u64, u64, u64, bool) {
    let (parsed, conflict) = parse(usage);
    (
        parsed.cache_creation,
        parsed.ephemeral_5m,
        parsed.ephemeral_1h,
        conflict,
    )
}

#[test]
fn claude_parse_reconciles_the_cache_split() {
    assert_eq!(
        reconciled(&split_usage(None, 100, 50)),
        (150, 100, 50, false)
    );
    assert_eq!(
        reconciled(&split_usage(Some(0), 100, 50)),
        (150, 100, 50, false)
    );
    assert_eq!(
        reconciled(&split_usage(Some(150), 100, 50)),
        (150, 100, 50, false)
    );
    assert_eq!(
        reconciled(&split_usage(Some(120), 100, 50)),
        (120, 120, 0, true)
    );
    assert_eq!(
        reconciled(&split_usage(Some(7), u64::MAX, 1)),
        (7, 7, 0, true)
    );
}
