use super::*;
use crate::models::stage::StageType;
use keys::{spec, ValueKind};

// Every test here parses a `UserConfig` from an in-memory TOML string and
// checks the registry (spec lookup, typing, defaults, origin tracking) —
// never touching disk. File-backed behavior (`set_in`/`unset_in`/`load`)
// lives in `tests/persistence.rs`.

mod persistence;
mod value;

#[test]
fn each_key_parses_a_valid_value() {
    assert_eq!(
        spec("update.check").unwrap().parse("true").unwrap(),
        ConfigValue::Bool(true)
    );
    assert_eq!(
        spec("update.check_interval_hours")
            .unwrap()
            .parse("6")
            .unwrap(),
        ConfigValue::Number(6)
    );
    assert_eq!(
        spec("plan.summary_backend")
            .unwrap()
            .parse("codex")
            .unwrap(),
        ConfigValue::Text("codex".to_string())
    );
    assert_eq!(
        spec("context.ceiling_tokens")
            .unwrap()
            .parse("123456")
            .unwrap(),
        ConfigValue::Number(123456)
    );
}

#[test]
fn each_key_rejects_a_type_mismatched_value() {
    for (key, bad) in [
        ("update.check", "maybe"),
        ("update.check_interval_hours", "not-a-number"),
        ("plan.summary_backend", "ssh"),
        ("context.ceiling_tokens", "-5"),
    ] {
        let err = spec(key).unwrap().parse(bad).unwrap_err().to_string();
        assert!(
            err.contains(key),
            "error for {key} should name the key: {err}"
        );
        assert!(
            err.contains(bad),
            "error for {key} should quote the offending text: {err}"
        );
    }
}

#[test]
fn unknown_key_lists_every_valid_key() {
    let err = spec("no.such.key").unwrap_err().to_string();
    assert!(err.contains("no.such.key"));
    for key in keys::KEYS {
        assert!(
            err.contains(key.name),
            "valid-key list missing {}: {err}",
            key.name
        );
    }
}

#[test]
fn keys_are_typed_as_documented() {
    assert_eq!(spec("update.check").unwrap().kind, ValueKind::Bool);
    assert_eq!(
        spec("update.check_interval_hours").unwrap().kind,
        ValueKind::Number
    );
    assert_eq!(
        spec("plan.summary_backend").unwrap().kind,
        ValueKind::Enum(&["claude", "codex"])
    );
    assert_eq!(
        spec("context.ceiling_tokens").unwrap().kind,
        ValueKind::Number
    );
}

#[test]
fn defaults_when_the_file_is_absent() {
    let config = UserConfig::default();
    assert!(config.update_check());
    assert_eq!(config.update_check_interval_hours(), 24);
    assert_eq!(
        config.context_ceiling_tokens(),
        DEFAULT_CONTEXT_CEILING_TOKENS
    );
    assert_eq!(config.context_ceiling_tokens_set(), None);
    assert_eq!(config.pressure_claude_model(), "opus");
    assert_eq!(config.pressure_claude_effort(), "high");
    assert_eq!(config.pressure_codex_model(), "gpt-6.2-sol");
    assert_eq!(config.pressure_codex_effort(), "high");
    assert_eq!(config.pressure_agy_model(), "gemini-4-carbon");
    assert_eq!(config.pressure_agy_effort(), "high");
    assert_eq!(config.pressure_address_model(), "opus");
    assert_eq!(config.pressure_address_effort(), "high");

    assert_eq!(config.stage_model(StageType::Standard), "sonnet");
    assert_eq!(config.stage_reasoning_effort(StageType::Standard), "medium");
    assert_eq!(config.code_reviewer_model(), "opus");
    assert_eq!(config.code_reviewer_effort(), "high");
    assert_eq!(config.contract_writer_model(), "opus");
    assert_eq!(config.contract_writer_effort(), "high");
    assert_eq!(config.pressure_rounds(), 1);
    assert_eq!(config.pressure_step_timeout_secs(), 1800);
    assert_eq!(config.stage_model(StageType::Knowledge), "opus");
    assert_eq!(
        config.stage_reasoning_effort(StageType::Knowledge),
        "medium"
    );
    assert_eq!(config.stage_model(StageType::KnowledgeDistill), "sonnet");
    assert_eq!(
        config.stage_reasoning_effort(StageType::KnowledgeDistill),
        "medium"
    );
    assert_eq!(config.stage_model(StageType::IntegrationVerify), "opus");
    assert_eq!(
        config.stage_reasoning_effort(StageType::IntegrationVerify),
        "high"
    );
}

#[test]
fn parses_every_key_out_of_a_document() {
    let config = parse_document(
        "[update]\ncheck = false\ncheck_interval_hours = 6\n\n\
         [context]\nceiling_tokens = 111111\n\n\
         [pressure]\nclaude_model = \"fable\"\nclaude_effort = \"low\"\n\
         codex_model = \"gpt-6.3-astra\"\ncodex_effort = \"medium\"\n\
         agy_model = \"gemini-4-neon\"\nagy_effort = \"xhigh\"\n\
         address_model = \"sonnet\"\naddress_effort = \"low\"\n\n\
         [models]\nstandard_model = \"sonnet\"\nstandard_effort = \"low\"\n\
         knowledge_model = \"fable\"\nknowledge_effort = \"medium\"\n\
         knowledge_distill_model = \"opus\"\nknowledge_distill_effort = \"xhigh\"\n\
         integration_verify_model = \"haiku\"\nintegration_verify_effort = \"max\"\n",
    )
    .unwrap();
    assert!(!config.update_check());
    assert_eq!(config.update_check_interval_hours(), 6);
    assert_eq!(config.context_ceiling_tokens(), 111111);
    assert_eq!(config.pressure_claude_model(), "fable");
    assert_eq!(config.pressure_claude_effort(), "low");
    assert_eq!(config.pressure_codex_model(), "gpt-6.3-astra");
    assert_eq!(config.pressure_codex_effort(), "medium");
    assert_eq!(config.pressure_agy_model(), "gemini-4-neon");
    assert_eq!(config.pressure_agy_effort(), "xhigh");
    assert_eq!(config.pressure_address_model(), "sonnet");
    assert_eq!(config.pressure_address_effort(), "low");

    assert_eq!(config.stage_model(StageType::Standard), "sonnet");
    assert_eq!(config.stage_reasoning_effort(StageType::Standard), "low");
    assert_eq!(config.stage_model(StageType::Knowledge), "fable");
    assert_eq!(
        config.stage_reasoning_effort(StageType::Knowledge),
        "medium"
    );
    assert_eq!(config.stage_model(StageType::KnowledgeDistill), "opus");
    assert_eq!(
        config.stage_reasoning_effort(StageType::KnowledgeDistill),
        "xhigh"
    );
    assert_eq!(config.stage_model(StageType::IntegrationVerify), "haiku");
    assert_eq!(
        config.stage_reasoning_effort(StageType::IntegrationVerify),
        "max"
    );
}

#[test]
fn a_type_mismatched_field_in_the_document_is_an_error() {
    assert!(parse_document("[update]\ncheck = \"nope\"\n").is_err());
    assert!(parse_document("[context]\nceiling_tokens = \"nope\"\n").is_err());
    assert!(parse_document("[plan]\nsummary_backend = \"carrier-pigeon\"\n").is_err());
}

#[test]
fn pressure_keys_reject_an_unknown_model_variant() {
    let err = parse_document("[pressure]\nclaude_model = \"gpt-6.2-sol\"\n")
        .unwrap_err()
        .to_string();
    assert!(err.contains("pressure.claude_model"), "{err}");
    assert!(err.contains("gpt-6.2-sol"), "{err}");

    let err = parse_document("[pressure]\ncodex_model = \"opus\"\n")
        .unwrap_err()
        .to_string();
    assert!(err.contains("pressure.codex_model"), "{err}");
    assert!(err.contains("opus"), "{err}");
}

#[test]
fn codex_model_keys_read_a_superseded_id_as_the_current_model() {
    let current = crate::codex::CODEX_IMPLEMENTER_MODEL_ASTRA;
    let config = parse_document(
        "[pressure]\ncodex_model = \"gpt-0.1-astra\"\n\
         [plan]\nsummary_codex_model = \"gpt-0.1-astra\"\n",
    )
    .unwrap();
    assert_eq!(config.pressure_codex_model(), current);
    assert_eq!(config.plan_summary_codex_model(), current);
    let err = parse_document("[plan]\nsummary_codex_model = \"gpt-999-astra\"\n")
        .unwrap_err()
        .to_string();
    assert!(err.contains("plan.summary_codex_model"), "{err}");
}

#[test]
fn pressure_and_models_keys_reject_an_unknown_effort_variant() {
    // "max" is a valid Claude effort but not a Codex one - exercises that the
    // two effort value sets are validated independently.
    let err = parse_document("[pressure]\ncodex_effort = \"max\"\n")
        .unwrap_err()
        .to_string();
    assert!(err.contains("pressure.codex_effort"), "{err}");
    assert!(err.contains("max"), "{err}");

    let err = parse_document("[pressure]\nagy_effort = \"max\"\n")
        .unwrap_err()
        .to_string();
    assert!(err.contains("pressure.agy_effort"), "{err}");
    assert!(err.contains("max"), "{err}");

    let err = parse_document("[models]\nstandard_effort = \"carrier-pigeon\"\n")
        .unwrap_err()
        .to_string();
    assert!(err.contains("models.standard_effort"), "{err}");
    assert!(err.contains("carrier-pigeon"), "{err}");
}

#[test]
fn models_keys_reject_an_unknown_model_variant() {
    let err = parse_document("[models]\nknowledge_distill_model = \"gpt-6.2-sol\"\n")
        .unwrap_err()
        .to_string();
    assert!(err.contains("models.knowledge_distill_model"), "{err}");
    assert!(err.contains("gpt-6.2-sol"), "{err}");
}

#[test]
fn origin_is_set_only_for_keys_the_document_wrote() {
    let config = parse_document("[update]\ncheck_interval_hours = 6\n").unwrap();

    let (value, origin) = config.value_of(spec("update.check_interval_hours").unwrap());
    assert_eq!(value.to_string(), "6");
    assert_eq!(origin, Origin::Set);
    assert_eq!(origin.to_string(), "set");

    let (value, origin) = config.value_of(spec("plan.summary_backend").unwrap());
    assert_eq!(value.to_string(), "claude");
    assert_eq!(origin, Origin::Default);
    assert_eq!(origin.to_string(), "default");
}

#[test]
fn origin_of_pressure_keys_reflects_set_versus_unset() {
    let config =
        parse_document("[pressure]\nclaude_model = \"fable\"\nclaude_effort = \"low\"\n").unwrap();

    let (value, origin) = config.value_of(spec("pressure.claude_model").unwrap());
    assert_eq!(value.to_string(), "fable");
    assert_eq!(origin, Origin::Set);

    let (value, origin) = config.value_of(spec("pressure.claude_effort").unwrap());
    assert_eq!(value.to_string(), "low");
    assert_eq!(origin, Origin::Set);

    let (value, origin) = config.value_of(spec("pressure.codex_model").unwrap());
    assert_eq!(value.to_string(), "gpt-6.2-sol");
    assert_eq!(origin, Origin::Default);

    let (value, origin) = config.value_of(spec("pressure.codex_effort").unwrap());
    assert_eq!(value.to_string(), "high");
    assert_eq!(origin, Origin::Default);
}

#[test]
fn origin_of_models_keys_reflects_set_versus_unset() {
    let config =
        parse_document("[models]\nstandard_model = \"sonnet\"\nstandard_effort = \"low\"\n")
            .unwrap();

    let (value, origin) = config.value_of(spec("models.standard_model").unwrap());
    assert_eq!(value.to_string(), "sonnet");
    assert_eq!(origin, Origin::Set);

    let (value, origin) = config.value_of(spec("models.standard_effort").unwrap());
    assert_eq!(value.to_string(), "low");
    assert_eq!(origin, Origin::Set);

    let (value, origin) = config.value_of(spec("models.knowledge_model").unwrap());
    assert_eq!(value.to_string(), "opus");
    assert_eq!(origin, Origin::Default);

    let (value, origin) = config.value_of(spec("models.knowledge_effort").unwrap());
    assert_eq!(value.to_string(), "medium");
    assert_eq!(origin, Origin::Default);
}

#[test]
fn to_toml_string_renders_every_key_resolved() {
    let config = parse_document("[context]\nceiling_tokens = 55555\n").unwrap();
    let rendered = config.to_toml_string();

    // Sections print in alphabetical order.
    let ceilings_at = rendered.find("[ceilings]").unwrap();
    let context_at = rendered.find("[context]").unwrap();
    let docs_at = rendered.find("[docs]").unwrap();
    let guard_at = rendered.find("[guard]").unwrap();
    let models_at = rendered.find("[models]").unwrap();
    let native_at = rendered.find("[native]").unwrap();
    let plan_at = rendered.find("[plan]").unwrap();
    let pressure_at = rendered.find("[pressure]").unwrap();
    let update_at = rendered.find("[update]").unwrap();
    assert!(
        ceilings_at < context_at
            && context_at < docs_at
            && docs_at < guard_at
            && guard_at < models_at
            && models_at < native_at
            && native_at < plan_at
            && plan_at < pressure_at
            && pressure_at < update_at,
        "{rendered}"
    );

    // Every key must render with its resolved value under its own section.
    let doc: toml::Value = toml::from_str(&rendered).unwrap();
    for key in keys::KEYS {
        // Unset effort keys print as comments (efforts/tests.rs).
        if matches!(key.section, "lanes" | "ask") {
            continue;
        }
        let (value, _) = config.value_of(key);
        let rendered_value = doc
            .get(key.section)
            .and_then(|section| section.get(key.field))
            .unwrap_or_else(|| panic!("rendered config is missing {}", key.name));
        let parsed = ConfigValue::from_toml_value(&key.kind, key.name, rendered_value).unwrap();
        assert_eq!(parsed, value, "{}", key.name);
    }
}

#[test]
fn value_of_has_an_arm_for_every_registered_key() {
    // `value_of`'s match on `spec.name` has an `unreachable!()` fallback arm that
    // nothing checks at compile time: a key added to `keys::KEYS` without an arm
    // would panic `loom config --list`. Looping over the registry catches it here.
    let config = UserConfig::default();
    for key in keys::KEYS {
        let (value, origin) = config.value_of(key);
        let value = value.to_string();
        assert_eq!(origin, Origin::Default, "{}", key.name);
        assert_default_value(key, &value);
    }
}

/// The default of every registered key with a fixed literal default.
const LITERAL_DEFAULTS: &[(&str, &str)] = &[
    ("update.check", "true"),
    ("update.check_interval_hours", "24"),
    ("plan.document_summary_model", "haiku"),
    ("plan.overview_model", "haiku"),
    ("plan.document_summary_effort", "high"),
    ("plan.overview_effort", "high"),
    ("plan.spec_authoring_model", "opus"),
    ("plan.spec_authoring_effort", "medium"),
    ("plan.plan_authoring_model", "opus"),
    ("plan.plan_authoring_effort", "medium"),
    ("plan.sandbox", "true"),
    ("plan.findings_sort", "auto"),
    ("pressure.claude_model", "opus"),
    ("pressure.claude_effort", "high"),
    ("pressure.codex_model", "gpt-6.2-sol"),
    ("pressure.codex_effort", "high"),
    ("pressure.agy_model", "gemini-4-carbon"),
    ("pressure.agy_effort", "high"),
    ("pressure.address_model", "opus"),
    ("pressure.address_effort", "high"),
    ("models.standard_model", "sonnet"),
    ("models.standard_effort", "medium"),
    ("models.code_reviewer_model", "opus"),
    ("models.code_reviewer_followup_model", "sonnet"),
    ("models.code_reviewer_effort", "high"),
    ("models.contract_writer_model", "opus"),
    ("models.contract_writer_effort", "high"),
    ("models.adjudication_model", "opus"),
    ("models.adjudication_effort", "high"),
    ("models.adjudication_edit_model", "sonnet"),
    ("models.adjudication_edit_effort", "medium"),
    ("models.merge_model", "sonnet"),
    ("models.merge_effort", "medium"),
    ("models.standard_code_reviewer_model", "opus"),
    ("models.code_reviewer_followup_effort", "high"),
    ("models.standard_code_reviewer_effort", "high"),
    ("pressure.rounds", "1"),
    ("pressure.step_timeout_secs", "1800"),
    ("models.knowledge_model", "opus"),
    ("models.knowledge_effort", "medium"),
    ("models.knowledge_distill_model", "sonnet"),
    ("models.knowledge_distill_effort", "medium"),
    ("models.integration_verify_model", "opus"),
    ("models.integration_verify_effort", "high"),
    ("docs.root", "doc"),
    ("guard.sensitive_files_extra", ""),
    ("guard.sensitive_files_allow", ""),
    ("native.codex_subagents", "true"),
    ("native.agy_subagents", "true"),
    ("ceilings.max_parallel", "6"),
    ("ceilings.claude_workers", "0"),
    ("ceilings.codex_workers", "0"),
    ("ceilings.agy_workers", "0"),
    ("ceilings.shift_percent", "75"),
    ("ceilings.check_commands", "4"),
];

fn assert_default_value(key: &keys::KeySpec, value: &str) {
    let literal = LITERAL_DEFAULTS.iter().find(|(name, _)| *name == key.name);
    if let Some((_, expected)) = literal {
        assert_eq!(value, *expected, "{}", key.name);
        return;
    }
    match key.name {
        "context.ceiling_tokens" => {
            assert_eq!(value, DEFAULT_CONTEXT_CEILING_TOKENS.to_string())
        }
        name if name.starts_with("plan.summary_") => {} // pinned in plan_keys_tests.rs
        _ if keys_hosted::is_operator_key(key) => {}    // pinned in plan_keys_tests.rs
        _ if matches!(key.section, "lanes" | "ask") => {} // pinned in efforts/tests.rs
        other => panic!("no expected default wired up for key {other}"),
    }
}

#[test]
fn plan_keys_parse_a_set_value_and_reject_an_unknown_variant() {
    let config = parse_document("[plan]\noverview_model = \"opus\"\n").unwrap();
    let (value, origin) = config.value_of(spec("plan.overview_model").unwrap());
    assert_eq!(value.to_string(), "opus");
    assert_eq!(origin, Origin::Set);
    let (value, origin) = config.value_of(spec("plan.overview_effort").unwrap());
    assert_eq!(value.to_string(), "high");
    assert_eq!(origin, Origin::Default);

    let error = parse_document("[plan]\noverview_model = \"gpt\"\n").unwrap_err();
    assert!(
        format!("{error:#}").contains("plan.overview_model"),
        "{error:#}"
    );
}

#[test]
fn registry_has_no_codex_section() {
    assert!(keys::KEYS.iter().all(|key| !key.name.starts_with("codex.")));
}

#[test]
fn stale_codex_section_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(
        &path,
        "[codex]\nbackend = \"legacy\"\n[update]\ncheck = false\n",
    )
    .unwrap();
    let _redirect = redirect_user_config(path);
    let config = UserConfig::load_strict().unwrap();
    assert!(!config.update_check());
    assert!(!config.to_toml_string().contains("[codex]"));
}

#[test]
fn docs_root_reads_back_and_defaults_to_doc() {
    let config = parse_document("[docs]\nroot = \"docs\"\n").unwrap();
    assert_eq!(config.docs_root(), Some("docs"));
    let (value, origin) = config.value_of(spec("docs.root").unwrap());
    assert_eq!(
        (value.to_string(), origin),
        ("docs".to_owned(), Origin::Set)
    );

    let unset = parse_document("").unwrap();
    assert_eq!(unset.docs_root(), None);
    let (value, origin) = unset.value_of(spec("docs.root").unwrap());
    assert_eq!(
        (value.to_string(), origin),
        ("doc".to_owned(), Origin::Default)
    );
}

#[test]
fn docs_root_write_check_rejects_unsafe_names_and_allows_a_clear() {
    let docs_root = spec("docs.root").unwrap();
    for bad in [".GIT", "a*b", "-x", "loom", "doc..", "x."] {
        let err = docs_root.parse(bad).unwrap_err().to_string();
        assert!(
            err.contains("docs.root") && err.contains("invalid docs root"),
            "{err}"
        );
        assert!(ConfigValue::Text(bad.into())
            .checked(&docs_root.kind, docs_root.name)
            .is_err());
    }
    assert_eq!(
        docs_root.parse("").unwrap(),
        ConfigValue::Text(String::new())
    );
    // Other free-text keys keep accepting any text.
    assert!(ConfigValue::Text("a*b".into())
        .checked(&ValueKind::String, "plan.repository")
        .is_ok());
}

#[test]
fn workspace_standard_reviewer_inherits_value_and_project_source() {
    use super::workspace::Workspace;
    use crate::fs::work_dir::WorkDir;

    let temp = tempfile::tempdir().unwrap();
    let user = temp.path().join("user-config.toml");
    let _redirect = redirect_user_config(user.clone());
    let work = WorkDir::new(temp.path()).unwrap();
    work.initialize().unwrap();
    let config = work.root().join("config.toml");
    let standard = spec("models.standard_code_reviewer_model").unwrap();
    for (extra, expected, explicit) in [
        ("", "sonnet", false),
        (r#"standard_code_reviewer_model = "haiku""#, "haiku", true),
        ("", "sonnet", false),
    ] {
        std::fs::write(
            &config,
            format!("[models]\ncode_reviewer_model = \"sonnet\"\n{extra}\n"),
        )
        .unwrap();
        let workspace = Workspace::open(temp.path()).unwrap().unwrap();
        assert_eq!(workspace.value_of(standard).unwrap().to_string(), expected);
        assert!(workspace.shadows(standard));
        assert_eq!(workspace.has_key(standard), explicit);
    }
    std::fs::write(user, "[models]\nstandard_code_reviewer_model = \"fable\"\n").unwrap();
    let workspace = Workspace::open(temp.path()).unwrap().unwrap();
    assert_eq!(workspace.value_of(standard).unwrap().to_string(), "fable");
    assert!(!workspace.shadows(standard));
    assert!(!workspace.has_key(standard));
}

#[test]
fn lenient_parse_drops_one_invalid_key_and_applies_the_rest() {
    let (config, problems) = parse_document_lenient(
        "[update]\ncheck_interval_hours = 6\n[pressure]\ncodex_model = \"nonexistent-model\"\nrounds = 4\n",
    )
    .unwrap();
    assert_eq!(config.update_check_interval_hours(), 6);
    assert_eq!(config.pressure_rounds(), 4);
    assert_eq!(
        config.pressure_codex_model(),
        UserConfig::default().pressure_codex_model()
    );
    assert_eq!(
        problems,
        vec![ConfigProblem {
            key: "pressure.codex_model".to_owned(),
            message: format!(
                "\"nonexistent-model\" is not one of the expected values: {}",
                crate::codex::CODEX_MODELS.join(", ")
            ),
        }]
    );
}

#[test]
fn lenient_parse_collects_one_problem_per_bad_key_across_sections() {
    let (config, problems) = parse_document_lenient(
        "[models]\nstandard_effort = \"carrier-pigeon\"\n[context]\nceiling_tokens = \"nope\"\n[update]\ncheck = false\n",
    )
    .unwrap();
    assert!(!config.update_check());
    let keys: Vec<_> = problems
        .iter()
        .map(|problem| problem.key.as_str())
        .collect();
    assert_eq!(keys, ["context.ceiling_tokens", "models.standard_effort"]);
    assert_eq!(problems[0].message, "expected an integer, found string");
    assert!(problems[1]
        .message
        .starts_with("\"carrier-pigeon\" is not one of the expected values: "));
}

#[test]
fn lenient_parse_flags_a_wrong_type_and_an_out_of_range_number() {
    let (config, problems) = parse_document_lenient(
        "[update]\ncheck = 1\ncheck_interval_hours = -3\n[plan]\nsandbox = false\n",
    )
    .unwrap();
    assert_eq!(config.update_check_interval_hours(), 24);
    assert!(config.update_check());
    assert!(!config.plan_sandbox());
    assert_eq!(problems[0].message, "expected a bool, found integer");
    assert_eq!(problems[1].message, "-3 is out of range for a u32");
}

#[test]
fn lenient_parse_of_invalid_toml_is_still_an_error() {
    assert!(parse_document_lenient("[update\ncheck = true\n").is_err());
}
