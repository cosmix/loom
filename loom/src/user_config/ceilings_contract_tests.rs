//! Contract `check-commands-key-resolves-project-over-user`: `ceilings.check_commands`
//! takes the project file's value over the user file's, the user file's over the
//! default of 4, and a value the registry refuses counts as not set. The key's
//! bounds are 1 to 256, the bound the check-slot pool enforces.

use std::path::Path;

use crate::user_config::ceilings::{check_commands_in_force, MAX_CHECK_COMMANDS};
use crate::user_config::keys::{number_max, number_min, spec, KEYS};
use crate::user_config::{redirect_user_config, ConfigValue, UserConfig};

const KEY: &str = "ceilings.check_commands";
const USER_SIX: &str = "[ceilings]\ncheck_commands = 6\n";

/// One state of the two files. `None` means the file is absent.
struct Step {
    case: &'static str,
    /// Full text of the user file.
    user: Option<&'static str>,
    /// Full text of the project file (`<work_dir>/config.toml`).
    project: Option<&'static str>,
    /// What `UserConfig::load().ceiling_check_commands()` reports.
    user_tier: u32,
    /// What `check_commands_in_force` reports for the project.
    in_force: usize,
}

const STEPS: &[Step] = &[
    Step {
        case: "no files",
        user: None,
        project: None,
        user_tier: 4,
        in_force: 4,
    },
    Step {
        case: "user 6, no project",
        user: Some(USER_SIX),
        project: None,
        user_tier: 6,
        in_force: 6,
    },
    Step {
        case: "user 6, project 2",
        user: Some(USER_SIX),
        project: Some("[ceilings]\ncheck_commands = 2\n"),
        user_tier: 6,
        in_force: 2,
    },
    Step {
        case: "user 6, project 256",
        user: Some(USER_SIX),
        project: Some("[ceilings]\ncheck_commands = 256\n"),
        user_tier: 6,
        in_force: 256,
    },
    Step {
        case: "user 6, project 0",
        user: Some(USER_SIX),
        project: Some("[ceilings]\ncheck_commands = 0\n"),
        user_tier: 6,
        in_force: 6,
    },
    Step {
        case: "user 6, project 257",
        user: Some(USER_SIX),
        project: Some("[ceilings]\ncheck_commands = 257\n"),
        user_tier: 6,
        in_force: 6,
    },
    Step {
        case: "user 6, project of the wrong type",
        user: Some(USER_SIX),
        project: Some("[ceilings]\ncheck_commands = \"six\"\n"),
        user_tier: 6,
        in_force: 6,
    },
    Step {
        case: "user 6, unparsable project file",
        user: Some(USER_SIX),
        project: Some("[ceilings\n"),
        user_tier: 6,
        in_force: 6,
    },
    Step {
        case: "unparsable project file, no user value",
        user: None,
        project: Some("[ceilings\n"),
        user_tier: 4,
        in_force: 4,
    },
];

/// Writes `body` to `path`, or removes the file when `body` is `None`.
fn set_file(path: &Path, body: Option<&str>) {
    match body {
        Some(text) => std::fs::write(path, text).expect("write a config file"),
        None => {
            if let Err(error) = std::fs::remove_file(path) {
                assert_eq!(
                    error.kind(),
                    std::io::ErrorKind::NotFound,
                    "remove {}",
                    path.display()
                );
            }
        }
    }
}

/// The registry's bounds for the key: minimum 1, maximum 256 (the constant the
/// pool enforces), and the key is the last entry of `KEYS`.
fn assert_key_bounds() {
    let key = spec(KEY).expect("ceilings.check_commands must be a registered key");
    for refused in ["0", "257"] {
        let error = key
            .parse(refused)
            .expect_err("the registry must refuse this value");
        assert!(
            error.to_string().contains(KEY),
            "{refused}: the refusal must name the key, got {error}"
        );
    }
    assert_eq!(
        key.parse("1").unwrap(),
        ConfigValue::Number(1),
        "1 is the minimum and must parse"
    );
    assert_eq!(
        key.parse("256").unwrap(),
        ConfigValue::Number(256),
        "256 is the maximum and must parse"
    );
    assert_eq!(number_min(KEY), 1, "the minimum of the key must be 1");
    assert_eq!(number_max(KEY), 256, "the maximum of the key must be 256");
    assert_eq!(
        number_max(KEY),
        MAX_CHECK_COMMANDS,
        "the maximum must be the bound the pool enforces"
    );
    assert_eq!(
        KEYS.last().map(|key| key.name),
        Some(KEY),
        "ceilings.check_commands must be the last key of the registry"
    );
}

#[test]
fn check_commands_key_resolves_project_over_user() {
    let user_dir = tempfile::tempdir().unwrap();
    let work_dir = tempfile::tempdir().unwrap();
    let user_file = user_dir.path().join("config.toml");
    let project_file = work_dir.path().join("config.toml");
    let _redirect = redirect_user_config(user_file.clone());
    for step in STEPS {
        set_file(&user_file, step.user);
        set_file(&project_file, step.project);
        assert_eq!(
            check_commands_in_force(work_dir.path()),
            step.in_force,
            "case {:?}: the value in force for the project",
            step.case
        );
        assert_eq!(
            UserConfig::load().ceiling_check_commands(),
            step.user_tier,
            "case {:?}: the user tier alone, read without any reload",
            step.case
        );
    }
    assert_key_bounds();
}
