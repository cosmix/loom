use std::path::Path;

use super::keys::{spec, KEYS};
use super::workspace::{self, Workspace};
use super::{
    load_reporting, parse_document_lenient, redirect_user_config, set, ConfigValue, Origin,
    UserConfig,
};

const WORKER_KEYS: [&str; 3] = [
    "ceilings.claude_workers",
    "ceilings.codex_workers",
    "ceilings.agy_workers",
];
const SHIFT_KEY: &str = "ceilings.shift_percent";
const NATIVE_KEYS: [&str; 2] = ["native.codex_subagents", "native.agy_subagents"];

#[test]
fn each_new_key_has_its_default() {
    let config = UserConfig::default();
    for (name, value) in WORKER_KEYS
        .map(|name| (name, ConfigValue::Number(0)))
        .into_iter()
        .chain([(SHIFT_KEY, ConfigValue::Number(75))])
        .chain(NATIVE_KEYS.map(|name| (name, ConfigValue::Bool(true))))
    {
        assert_eq!(
            config.value_of(spec(name).unwrap()),
            (value, Origin::Default),
            "{name}"
        );
    }
}

#[test]
fn each_new_key_parses() {
    let (config, problems) = parse_document_lenient(concat!(
        "[ceilings]\nclaude_workers = 3\ncodex_workers = 4\nagy_workers = 5\nshift_percent = 60\n",
        "[native]\ncodex_subagents = false\nagy_subagents = false\n",
    ))
    .unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    for (name, raw, value) in [
        (WORKER_KEYS[0], "3", ConfigValue::Number(3)),
        (WORKER_KEYS[1], "4", ConfigValue::Number(4)),
        (WORKER_KEYS[2], "5", ConfigValue::Number(5)),
        (SHIFT_KEY, "60", ConfigValue::Number(60)),
        (NATIVE_KEYS[0], "false", ConfigValue::Bool(false)),
        (NATIVE_KEYS[1], "false", ConfigValue::Bool(false)),
    ] {
        let key = spec(name).unwrap();
        assert_eq!(key.parse(raw).unwrap(), value, "{name}");
        assert_eq!(config.value_of(key), (value, Origin::Set), "{name}");
    }
}

#[test]
fn check_commands_stays_the_last_key() {
    assert_eq!(KEYS.last().unwrap().name, "ceilings.check_commands");
}

#[test]
fn shift_percent_refuses_0_and_101_and_accepts_1_and_100() {
    let key = spec(SHIFT_KEY).unwrap();
    for number in [0, 1, 100, 101] {
        let parsed = key.parse(&number.to_string());
        let (config, problems) =
            parse_document_lenient(&format!("[ceilings]\nshift_percent = {number}\n")).unwrap();
        if (1..=100).contains(&number) {
            assert_eq!(parsed.unwrap(), ConfigValue::Number(number));
            assert!(problems.is_empty(), "{problems:?}");
            assert_eq!(config.ceilings_shift_percent(), number);
        } else {
            assert!(parsed.unwrap_err().to_string().contains(SHIFT_KEY));
            assert_eq!(problems.len(), 1);
            assert_eq!(problems[0].key, SHIFT_KEY);
            assert_eq!(config.ceilings_shift_percent(), 75);
        }
    }
}

#[test]
fn a_negative_worker_count_is_refused() {
    for name in WORKER_KEYS {
        let key = spec(name).unwrap();
        assert!(key.parse("-1").unwrap_err().to_string().contains(name));
        assert_eq!(key.parse("0").unwrap(), ConfigValue::Number(0));
        let (config, problems) =
            parse_document_lenient(&format!("[ceilings]\n{} = -1\n", key.field)).unwrap();
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].key, name);
        assert_eq!(
            config.value_of(key),
            (ConfigValue::Number(0), Origin::Default)
        );
    }
}

#[test]
fn the_native_keys_are_user_tier_only() {
    let doc = "[native]\ncodex_subagents = false\nagy_subagents = false\n"
        .parse()
        .unwrap();
    let workspace = Workspace::from_document(Path::new("."), &doc).unwrap();
    for name in NATIVE_KEYS {
        let key = spec(name).unwrap();
        assert!(!workspace::backs(key), "{name}");
        assert!(!workspace.has_key(key), "{name}");
        assert!(workspace.value_of(key).is_err(), "{name}");
    }
}

#[test]
fn the_ceiling_keys_are_project_scoped() {
    let doc = concat!(
        "[ceilings]\nclaude_workers = 0\ncodex_workers = 3\n",
        "agy_workers = 4\nshift_percent = 100\n",
    )
    .parse()
    .unwrap();
    let workspace = Workspace::from_document(Path::new("."), &doc).unwrap();
    for (name, expected) in WORKER_KEYS
        .into_iter()
        .chain([SHIFT_KEY])
        .zip([0, 3, 4, 100])
    {
        let key = spec(name).unwrap();
        assert!(workspace::backs(key), "{name}");
        assert!(workspace.shadows(key), "{name}");
        assert_eq!(
            workspace.value_of(key).unwrap(),
            ConfigValue::Number(expected)
        );
    }
}

#[test]
fn the_native_keys_round_trip() {
    for (index, name) in NATIVE_KEYS.into_iter().enumerate() {
        let dir = tempfile::tempdir().unwrap();
        let _redirect = redirect_user_config(dir.path().join("config.toml"));
        let key = spec(name).unwrap();
        let other = spec(NATIVE_KEYS[1 - index]).unwrap();

        set(key, ConfigValue::Bool(false)).unwrap();
        let loaded = load_reporting().unwrap();
        assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
        let config = loaded.config;
        assert_eq!(config.native_codex_subagents(), index != 0, "{name}");
        assert_eq!(config.native_agy_subagents(), index != 1, "{name}");
        assert_eq!(
            config.value_of(key),
            (ConfigValue::Bool(false), Origin::Set)
        );
        assert_eq!(
            config.value_of(other),
            (ConfigValue::Bool(true), Origin::Default)
        );

        let printed: toml::Table = config.to_toml_string().parse().unwrap();
        let native = printed.get("native").unwrap();
        assert_eq!(native.get(key.field).unwrap().as_bool(), Some(false));
        assert_eq!(native.get(other.field).unwrap().as_bool(), Some(true));
    }
}
