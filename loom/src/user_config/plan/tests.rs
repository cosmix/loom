use super::*;
use crate::user_config::parse_document;

#[test]
fn defaults_are_used_for_unset_plan_values() {
    let config = UserConfig::default();
    assert_eq!(config.plan_document_summary_model(), "haiku");
    assert_eq!(config.plan_document_summary_effort(), "high");
    assert_eq!(config.plan_overview_model(), "haiku");
    assert_eq!(config.plan_overview_effort(), "high");
    assert_eq!(config.plan_summary_backend(), "claude");
    assert_eq!(config.plan_summary_codex_model(), "gpt-6.1-terra");
    assert_eq!(config.plan_summary_codex_effort(), "high");
    assert!(config.plan_sandbox());
}

#[test]
fn the_sandbox_switch_reads_the_plan_table() {
    for (text, expected) in [("false", false), ("true", true)] {
        let config = parse_document(&format!("[plan]\nsandbox = {text}\n")).unwrap();
        assert_eq!(config.plan_sandbox(), expected);
    }
    let error = parse_document("[plan]\nsandbox = \"off\"\n").unwrap_err();
    assert!(error.to_string().contains("plan.sandbox"), "{error}");
}

#[test]
fn set_plan_values_are_returned() {
    let config = parse_document(
        "[plan]\ndocument_summary_model = \"opus\"\ndocument_summary_effort = \"low\"\n\
         overview_model = \"sonnet\"\noverview_effort = \"medium\"\n",
    )
    .unwrap();
    assert_eq!(config.plan_document_summary_model(), "opus");
    assert_eq!(config.plan_document_summary_effort(), "low");
    assert_eq!(config.plan_overview_model(), "sonnet");
    assert_eq!(config.plan_overview_effort(), "medium");
}

#[test]
fn unknown_plan_variants_name_the_key() {
    for key in [
        "document_summary_model",
        "document_summary_effort",
        "overview_model",
        "overview_effort",
    ] {
        let text = format!("[plan]\n{key} = \"invalid-variant\"\n");
        let error = parse_document(&text).unwrap_err().to_string();
        assert!(error.contains(&format!("plan.{key}")), "{error}");
        assert!(error.contains("invalid-variant"), "{error}");
    }
}

#[test]
fn plan_toml_lists_all_resolved_keys() {
    let rendered = UserConfig::default().plan_toml();
    assert_eq!(
        rendered,
        r#"[plan]
document_summary_model = "haiku"
document_summary_effort = "high"
overview_model = "haiku"
overview_effort = "high"
summary_backend = "claude"
summary_codex_model = "gpt-6.1-terra"
summary_codex_effort = "high"
spec_authoring_model = "opus"
spec_authoring_effort = "medium"
plan_authoring_model = "opus"
plan_authoring_effort = "medium"
sandbox = true
findings_sort = "auto"
host = ""
port = 7272
public_url = ""
provider = "none"
identity = "headers"
assertion_header = ""
key_source = ""
id_field = ""
name_field = ""
email_field = ""
avatar_field = ""
groups_field = ""
trusted_proxies = ""
sign_out_url = ""
repository = ""
runtime_dir = ""
superowners = ""
version_pause_secs = 45
inbox_read_days = 30
claude_turns = 4
web_fetch_mode = "ask"
web_fetch_hosts = ""
summaries_auto = true
"#
    );
}
