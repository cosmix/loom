use super::lane::lane_from;
use super::*;

#[test]
fn efforts_per_model() {
    assert_eq!(agy_efforts(AGY_MODEL_CARBON), &["low", "medium", "high"]);
    assert_eq!(agy_efforts(AGY_MODEL_HELIUM), AGY_EFFORTS);
    assert_eq!(agy_efforts(AGY_MODEL_NEON), AGY_EFFORTS);
    assert_eq!(AGY_EFFORTS, &["low", "medium", "high", "xhigh"]);
    assert!(agy_efforts("gemini-9-unknown").is_empty());
}

#[test]
fn models_are_listed_in_order() {
    assert_eq!(
        AGY_MODELS,
        &["gemini-helium", "gemini-4-neon", "gemini-4-carbon"]
    );
}

#[test]
fn resolves_only_exact_family_ids() {
    assert_eq!(resolve_agy_model("gemini-helium"), Some(AGY_MODEL_HELIUM));
    assert_eq!(resolve_agy_model("gemini-4-neon"), Some(AGY_MODEL_NEON));
    assert_eq!(resolve_agy_model("gemini-4-carbon"), Some(AGY_MODEL_CARBON));
    assert_eq!(resolve_agy_model("gemini-4"), None, "no prefix match");
    assert_eq!(resolve_agy_model("gemini-helium-high"), None);
}

#[test]
fn model_id_for_every_listed_pair() {
    for model in AGY_MODELS {
        for effort in agy_efforts(model) {
            assert_eq!(
                agy_model_id(model, effort),
                Some(format!("{model}-{effort}")),
                "{model} at {effort}"
            );
        }
    }
}

#[test]
fn model_id_refuses_unsupported_pairs() {
    assert_eq!(agy_model_id(AGY_MODEL_CARBON, "xhigh"), None);
    assert_eq!(agy_model_id("gemini-4", "high"), None);
    assert_eq!(agy_model_id("gemini-9-unknown", "low"), None);
    assert_eq!(
        agy_model_id(AGY_MODEL_HELIUM, "xhigh"),
        Some("gemini-helium-xhigh".to_string())
    );
    assert_eq!(
        agy_model_id(AGY_MODEL_NEON, "low"),
        Some("gemini-4-neon-low".to_string())
    );
}

#[test]
fn pressure_and_implementer_defaults() {
    assert_eq!(DEFAULT_PRESSURE_AGY_MODEL, AGY_MODEL_CARBON);
    assert_eq!(DEFAULT_PRESSURE_AGY_EFFORT, "high");
    assert_eq!(AGY_IMPLEMENTER_EFFORT, "high");
    assert_eq!(AGY_SUBSTANTIAL_EFFORT, "medium");
    assert_eq!(
        AGY_SANDBOX_DOMAINS,
        [
            "daily-cloudcode-pa.googleapis.com",
            "www.googleapis.com",
            "oauth2.googleapis.com"
        ]
    );
}

#[test]
fn lane_names_the_cli_first() {
    let unqualified: Result<(), String> = Err("the boundary is unqualified".to_string());
    assert_eq!(
        lane_from(false, unqualified, false),
        AgyLane::Unavailable(AGY_CLI_MISSING.to_string())
    );
    assert_eq!(
        lane_from(false, Ok(()), true),
        AgyLane::Unavailable(AGY_CLI_MISSING.to_string())
    );
}

#[test]
fn lane_gives_the_host_reason() {
    let reason = "the boundary is unqualified".to_string();
    assert_eq!(
        lane_from(true, Err(reason.clone()), true),
        AgyLane::Unavailable(reason.clone())
    );
    assert_eq!(
        lane_from(true, Err(reason.clone()), false),
        AgyLane::Unavailable(reason),
        "the host reason is named before the login"
    );
}

#[test]
fn lane_names_the_missing_login() {
    assert_eq!(
        lane_from(true, Ok(()), false),
        AgyLane::Unavailable(AGY_NOT_SIGNED_IN.to_string())
    );
}

#[test]
fn lane_is_native_when_every_check_passes() {
    assert_eq!(lane_from(true, Ok(()), true), AgyLane::Native);
}

#[test]
fn lane_defaults_to_unavailable() {
    assert_eq!(AgyLane::default(), AgyLane::Unavailable(String::new()));
}
