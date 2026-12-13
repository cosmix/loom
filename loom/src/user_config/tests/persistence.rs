//! Coverage for the file-backed seams: `set_in`, `unset_in`, and the two
//! `UserConfig::load*` entry points. Every test here builds against a temp
//! file path (`set_in`/`unset_in`) or installs a `redirect_user_config`
//! guard (`load`/`load_strict`) — never the real `$HOME` — so the suite
//! stays deterministic under parallel execution.

use super::super::*;
use keys::spec;

#[test]
fn set_in_preserves_comments_and_unknown_keys() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(
        &path,
        "# a comment worth keeping\n[plan]\nsummary_backend = \"claude\"\nsome_future_key = \"kept\"\n",
    )
    .unwrap();

    set_in(
        &path,
        spec("plan.summary_backend").unwrap(),
        ConfigValue::Text("codex".to_string()),
    )
    .unwrap();

    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.contains("# a comment worth keeping"), "{after}");
    assert!(after.contains("some_future_key = \"kept\""), "{after}");
    assert!(after.contains("summary_backend = \"codex\""), "{after}");
}

#[test]
fn load_over_a_malformed_file_yields_all_defaults_without_panicking() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "[update]\ncheck = \"nope\"\n").unwrap();
    let _guard = redirect_user_config(path);

    // Must not panic, and must resolve every key to its built-in default —
    // a broken user config must never take down `loom run`.
    assert_eq!(UserConfig::load(), UserConfig::default());
}

#[test]
fn load_strict_over_syntactically_invalid_toml_retains_the_parse_position() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    // A missing closing bracket is a genuine TOML syntax error, not merely a
    // type mismatch, so toml_edit's own parser reports a line/column.
    std::fs::write(&path, "[update\ncheck = true\n").unwrap();
    let _guard = redirect_user_config(path.clone());

    let err = UserConfig::load_strict().unwrap_err();
    let rendered = format!("{err:?}");
    assert!(
        rendered.contains(&path.display().to_string()),
        "error should name the config file path: {rendered}"
    );
    assert!(
        rendered.to_lowercase().contains("line"),
        "error should retain toml_edit's parse position: {rendered}"
    );
}

#[test]
fn set_in_creates_an_absent_section() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    // File does not exist yet - `set_in` creates it and the section.

    set_in(
        &path,
        spec("context.ceiling_tokens").unwrap(),
        ConfigValue::Number(70000),
    )
    .unwrap();

    let config = parse_document(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(config.context_ceiling_tokens(), 70000);
}

#[test]
fn unset_in_removes_the_key_and_reverts_to_the_built_in() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    set_in(
        &path,
        spec("context.ceiling_tokens").unwrap(),
        ConfigValue::Number(70000),
    )
    .unwrap();

    let (old, new) = unset_in(&path, spec("context.ceiling_tokens").unwrap()).unwrap();

    assert_eq!(old, ConfigValue::Number(70000));
    assert_eq!(new, ConfigValue::Number(DEFAULT_CONTEXT_CEILING_TOKENS));
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(!after.contains("ceiling_tokens"), "{after}");
    let config = parse_document(&after).unwrap();
    assert_eq!(config.context_ceiling_tokens_set(), None);
}

#[test]
fn unset_in_leaves_comments_and_unrelated_keys() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(
        &path,
        "# a comment worth keeping\n[plan]\nsummary_backend = \"codex\"\nsome_future_key = \"kept\"\n\n[update]\ncheck = false\n",
    )
    .unwrap();

    unset_in(&path, spec("plan.summary_backend").unwrap()).unwrap();

    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.contains("# a comment worth keeping"), "{after}");
    assert!(after.contains("some_future_key = \"kept\""), "{after}");
    assert!(after.contains("check = false"), "{after}");
    assert!(!after.contains("summary_backend"), "{after}");
}

/// Unlike the workspace config, this file resolves key by key, so an emptied
/// section changes nothing an operator can observe - and removing it would
/// discard the comments attached to its header.
#[test]
fn unset_in_keeps_an_emptied_section() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(
        &path,
        "# why this section exists\n[update]\ncheck = false\n",
    )
    .unwrap();

    let (old, new) = unset_in(&path, spec("update.check").unwrap()).unwrap();

    assert_eq!(old, ConfigValue::Bool(false));
    assert_eq!(new, ConfigValue::Bool(true));
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.contains("[update]"), "{after}");
    assert!(after.contains("# why this section exists"), "{after}");
    assert!(!parse_document(&after).unwrap().update_check.is_some());
}

#[test]
fn unset_in_is_a_no_op_for_a_key_that_was_never_set() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    // Neither the file nor the section exists.

    let (old, new) = unset_in(&path, spec("pressure.claude_model").unwrap()).unwrap();

    assert_eq!(
        old,
        ConfigValue::Text(crate::claude::DEFAULT_PRESSURE_CLAUDE_MODEL.to_string())
    );
    assert_eq!(
        new,
        ConfigValue::Text(crate::claude::DEFAULT_PRESSURE_CLAUDE_MODEL.to_string())
    );
    assert!(!std::fs::read_to_string(&path).unwrap().contains("pressure"));
}

#[test]
fn unset_refuses_an_unparseable_file_rather_than_rewriting_it() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "[update\ncheck = false\n").unwrap();

    let error = unset_in(&path, spec("update.check").unwrap()).unwrap_err();

    assert!(
        format!("{error:?}").contains("refusing to rewrite"),
        "{error:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[update\ncheck = false\n"
    );
}

fn write_redirected(text: &str) -> (tempfile::TempDir, std::path::PathBuf, UserConfigRedirect) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    let guard = redirect_user_config(path.clone());
    (temp, path, guard)
}

#[test]
fn load_keeps_every_valid_key_when_one_key_is_invalid() {
    let (_temp, _path, _guard) = write_redirected(
        "[update]\ncheck_interval_hours = 6\n[pressure]\ncodex_model = \"nonexistent-model\"\nrounds = 4\n",
    );
    let config = UserConfig::load();
    assert_eq!(config.update_check_interval_hours(), 6);
    assert_eq!(config.pressure_rounds(), 4);
    assert_eq!(
        config.pressure_codex_model(),
        UserConfig::default().pressure_codex_model()
    );
}

#[test]
fn load_strict_over_a_type_mismatched_file_reports_the_problem_and_keeps_the_rest() {
    let (_temp, path, _guard) =
        write_redirected("[update]\ncheck = \"nope\"\ncheck_interval_hours = 6\n");

    let config = UserConfig::load_strict().unwrap();
    assert!(config.update_check());
    assert_eq!(config.update_check_interval_hours(), 6);

    let loaded = load_reporting().unwrap();
    assert_eq!(
        loaded.problems,
        vec![ConfigProblem {
            key: "update.check".to_owned(),
            message: "expected a bool, found string".to_owned(),
        }]
    );
    assert_eq!(
        loaded.warnings(),
        vec![format!(
            "warning: {}: update.check: expected a bool, found string; the key is ignored",
            path.display()
        )]
    );
}

#[test]
fn load_over_a_file_that_is_not_toml_yields_all_defaults() {
    let (_temp, _path, _guard) = write_redirected("[update\ncheck_interval_hours = 6\n");
    assert_eq!(UserConfig::load(), UserConfig::default());
}
