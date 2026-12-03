//! Contracts for the single stage-id rule and the lowercase-hex check (plan stage 7, Decision 6).

use crate::agent_state::safe_id::is_safe_id;
use crate::native_worker::ids::validate_stage_id as worker_validate_stage_id;
use crate::validation::{clap_id_validator, lower_hex, validate_id, validate_stage_id};

#[test]
fn stage_id_rule_is_one_rule() {
    let refused = ["-x", "_x", "", "a/b", "a..b"];
    let accepted = ["build-api", "x_1"];

    for id in refused {
        assert!(
            validate_stage_id(id).is_err(),
            "validate_stage_id accepted {id:?}"
        );
        assert!(
            worker_validate_stage_id(id).is_err(),
            "native_worker::ids::validate_stage_id accepted {id:?}"
        );
    }
    for id in accepted {
        assert!(
            validate_stage_id(id).is_ok(),
            "validate_stage_id refused {id:?}"
        );
        assert!(
            worker_validate_stage_id(id).is_ok(),
            "native_worker::ids::validate_stage_id refused {id:?}"
        );
    }
    for id in refused.into_iter().chain(accepted) {
        if validate_stage_id(id).is_ok() {
            assert!(
                is_safe_id(id),
                "stage id {id:?} passes but is not a safe id"
            );
        }
    }

    // The generic id rule keeps its accept set: session ids may start with `_` or `-`.
    assert!(validate_id("_x").is_ok());
    assert!(validate_id("-x").is_ok());
    assert_eq!(clap_id_validator("_fixture"), Ok("_fixture".to_string()));
}

#[test]
fn lower_hex_refuses_uppercase() {
    assert!(lower_hex("abc123", &[6]));
    assert!(!lower_hex("ABC123", &[6]));
    assert!(!lower_hex("abc12", &[6, 8]));
    assert!(lower_hex("", &[0]));
    let digest = "0123456789abcdef".repeat(4);
    assert_eq!(digest.len(), 64);
    assert!(lower_hex(&digest, &[40, 64]));
    assert!(!lower_hex(&digest.to_ascii_uppercase(), &[40, 64]));
}
