use super::*;
use crate::user_config::{redirect_user_config, UserConfigRedirect};

// Every test here installs a `redirect_user_config` guard over a temp path,
// so a set/read round trip exercises the real read-modify-write behavior
// without ever touching the operator's `~/.loom/config.toml`.
fn redirect() -> (tempfile::TempDir, UserConfigRedirect) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let guard = redirect_user_config(path);
    (temp, guard)
}

#[test]
fn reading_a_key_with_no_file_present_yields_its_default() {
    let (_temp, _guard) = redirect();
    assert_eq!(print_key("update.check_interval_hours").unwrap(), "24\n");
}

#[test]
fn a_set_round_trips_through_a_subsequent_read() {
    let (_temp, _guard) = redirect();
    assert_eq!(
        set_key("update.check_interval_hours", "6").unwrap(),
        "update.check_interval_hours: 24 -> 6\n"
    );
    assert_eq!(print_key("update.check_interval_hours").unwrap(), "6\n");
}

#[test]
fn test_user_only_key_reads_despite_unparseable_project_config() {
    let (_user, _guard) = redirect();
    set_key("update.check_interval_hours", "6").unwrap();
    let project = tempfile::tempdir().unwrap();
    std::fs::write(project.path().join("config.toml"), "[planning").unwrap();
    let load_workspace = || {
        let doc = crate::fs::work_dir::read_config(project.path())?;
        Workspace::from_document(project.path(), &doc).map(Some)
    };

    assert_eq!(
        print_key_with_workspace("update.check_interval_hours", load_workspace).unwrap(),
        "6\n"
    );
    let error = print_key_with_workspace("plan.claude_turns", load_workspace).unwrap_err();
    assert!(error.to_string().contains("Failed to parse"));
}

#[test]
fn list_names_the_user_file_for_a_set_key_and_marks_defaults() {
    let (_temp, _guard) = redirect();
    set_key("update.check_interval_hours", "6").unwrap();

    let out = list().unwrap();
    let set_line = out
        .lines()
        .find(|line| line.starts_with("update.check_interval_hours"))
        .unwrap_or_else(|| panic!("missing update.check_interval_hours line in {out:?}"));
    assert!(
        set_line.ends_with("user: ~/.loom/config.toml"),
        "{set_line}"
    );

    let default_line = out
        .lines()
        .find(|line| line.starts_with("plan.summary_backend"))
        .unwrap_or_else(|| panic!("missing plan.summary_backend line in {out:?}"));
    assert!(default_line.ends_with("default"), "{default_line}");
}

#[test]
fn list_pads_the_origin_only_on_a_figure_row() {
    let rows = [
        (
            "check",
            "4".to_owned(),
            "default",
            Some("waited 312 s".to_owned()),
        ),
        ("other", "6".to_owned(), "user file", None),
        ("third", "8".to_owned(), "default", None),
    ];
    assert_eq!(
        render_list(&rows),
        "check  4  default    waited 312 s\nother  6  user file\nthird  8  default\n"
    );
}

#[test]
fn print_key_stays_the_bare_value_for_a_figure_key() {
    let (_temp, _guard) = redirect();
    assert_eq!(
        print_key_with_workspace("ceilings.check_commands", || Ok(None)).unwrap(),
        "4\n"
    );
}

#[test]
fn print_resolved_renders_every_key_with_a_set_value_applied() {
    let (_temp, _guard) = redirect();
    set_key("context.ceiling_tokens", "70000").unwrap();

    let out = print_resolved().unwrap();
    assert!(out.contains("ceiling_tokens = 70000"), "{out}");
    assert!(out.contains("[context]"), "{out}");
    assert!(!out.contains("[terminal]"), "{out}");
    assert!(out.contains("[update]"), "{out}");
}

#[test]
fn test_print_resolved_merges_project_settings_per_key() {
    let (temp, _guard) = redirect();
    set_key("plan.claude_turns", "3").unwrap();
    set_key("plan.public_url", "https://planner.example.com").unwrap();
    let user = UserConfig::load_strict().unwrap();
    let project = r#"
[planning]
claude_turns = 6
public_url = ""
[plan]
port = 9000
"#
    .parse()
    .unwrap();
    let workspace = Workspace::from_document(temp.path(), &project).unwrap();

    let output = resolved_toml(&user, Some(&workspace)).unwrap();
    let doc: toml::Value = toml::from_str(&output).unwrap();
    assert_eq!(doc["plan"]["claude_turns"].as_integer(), Some(6));
    assert_eq!(
        doc["plan"]["public_url"].as_str(),
        Some("https://planner.example.com")
    );
    assert_eq!(doc["plan"]["port"].as_integer(), Some(7272));
    assert!(doc.get("planning").is_none());
}

#[test]
fn test_project_flag_requires_a_key_and_value() {
    use clap::Parser;

    use crate::cli::Cli;

    assert!(Cli::try_parse_from(["loom", "config", "--project"]).is_err());
    for read_flag in ["--list", "--print"] {
        assert!(Cli::try_parse_from(["loom", "config", "--project", read_flag]).is_err());
    }
    let read = ["loom", "config", "--project", "-k", "plan.claude_turns"];
    assert!(Cli::try_parse_from(read).is_err());
    assert!(Cli::try_parse_from(read.into_iter().chain(["6"])).is_ok());
}

fn args(key: Option<&str>, list: bool, print: bool) -> ConfigArgs {
    ConfigArgs {
        key: key.map(str::to_string),
        value: None,
        list,
        print,
        project: false,
    }
}

/// `should_open_tui` is the gate `execute()` uses to decide between the
/// raw-mode TUI and the non-interactive branches: only a bare invocation (no
/// key, `--list`, or `--print`) at a real terminal opens it. Driving the
/// function directly, with the tty state as a parameter, covers every
/// combination without faking a terminal or risking the TUI launching inside
/// the test binary.
#[test]
fn should_open_tui_only_for_a_bare_invocation_at_a_tty() {
    assert!(should_open_tui(&args(None, false, false), true));

    assert!(!should_open_tui(&args(None, false, false), false));
    assert!(!should_open_tui(
        &args(Some("update.check_interval_hours"), false, false),
        true
    ));
    assert!(!should_open_tui(&args(None, true, false), true));
    assert!(!should_open_tui(&args(None, false, true), true));
}

#[test]
fn an_unknown_key_is_an_error_listing_the_valid_keys() {
    let (_temp, _guard) = redirect();
    let err = print_key("no.such.key").unwrap_err().to_string();
    assert!(err.contains("no.such.key"), "{err}");
    for key in keys::KEYS {
        assert!(err.contains(key.name), "missing {} in: {err}", key.name);
    }
}

#[test]
fn a_value_failing_its_key_type_is_an_error_naming_the_key() {
    let (_temp, _guard) = redirect();
    let err = set_key("update.check_interval_hours", "not-a-number")
        .unwrap_err()
        .to_string();
    assert!(err.contains("update.check_interval_hours"), "{err}");
}

/// The stage's headline invariant: a read must never create `~/.loom`. Every
/// other test in this file redirects into a directory that already exists,
/// which would let a directory-creating read pass silently. Redirecting into
/// a config path whose parent (`dotloom`) does not exist yet pins both
/// halves: `--list` and `-k <key>` create nothing, and only a set creates the
/// directory.
#[test]
fn a_read_never_creates_the_user_config_directory_only_a_set_does() {
    let temp = tempfile::tempdir().unwrap();
    let dotloom = temp.path().join("dotloom");
    let _guard = redirect_user_config(dotloom.join("config.toml"));

    list().unwrap();
    print_key("update.check_interval_hours").unwrap();
    assert!(
        !dotloom.exists(),
        "a read must not create the user config directory"
    );

    set_key("update.check_interval_hours", "6").unwrap();
    assert!(
        dotloom.exists(),
        "a set must create the user config directory"
    );
}

const BAD_MODEL_FILE: &str =
    "[pressure]\ncodex_model = \"nonexistent-model\"\n[update]\ncheck_interval_hours = 6\n";

fn write_bad_model_file(temp: &tempfile::TempDir) -> std::path::PathBuf {
    let path = temp.path().join("config.toml");
    std::fs::write(&path, BAD_MODEL_FILE).unwrap();
    path
}

#[test]
fn an_invalid_key_never_stops_list_or_get() {
    let (temp, _guard) = redirect();
    write_bad_model_file(&temp);

    assert_eq!(print_key("update.check_interval_hours").unwrap(), "6\n");
    let default = UserConfig::default()
        .value_of(keys::spec("pressure.codex_model").unwrap())
        .0;
    assert_eq!(
        print_key("pressure.codex_model").unwrap(),
        format!("{default}\n")
    );
    let out = list().unwrap();
    let line = out
        .lines()
        .find(|line| line.starts_with("pressure.codex_model"))
        .unwrap();
    assert!(line.ends_with("default"), "{line}");
    assert!(print_resolved()
        .unwrap()
        .contains("check_interval_hours = 6"));

    let loaded = load_reporting().unwrap();
    assert_eq!(
        loaded.warnings(),
        vec![format!(
            "warning: {}: pressure.codex_model: \"nonexistent-model\" is not one of the expected values: {}; the key is ignored",
            temp.path().join("config.toml").display(),
            crate::codex::CODEX_MODELS.join(", ")
        )]
    );
}

#[test]
fn set_on_another_key_leaves_the_invalid_line_and_set_on_the_bad_key_repairs_it() {
    let (temp, _guard) = redirect();
    let path = write_bad_model_file(&temp);

    set_key("update.check_interval_hours", "12").unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("codex_model = \"nonexistent-model\""),
        "{text}"
    );
    assert!(text.contains("check_interval_hours = 12"), "{text}");
    assert_eq!(load_reporting().unwrap().problems.len(), 1);

    let model = crate::codex::CODEX_MODELS[0];
    set_key("pressure.codex_model", model).unwrap();
    assert!(load_reporting().unwrap().problems.is_empty());
    assert_eq!(
        print_key("pressure.codex_model").unwrap(),
        format!("{model}\n")
    );
}

#[test]
fn unset_on_the_bad_key_removes_it() {
    let (temp, _guard) = redirect();
    let path = write_bad_model_file(&temp);

    crate::user_config::unset(keys::spec("pressure.codex_model").unwrap()).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("nonexistent-model"), "{text}");
    assert!(text.contains("check_interval_hours = 6"), "{text}");
}

#[test]
fn a_file_that_is_not_toml_still_fails_the_read_paths() {
    let (temp, _guard) = redirect();
    std::fs::write(temp.path().join("config.toml"), "[pressure\n").unwrap();
    let error = format!("{:#}", print_key("update.check").unwrap_err());
    assert!(error.contains("failed to parse"), "{error}");
}

#[test]
fn setting_ceilings_check_commands_to_zero_is_refused() {
    let (_temp, _guard) = redirect();
    let err = set_key("ceilings.check_commands", "0")
        .unwrap_err()
        .to_string();
    assert!(err.contains("ceilings.check_commands"), "{err}");
}
