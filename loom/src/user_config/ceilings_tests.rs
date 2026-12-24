//! Unit tests for `[ceilings]` (`ceilings.check_commands`): defaults, user
//! and project precedence, bounds enforcement, unreadable files, registry
//! placement and TOML rendering.

use std::path::PathBuf;

use tempfile::TempDir;

use super::ceilings::{check_commands_in_force, DEFAULT_CHECK_COMMANDS, MAX_CHECK_COMMANDS};
use super::keys::{number_max, number_min, spec, KEYS};
use super::{parse_document, redirect_user_config, ConfigValue, UserConfig, UserConfigRedirect};

const KEY: &str = "ceilings.check_commands";

struct Env {
    _user_dir: TempDir,
    work_dir: TempDir,
    user_file: PathBuf,
    project_file: PathBuf,
    _redirect: UserConfigRedirect,
}

impl Env {
    fn new() -> Self {
        let user_dir = tempfile::tempdir().unwrap();
        let work_dir = tempfile::tempdir().unwrap();
        let user_file = user_dir.path().join("config.toml");
        let project_file = work_dir.path().join("config.toml");
        let redirect = redirect_user_config(user_file.clone());
        Self {
            _user_dir: user_dir,
            work_dir,
            user_file,
            project_file,
            _redirect: redirect,
        }
    }

    fn write_user(&self, text: &str) {
        std::fs::write(&self.user_file, text).unwrap();
    }

    fn write_project(&self, text: &str) {
        std::fs::write(&self.project_file, text).unwrap();
    }
}

#[test]
fn the_default_is_four() {
    let env = Env::new();
    assert_eq!(DEFAULT_CHECK_COMMANDS, 4);
    assert_eq!(UserConfig::default().ceiling_check_commands(), 4);
    assert_eq!(check_commands_in_force(env.work_dir.path()), 4);
}

#[test]
fn a_user_value_applies() {
    let env = Env::new();
    env.write_user("[ceilings]\ncheck_commands = 6\n");
    assert_eq!(UserConfig::load().ceiling_check_commands(), 6);
    assert_eq!(check_commands_in_force(env.work_dir.path()), 6);
}

#[test]
fn the_project_value_wins_over_the_user_value() {
    let env = Env::new();
    env.write_user("[ceilings]\ncheck_commands = 6\n");
    env.write_project("[ceilings]\ncheck_commands = 2\n");
    assert_eq!(UserConfig::load().ceiling_check_commands(), 6);
    assert_eq!(check_commands_in_force(env.work_dir.path()), 2);
}

#[test]
fn a_project_value_of_zero_is_ignored() {
    let env = Env::new();
    env.write_user("[ceilings]\ncheck_commands = 6\n");
    env.write_project("[ceilings]\ncheck_commands = 0\n");
    assert_eq!(check_commands_in_force(env.work_dir.path()), 6);
}

#[test]
fn the_maximum_is_accepted_and_one_more_is_not() {
    let env = Env::new();
    let key = spec(KEY).unwrap();
    assert_eq!(MAX_CHECK_COMMANDS, 256);
    assert_eq!(key.parse("256").unwrap(), ConfigValue::Number(256));

    let err = key.parse("257").unwrap_err().to_string();
    assert!(err.contains(KEY), "{err}");
    assert!(err.contains("above the maximum of 256"), "{err}");

    let doc_err = parse_document("[ceilings]\ncheck_commands = 257\n")
        .unwrap_err()
        .to_string();
    assert!(doc_err.contains(KEY), "{doc_err}");
    assert!(doc_err.contains("above the maximum of 256"), "{doc_err}");

    env.write_user("[ceilings]\ncheck_commands = 256\n");
    assert_eq!(UserConfig::load().ceiling_check_commands(), 256);
    assert_eq!(check_commands_in_force(env.work_dir.path()), 256);

    env.write_user("[ceilings]\ncheck_commands = 257\n");
    assert_eq!(UserConfig::load().ceiling_check_commands(), 4);
    assert_eq!(check_commands_in_force(env.work_dir.path()), 4);

    env.write_user("[ceilings]\ncheck_commands = 6\n");
    env.write_project("[ceilings]\ncheck_commands = 256\n");
    assert_eq!(check_commands_in_force(env.work_dir.path()), 256);

    env.write_project("[ceilings]\ncheck_commands = 257\n");
    assert_eq!(check_commands_in_force(env.work_dir.path()), 6);
}

#[test]
fn an_unreadable_project_file_falls_back_to_the_user_value() {
    let env = Env::new();
    env.write_user("[ceilings]\ncheck_commands = 7\n");
    // A directory at config.toml makes read_to_string fail even under root.
    std::fs::create_dir(&env.project_file).unwrap();
    assert_eq!(check_commands_in_force(env.work_dir.path()), 7);
}

#[test]
fn the_result_is_never_below_one() {
    let env = Env::new();
    for (user, project) in [
        ("[ceilings]\ncheck_commands = 0\n", None),
        ("[ceilings]\ncheck_commands = -5\n", None),
        (
            "[ceilings]\ncheck_commands = 0\n",
            Some("[ceilings]\ncheck_commands = 0\n"),
        ),
        (
            "[ceilings]\ncheck_commands = 0\n",
            Some("[ceilings]\ncheck_commands = -1\n"),
        ),
    ] {
        env.write_user(user);
        if let Some(proj) = project {
            env.write_project(proj);
        }
        let value = check_commands_in_force(env.work_dir.path());
        assert!(value >= 1, "expected >= 1, got {value}");
        assert_eq!(value, 4);
    }
}

#[test]
fn the_key_is_registered_last_with_minimum_one() {
    let last = KEYS.last().expect("KEYS is non-empty");
    assert_eq!(last.name, KEY);
    assert_eq!(last.section, "ceilings");
    assert_eq!(last.field, "check_commands");
    assert_eq!(number_min(KEY), 1);
    assert_eq!(number_max(KEY), MAX_CHECK_COMMANDS);
}

#[test]
fn to_toml_string_renders_ceilings() {
    let default_toml = UserConfig::default().to_toml_string();
    let ceilings = &default_toml[default_toml.find("[ceilings]").unwrap()..];
    assert!(
        ceilings.starts_with(concat!(
            "[ceilings]\nagy_workers = 0\ncheck_commands = 4\nclaude_workers = 0\n",
            "codex_workers = 0\nmax_parallel = 6\nshift_percent = 75\n\n[context]\n",
        )),
        "{default_toml}"
    );

    let configured = parse_document("[ceilings]\ncheck_commands = 8\n").unwrap();
    let configured_toml = configured.to_toml_string();
    let ceilings = &configured_toml[configured_toml.find("[ceilings]").unwrap()..];
    assert!(
        ceilings.starts_with(concat!(
            "[ceilings]\nagy_workers = 0\ncheck_commands = 8\nclaude_workers = 0\n",
            "codex_workers = 0\nmax_parallel = 6\nshift_percent = 75\n\n[context]\n",
        )),
        "{configured_toml}"
    );
}

#[test]
fn stage_slots_resolve_flag_over_project_over_user_and_ignore_invalid_values() {
    let env = Env::new();
    let slots = |flag| super::ceilings::max_parallel_in_force(env.work_dir.path(), flag);
    assert_eq!(slots(None), 6);
    env.write_user("[ceilings]\nmax_parallel = 8\ncheck_commands = 2");
    assert_eq!(slots(None), 8);
    env.write_project("[ceilings]\nmax_parallel = 3");
    assert_eq!(slots(None), 3);
    assert_eq!(slots(Some(1)), 1);
    assert_eq!(check_commands_in_force(env.work_dir.path()), 2);
    env.write_project("[ceilings]\nmax_parallel = 0");
    assert_eq!(slots(None), 8);
    env.write_user("[ceilings]\nmax_parallel = -1");
    assert_eq!(slots(None), 6);
    assert!(spec("ceilings.max_parallel").unwrap().parse("0").is_err());
}
