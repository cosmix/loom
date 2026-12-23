//! Contract `each-key-parses-defaults-and-refuses-its-range`: each worker-ceiling
//! and native-subagent key parses through the registry, reads its own default from
//! an empty file and takes its own value from a file. Out-of-range values are
//! refused in both places, and the refusal names the key. A key wired to a
//! neighbour's getter fails here.

use crate::user_config::keys::spec;
use crate::user_config::{parse_document_lenient, ConfigValue, UserConfig};

/// One key under test. `text` is both the operator's raw value and the TOML
/// literal written to a file.
struct Case {
    key: &'static str,
    text: &'static str,
    default: ConfigValue,
    value: ConfigValue,
}

const CASES: &[Case] = &[
    Case {
        key: "ceilings.claude_workers",
        text: "3",
        default: ConfigValue::Number(0),
        value: ConfigValue::Number(3),
    },
    Case {
        key: "ceilings.codex_workers",
        text: "4",
        default: ConfigValue::Number(0),
        value: ConfigValue::Number(4),
    },
    Case {
        key: "ceilings.agy_workers",
        text: "5",
        default: ConfigValue::Number(0),
        value: ConfigValue::Number(5),
    },
    Case {
        key: "ceilings.shift_percent",
        text: "60",
        default: ConfigValue::Number(75),
        value: ConfigValue::Number(60),
    },
    Case {
        key: "native.codex_subagents",
        text: "false",
        default: ConfigValue::Bool(true),
        value: ConfigValue::Bool(false),
    },
    Case {
        key: "native.agy_subagents",
        text: "false",
        default: ConfigValue::Bool(true),
        value: ConfigValue::Bool(false),
    },
];

/// Keys whose value of zero is valid, the worker ceilings where zero means no ceiling.
const WORKER_KEYS: [&str; 3] = [
    "ceilings.claude_workers",
    "ceilings.codex_workers",
    "ceilings.agy_workers",
];

const SHIFT_KEY: &str = "ceilings.shift_percent";

/// Key and out-of-range text that both the registry and the file refuse.
const REFUSED: &[(&str, &str)] = &[
    ("ceilings.shift_percent", "0"),
    ("ceilings.shift_percent", "101"),
    ("ceilings.claude_workers", "-1"),
    ("ceilings.codex_workers", "-1"),
    ("ceilings.agy_workers", "-1"),
];

fn case_of(key: &str) -> &'static Case {
    CASES
        .iter()
        .find(|case| case.key == key)
        .unwrap_or_else(|| panic!("no case for {key}"))
}

fn getter(config: &UserConfig, key: &str) -> ConfigValue {
    match key {
        "ceilings.claude_workers" => ConfigValue::Number(config.ceilings_claude_workers()),
        "ceilings.codex_workers" => ConfigValue::Number(config.ceilings_codex_workers()),
        "ceilings.agy_workers" => ConfigValue::Number(config.ceilings_agy_workers()),
        "ceilings.shift_percent" => ConfigValue::Number(config.ceilings_shift_percent()),
        "native.codex_subagents" => ConfigValue::Bool(config.native_codex_subagents()),
        "native.agy_subagents" => ConfigValue::Bool(config.native_agy_subagents()),
        other => panic!("no getter for {other}"),
    }
}

/// Parses `text` and asserts it produced no problems.
fn load_clean(text: &str) -> UserConfig {
    let (config, problems) = parse_document_lenient(text).expect("the text is TOML");
    assert!(
        problems.is_empty(),
        "no problems expected for {text:?}, got {problems:?}"
    );
    config
}

fn assert_defaults() {
    let config = load_clean("");
    for case in CASES {
        assert_eq!(
            getter(&config, case.key),
            case.default,
            "{}: the default from an empty file",
            case.key
        );
    }
}

fn assert_registry() {
    for case in CASES {
        let parsed = spec(case.key)
            .expect("a registered key")
            .parse(case.text)
            .expect("the text is in range");
        assert_eq!(
            parsed, case.value,
            "{}: the registry parses {:?}",
            case.key, case.text
        );
    }
    for key in WORKER_KEYS {
        let parsed = spec(key).unwrap().parse("0").unwrap();
        assert_eq!(parsed, ConfigValue::Number(0), "{key}: 0 must parse");
    }
    for (raw, number) in [("1", 1), ("100", 100)] {
        let parsed = spec(SHIFT_KEY).unwrap().parse(raw).unwrap();
        assert_eq!(
            parsed,
            ConfigValue::Number(number),
            "{SHIFT_KEY}: {raw} is inside the range and must parse"
        );
    }
}

fn assert_file_values() {
    let text: String = CASES
        .iter()
        .map(|case| format!("{} = {}\n", case.key, case.text))
        .collect::<Vec<_>>()
        .concat();
    let config = load_clean(&text);
    for case in CASES {
        assert_eq!(
            getter(&config, case.key),
            case.value,
            "{}: the value the file sets",
            case.key
        );
    }
}

fn assert_neighbours_are_independent() {
    let codex_only = load_clean("native.codex_subagents = false\n");
    assert_eq!(
        getter(&codex_only, "native.codex_subagents"),
        ConfigValue::Bool(false),
        "native.codex_subagents must take the value the file sets"
    );
    assert_eq!(
        getter(&codex_only, "native.agy_subagents"),
        ConfigValue::Bool(true),
        "native.agy_subagents must stay at its default when only native.codex_subagents is set"
    );
    let agy_only = load_clean("native.agy_subagents = false\n");
    assert_eq!(
        getter(&agy_only, "native.agy_subagents"),
        ConfigValue::Bool(false),
        "native.agy_subagents must take the value the file sets"
    );
    assert_eq!(
        getter(&agy_only, "native.codex_subagents"),
        ConfigValue::Bool(true),
        "native.codex_subagents must stay at its default when only native.agy_subagents is set"
    );
}

fn assert_registry_refusals() {
    for &(key, raw) in REFUSED {
        let error = spec(key)
            .expect("a registered key")
            .parse(raw)
            .expect_err("the registry must refuse this value");
        assert!(
            error.to_string().contains(key),
            "{key}: the refusal of {raw:?} must name the key, got {error}"
        );
    }
}

fn assert_file_refusals() {
    for &(key, raw) in REFUSED {
        let text = format!("{key} = {raw}\n");
        let (config, problems) = parse_document_lenient(&text).expect("the text is TOML");
        assert!(
            problems.iter().any(|problem| problem.key == key),
            "{text:?}: the file must report the key, got {problems:?}"
        );
        assert_eq!(
            getter(&config, key),
            case_of(key).default,
            "{text:?}: the default must stand"
        );
    }
}

#[test]
fn each_key_parses_defaults_and_refuses_its_range() {
    assert_defaults();
    assert_registry();
    assert_file_values();
    assert_neighbours_are_independent();
    assert_registry_refusals();
    assert_file_refusals();
}
