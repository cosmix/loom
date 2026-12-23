//! Decoding each request kind's payload.

use super::*;
use crate::fs::memory::MemoryEntryType;
use crate::native_worker::model::Provider;
use crate::verify::criteria::CachePolicy;

fn stage_request_json(request: &str) -> Value {
    match request {
        "block" => serde_json::json!({"request": "block", "reason": "stuck"}),
        "dispute" => serde_json::json!({
            "request": "dispute",
            "field": "acceptance",
            "criterion_indices": [0],
            "reason": "flaky",
        }),
        other => panic!("unexpected request: {other}"),
    }
}

#[test]
fn decodes_a_memory_entry() {
    let entry = MemoryEntry::new(MemoryEntryType::Note, "found something".to_string());
    let payload = serde_json::to_value(&entry).unwrap();
    let decoded = decode_payload(RequestKind::Memory, &payload).unwrap();
    assert_eq!(decoded, RequestPayload::Memory(entry));
}

#[test]
fn decodes_block_and_dispute_and_refuses_the_swapped_kind() {
    let block = stage_request_json("block");
    assert!(matches!(
        decode_payload(RequestKind::Block, &block).unwrap(),
        RequestPayload::Block(StageRequest::Block { .. })
    ));
    assert!(decode_payload(RequestKind::Dispute, &block).is_err());

    let dispute = stage_request_json("dispute");
    assert!(matches!(
        decode_payload(RequestKind::Dispute, &dispute).unwrap(),
        RequestPayload::Dispute(StageRequest::Dispute { .. })
    ));
    assert!(decode_payload(RequestKind::Block, &dispute).is_err());
}

#[test]
fn decodes_handoff_and_verdict() {
    let handoff = serde_json::json!({"trigger": "ceiling"});
    assert_eq!(
        decode_payload(RequestKind::Handoff, &handoff).unwrap(),
        RequestPayload::Handoff(HandoffRequest {
            trigger: "ceiling".to_string(),
            message: None,
        })
    );

    let verdict = serde_json::json!({"dispute_id": 2, "verdict": "uphold"});
    assert_eq!(
        decode_payload(RequestKind::Verdict, &verdict).unwrap(),
        RequestPayload::Verdict(VerdictRequest {
            dispute_id: 2,
            verdict: "uphold".to_string(),
        })
    );
}

#[test]
fn merge_resolved_requires_an_empty_object() {
    assert_eq!(
        decode_payload(RequestKind::MergeResolved, &serde_json::json!({})).unwrap(),
        RequestPayload::MergeResolved
    );
    assert!(decode_payload(RequestKind::MergeResolved, &serde_json::json!({"x": 1})).is_err());
    assert!(decode_payload(RequestKind::MergeResolved, &serde_json::json!([])).is_err());
}

#[test]
fn telemetry_accepts_only_context_pulled() {
    let pulled = serde_json::json!({
        "kind": "context-pulled",
        "stage_id": null,
        "session_id": null,
        "query_chars": 10,
        "budget_tokens": 100,
        "items": 1,
        "estimated_tokens": 20,
        "unmet_required": 0,
    });
    assert!(decode_payload(RequestKind::Telemetry, &pulled).is_ok());

    let delivered = serde_json::json!({
        "kind": "context-delivered",
        "stage_id": "stage-a",
        "session_id": "session-1",
        "context_epoch": "abc",
        "items": 1,
    });
    assert!(decode_payload(RequestKind::Telemetry, &delivered).is_err());
}

#[test]
fn decodes_freeze_contracts_and_refuses_it_under_dispute() {
    let head = "a".repeat(40);
    let freeze = serde_json::json!({
        "request": "freeze_contracts",
        "head": head,
        "tree_digest": "b".repeat(64),
    });
    assert!(matches!(
        decode_payload(RequestKind::FreezeContracts, &freeze).unwrap(),
        RequestPayload::FreezeContracts(StageRequest::FreezeContracts { head: decoded, .. })
            if decoded == head
    ));
    let mut with_reports = freeze.clone();
    with_reports["reports"] = serde_json::json!([]);
    assert!(decode_payload(RequestKind::FreezeContracts, &with_reports).is_err());
    assert!(decode_payload(RequestKind::Dispute, &freeze).is_err());
    assert!(decode_payload(RequestKind::FreezeContracts, &stage_request_json("block")).is_err());
}

#[test]
fn decodes_file_dispute_and_refuses_it_under_dispute() {
    let file_dispute = serde_json::json!({
        "request": "file_dispute",
        "kind": {"kind": "contract", "contract_ids": ["rejects-x"]},
        "reason": "the contract tests the wrong error",
    });
    assert!(matches!(
        decode_payload(RequestKind::FileDispute, &file_dispute).unwrap(),
        RequestPayload::FileDispute(StageRequest::FileDispute { .. })
    ));
    assert!(decode_payload(RequestKind::Dispute, &file_dispute).is_err());
    assert!(decode_payload(RequestKind::FileDispute, &stage_request_json("dispute")).is_err());
}

#[test]
fn decodes_a_commit_payload_and_refuses_an_unknown_field() {
    let head = "a".repeat(40);
    let tree = "b".repeat(40);
    let payload = serde_json::json!({
        "message": "feat(relay): commit",
        "expected_head": head,
        "expected_tree": tree,
    });
    assert_eq!(
        decode_payload(RequestKind::Commit, &payload).unwrap(),
        RequestPayload::Commit(CommitPayload {
            message: "feat(relay): commit".to_string(),
            expected_head: head.clone(),
            expected_tree: tree.clone(),
        })
    );

    let extra = serde_json::json!({
        "message": "feat(relay): commit",
        "expected_head": head,
        "expected_tree": tree,
        "amend": true,
    });
    assert!(decode_payload(RequestKind::Commit, &extra).is_err());
    assert!(decode_payload(RequestKind::Commit, &serde_json::json!({})).is_err());
}

#[test]
fn decodes_a_check_payload_and_refuses_an_unknown_field() {
    let payload = serde_json::json!({
        "head": "a".repeat(40),
        "tree_digest": "b".repeat(64),
        "cache": "refresh",
    });
    assert!(matches!(
        decode_payload(RequestKind::Check, &payload).unwrap(),
        RequestPayload::Check(HostJobRequest {
            cache: CachePolicy::Refresh,
            criteria: None,
            ..
        })
    ));
    let mut subset = payload.clone();
    subset["criteria"] = serde_json::json!([1, 3]);
    assert!(matches!(
        decode_payload(RequestKind::Check, &subset).unwrap(),
        RequestPayload::Check(HostJobRequest { criteria: Some(c), .. }) if c == [1, 3]
    ));
    subset["criteria"] = serde_json::json!([]);
    assert!(decode_payload(RequestKind::Check, &subset).is_err());
    let mut extra = payload.clone();
    extra["reports"] = serde_json::json!([]);
    assert!(decode_payload(RequestKind::Check, &extra).is_err());
    assert!(decode_payload(RequestKind::Check, &serde_json::json!({})).is_err());
}

#[test]
fn decodes_a_complete_payload_and_refuses_an_unknown_field() {
    let payload = serde_json::json!({
        "head": "a".repeat(40),
        "tree_digest": "b".repeat(64),
        "cache": "use",
    });
    assert!(matches!(
        decode_payload(RequestKind::Complete, &payload).unwrap(),
        RequestPayload::Complete(HostJobRequest {
            cache: CachePolicy::Use,
            ..
        })
    ));
    let mut extra = payload.clone();
    extra["evidence"] = serde_json::json!({});
    assert!(decode_payload(RequestKind::Complete, &extra).is_err());
    let mut subset = payload.clone();
    subset["criteria"] = serde_json::json!([0]);
    assert!(decode_payload(RequestKind::Complete, &subset).is_err());
}

#[test]
fn rejects_a_handoff_payload_with_an_unknown_field() {
    let payload = serde_json::json!({"trigger": "ceiling", "extra": true});
    assert!(decode_payload(RequestKind::Handoff, &payload).is_err());
}

#[test]
fn a_contracts_check_is_bounded_as_a_dispute_replacement() {
    let file = |content: String| serde_json::json!({"file": "tests/t.rs", "content": content});
    let check = |extra: Value| {
        let mut payload = serde_json::json!({"head": "a", "tree_digest": "b", "cache": "use"});
        payload
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        decode_payload(RequestKind::Check, &payload)
    };
    let trial = check(serde_json::json!({"contracts": true, "replacements": [file("x".into())]}));
    match trial.unwrap() {
        RequestPayload::Check(request) => assert!(request.contracts),
        other => panic!("expected a check, got {other:?}"),
    }
    let refused = [
        serde_json::json!({"contracts": true, "criteria": [0]}),
        serde_json::json!({"replacements": [file("x".into())]}),
        serde_json::json!({"contracts": true, "replacements": [file("x".repeat(MAX_REPLACEMENT_BYTES + 1))]}),
        serde_json::json!({"contracts": true, "replacements": [file("x".into()), file("y".into())]}),
        serde_json::json!({"contracts": true, "replacements": [{"file": "../t.rs", "content": "x"}]}),
    ];
    for extra in refused {
        assert!(check(extra.clone()).is_err(), "{extra}");
    }
    let completion =
        serde_json::json!({"head": "a", "tree_digest": "b", "cache": "use", "contracts": true});
    assert!(decode_payload(RequestKind::Complete, &completion).is_err());
}

#[test]
fn a_bypass_policy_round_trips_and_a_legacy_key_is_refused() {
    let request = HostJobRequest {
        head: "a".repeat(40),
        tree_digest: "b".repeat(64),
        cache: CachePolicy::Bypass,
        criteria: None,
        contracts: false,
        replacements: Vec::new(),
        at_base: false,
    };
    let mut payload = serde_json::to_value(&request).unwrap();
    assert_eq!(payload["cache"], "bypass");
    assert_eq!(
        decode_payload(RequestKind::Check, &payload).unwrap(),
        RequestPayload::Check(request)
    );

    payload["no_cache"] = serde_json::json!(true);
    assert!(decode_payload(RequestKind::Check, &payload).is_err());
}

fn plain_fix_request() -> WorkerControlPayload {
    WorkerControlPayload::Start {
        unit_id: "unit-b".into(),
        brief_path: "/w/brief.md".into(),
        brief_sha256: "0".repeat(64),
        mechanical: false,
        check: Vec::new(),
    }
}

#[test]
fn a_plain_fix_request_omits_mechanical_and_check() {
    let request = plain_fix_request();
    let json = serde_json::to_value(&request).expect("serialize");
    assert!(json.get("mechanical").is_none(), "{json}");
    assert!(json.get("check").is_none(), "{json}");
    let decoded = decode_payload(RequestKind::WorkerControl, &json).expect("decode");
    assert_eq!(decoded, RequestPayload::WorkerControl(request));
}

#[test]
fn a_fix_request_with_a_provider_is_refused() {
    for (field, value) in [
        ("provider", serde_json::json!("codex")),
        ("model", serde_json::json!("gpt-6.1-terra")),
        ("effort", serde_json::json!("high")),
        ("after", serde_json::json!(["codex:unit-a"])),
    ] {
        let mut json = serde_json::to_value(plain_fix_request()).expect("serialize");
        json[field] = value;
        assert!(
            decode_payload(RequestKind::WorkerControl, &json).is_err(),
            "{json}"
        );
    }
}

#[test]
fn a_fix_request_with_bad_checks_or_id_is_refused() {
    for (field, value, reason) in [
        (
            "unit_id",
            serde_json::json!("Unit"),
            "a fix request's unit_id must be a unit id",
        ),
        (
            "check",
            serde_json::json!(vec!["lint"; 9]),
            "at most 8 --check commands may be given",
        ),
        (
            "check",
            serde_json::json!([""]),
            "--check must be one line of 1 to 1024 bytes",
        ),
        (
            "check",
            serde_json::json!(["lint\nmake test"]),
            "--check must be one line of 1 to 1024 bytes",
        ),
    ] {
        let mut json = serde_json::to_value(plain_fix_request()).expect("serialize");
        json[field] = value;
        let error = decode_payload(RequestKind::WorkerControl, &json).unwrap_err();
        assert_eq!(error.to_string(), reason, "{json}");
    }
}

#[test]
fn message_and_cancel_require_a_provider() {
    let message = serde_json::json!({
        "op": "message", "unit_id": "u1", "invocation_id": "inv-1",
        "message_id": "msg-1", "delivery": "steer", "text": "go"
    });
    assert!(serde_json::from_value::<WorkerControlPayload>(message).is_err());
    let cancel = serde_json::json!({
        "op": "cancel", "unit_id": "u1", "invocation_id": "inv-1", "reason": "stop"
    });
    assert!(serde_json::from_value::<WorkerControlPayload>(cancel).is_err());
}

#[test]
fn provider_round_trips_on_every_op() {
    let payloads = [
        WorkerControlPayload::Message {
            provider: Provider::Agy,
            unit_id: "u1".into(),
            invocation_id: "inv-1".into(),
            message_id: "msg-1".into(),
            delivery: Delivery::Steer,
            text: "go".into(),
        },
        WorkerControlPayload::Cancel {
            provider: Provider::Agy,
            unit_id: "u1".into(),
            invocation_id: "inv-1".into(),
            reason: "stop".into(),
        },
    ];
    for payload in payloads {
        let json = serde_json::to_value(&payload).expect("serialize");
        assert_eq!(json["provider"], "agy", "{json}");
        let decoded: WorkerControlPayload = serde_json::from_value(json).expect("decode");
        assert_eq!(decoded, payload);
    }
}

#[test]
fn an_amend_payload_round_trips() {
    let payload = WorkerControlPayload::AmendUnit {
        stage_id: "store".into(),
        unit_id: "u-py".into(),
        owns: vec!["src/store/load.py".into()],
        creates: vec!["StoreLoad".into()],
        changes: vec!["parse_args".into()],
    };
    let mut json = serde_json::to_value(&payload).expect("serialize");
    assert_eq!(json["op"], "amend_unit");
    let decoded = decode_payload(RequestKind::WorkerControl, &json).expect("decode");
    assert_eq!(decoded, RequestPayload::WorkerControl(payload));

    json.as_object_mut().unwrap().remove("creates");
    let decoded: WorkerControlPayload = serde_json::from_value(json.clone()).expect("decode");
    let WorkerControlPayload::AmendUnit { owns, creates, .. } = decoded else {
        panic!("decoded as another op");
    };
    assert_eq!(owns, ["src/store/load.py"]);
    assert!(creates.is_empty());

    json["brief"] = "doc/other.md".into();
    assert!(serde_json::from_value::<WorkerControlPayload>(json).is_err());
}
