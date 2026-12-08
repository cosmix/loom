use super::*;
use keys::{spec, ValueKind};
use keys_hosted::{is_operator_key, HOSTED_KEYS};

// Field, rendered default, and one explicit value per hosted setting.
const HOSTED_CASES: &[(&str, &str, &str)] = &[
    ("host", "", "::1"),
    ("port", "7272", "0"),
    ("public_url", "", "https://planner.example.com"),
    ("provider", "none", "entra-app-proxy"),
    ("identity", "headers", "assertion"),
    ("assertion_header", "", "X-Assertion"),
    ("key_source", "", "file:keys.json"),
    ("id_field", "", "sub"),
    ("name_field", "", "name"),
    ("email_field", "", "email"),
    ("avatar_field", "", "picture"),
    ("groups_field", "", "groups"),
    ("trusted_proxies", "", "10.0.0.0/8, ::1"),
    ("sign_out_url", "", "https://planner.example.com/out"),
    ("repository", "", "/srv/project"),
    ("runtime_dir", "", "/srv/loom"),
    ("superowners", "", "ada,bo@example.com"),
    ("version_pause_secs", "45", "60"),
    ("inbox_read_days", "30", "14"),
    ("claude_turns", "4", "6"),
    ("web_fetch_mode", "ask", "listed"),
    ("web_fetch_hosts", "", "example.com,example.org"),
    ("summaries_auto", "true", "false"),
];

#[test]
fn test_hosted_keys_resolve_defaults_and_explicit_values() {
    let defaults = UserConfig::default();
    assert_eq!(HOSTED_CASES.len(), HOSTED_KEYS.len());
    for (field, default, raw) in HOSTED_CASES {
        let key = spec(&format!("plan.{field}")).unwrap();
        assert_eq!(key.section, "plan");
        assert_eq!(key.field, *field);
        assert!(is_operator_key(key), "{}", key.name);
        assert_eq!(
            defaults.value_of(key),
            (key.parse(default).unwrap(), Origin::Default),
            "{}",
            key.name
        );
        let value = key.parse(raw).unwrap();
        let doc = format!("[plan]\n{field} = {}\n", value.to_toml_literal());
        assert_eq!(
            parse_document(&doc).unwrap().value_of(key),
            (value, Origin::Set),
            "{}",
            key.name
        );
    }
    assert!(!is_operator_key(spec("plan.sandbox").unwrap()));
}

#[test]
fn test_web_fetch_mode_only_parses_through_the_key_spec() {
    let key = spec("plan.web_fetch_mode").unwrap();
    let value = key.parse("only").unwrap();
    let doc = format!("[plan]\nweb_fetch_mode = {}\n", value.to_toml_literal());
    assert_eq!(
        parse_document(&doc).unwrap().value_of(key),
        (value, Origin::Set)
    );
    assert!(key.parse("sometimes").is_err());
}

#[test]
fn test_hosted_keys_reject_wrong_toml_types() {
    for key in HOSTED_KEYS {
        let doc = format!("[plan]\n{} = []\n", key.field);
        let error = parse_document(&doc).unwrap_err().to_string();
        assert!(error.contains(key.name), "{error}");
    }
}

#[test]
fn test_empty_hosted_strings_resolve_as_unset() {
    for key in HOSTED_KEYS
        .iter()
        .filter(|key| key.kind == ValueKind::String)
    {
        let doc = format!("[plan]\n{} = \"\"\n", key.field);
        let config = parse_document(&doc).unwrap();
        assert_eq!(
            config.value_of(key),
            (ConfigValue::Text(String::new()), Origin::Default),
            "{}",
            key.name
        );
    }
}

#[test]
fn test_setting_an_empty_hosted_string_removes_only_that_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let _redirect = redirect_user_config(path.clone());
    let key = spec("plan.public_url").unwrap();
    let original = "https://planner.example.com";
    let doc =
        format!("[plan]\npublic_url = \"{original}\"\n# Keep this setting\nclaude_turns = 6\n");
    std::fs::write(&path, doc).unwrap();
    let empty = key.parse("").unwrap();
    assert_eq!(
        set_in(&path, key, empty.clone()).unwrap(),
        (key.parse(original).unwrap(), empty.clone())
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[plan]\n# Keep this setting\nclaude_turns = 6\n"
    );
    assert_eq!(
        UserConfig::load_strict().unwrap().value_of(key),
        (empty, Origin::Default)
    );
}

#[test]
fn test_read_user_toml_leaves_key_validation_to_the_caller() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let _redirect = redirect_user_config(path.clone());
    assert!(read_user_toml().unwrap().is_none());
    std::fs::write(&path, "[plan]\nclaude_turns = \"six\"\n").unwrap();
    let doc = read_user_toml().unwrap().unwrap();
    assert_eq!(doc["plan"]["claude_turns"].as_str(), Some("six"));
    std::fs::write(&path, "[plan\n").unwrap();
    let error = read_user_toml().unwrap_err().to_string();
    assert!(error.contains(&path.display().to_string()), "{error}");
}

#[test]
fn summary_keys_resolve_defaults_with_default_origin() {
    let config = UserConfig::default();

    for (key, expected) in [
        ("plan.summary_backend", "claude"),
        ("plan.summary_codex_model", "gpt-6.1-terra"),
        ("plan.summary_codex_effort", "high"),
    ] {
        let (value, origin) = config.value_of(spec(key).unwrap());
        assert_eq!(value, ConfigValue::Text(expected.to_string()), "{key}");
        assert_eq!(origin, Origin::Default, "{key}");
    }
}

#[test]
fn summary_keys_resolve_document_values_with_set_origin() {
    let config = parse_document(
        "[plan]\nsummary_backend = \"codex\"\n\
         summary_codex_model = \"gpt-6.2-sol\"\nsummary_codex_effort = \"xhigh\"\n",
    )
    .unwrap();

    for (key, expected) in [
        ("plan.summary_backend", "codex"),
        ("plan.summary_codex_model", "gpt-6.2-sol"),
        ("plan.summary_codex_effort", "xhigh"),
    ] {
        let (value, origin) = config.value_of(spec(key).unwrap());
        assert_eq!(value, ConfigValue::Text(expected.to_string()), "{key}");
        assert_eq!(origin, Origin::Set, "{key}");
    }
}

#[test]
fn summary_keys_parse_valid_values_and_reject_unknown_variants() {
    for (key, valid) in [
        ("plan.summary_backend", "codex"),
        ("plan.summary_codex_model", "gpt-6.2-sol"),
        ("plan.summary_codex_effort", "xhigh"),
    ] {
        let key_spec = spec(key).unwrap();
        assert_eq!(
            key_spec.parse(valid).unwrap(),
            ConfigValue::Text(valid.to_string()),
            "{key}"
        );
        let err = key_spec.parse("bogus").unwrap_err().to_string();
        assert!(err.contains(key), "{err}");
        assert!(err.contains("bogus"), "{err}");
    }
}

#[test]
fn findings_sort_key_defaults_to_auto_and_accepts_only_its_three_modes() {
    let key = spec("plan.findings_sort").unwrap();
    assert_eq!(
        UserConfig::default().value_of(key),
        (ConfigValue::Text("auto".to_string()), Origin::Default)
    );
    for mode in ["auto", "manual", "off"] {
        assert_eq!(
            key.parse(mode).unwrap(),
            ConfigValue::Text(mode.to_string())
        );
        let config = parse_document(&format!("[plan]\nfindings_sort = \"{mode}\"\n")).unwrap();
        assert_eq!(config.plan_findings_sort(), mode);
        assert_eq!(config.value_of(key).1, Origin::Set);
    }
    let error = key.parse("bogus").unwrap_err().to_string();
    assert!(
        error.contains("plan.findings_sort") && error.contains("bogus"),
        "{error}"
    );
}

#[test]
fn sandbox_key_resolves_default_and_set_values_with_their_origin() {
    let key = spec("plan.sandbox").unwrap();
    assert_eq!(key.kind, keys::ValueKind::Bool);
    assert_eq!(
        UserConfig::default().value_of(key),
        (ConfigValue::Bool(true), Origin::Default)
    );
    let off = parse_document("[plan]\nsandbox = false\n").unwrap();
    assert_eq!(off.value_of(key), (ConfigValue::Bool(false), Origin::Set));
}

#[test]
fn sandbox_key_parses_booleans_and_rejects_other_text() {
    let key = spec("plan.sandbox").unwrap();
    assert_eq!(key.parse("false").unwrap(), ConfigValue::Bool(false));
    assert_eq!(key.parse("true").unwrap(), ConfigValue::Bool(true));
    let error = key.parse("bogus").unwrap_err().to_string();
    assert!(
        error.contains("plan.sandbox") && error.contains("bogus"),
        "{error}"
    );
}
