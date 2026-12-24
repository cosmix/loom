use super::{default_effort, EFFORT_KEYS};
use crate::user_config::keys::spec;
use crate::user_config::{parse_document, Origin, UserConfig};

#[test]
fn unset_keys_report_the_built_in_values() {
    let config = UserConfig::default();
    for key in EFFORT_KEYS {
        let (value, origin) = config.value_of(key);
        assert_eq!(value.to_string(), default_effort(key.name), "{}", key.name);
        assert_eq!(origin, Origin::Default);
    }
}

#[test]
fn lane_defaults_match_the_lane_table() {
    for lane in crate::models::stage::units::Lane::ALL {
        let key = crate::fs::work_dir::lane_effort_key(lane);
        assert!(spec(&key).is_ok(), "{key}");
        assert_eq!(
            default_effort(&key),
            crate::units::lane::effort(lane, false),
            "{key}"
        );
    }
}

#[test]
fn set_values_are_read_and_listed() {
    let config = parse_document("[lanes]\ncodex_astra_effort = \"xhigh\"\n").unwrap();
    let (value, origin) = config.value_of(spec("lanes.codex_astra_effort").unwrap());
    assert_eq!((value.to_string().as_str(), origin), ("xhigh", Origin::Set));
    assert!(config
        .to_toml_string()
        .contains("codex_astra_effort = \"xhigh\""));
}

#[test]
fn each_provider_refuses_a_value_it_does_not_take() {
    for (name, bad) in [
        ("lanes.opus_effort", "none"),
        ("lanes.codex_sol_effort", "max"),
        ("lanes.agy_carbon_effort", "xhigh"),
        ("lanes.exception_effort", "ultra"),
        ("ask.codex_effort", "max"),
        ("ask.agy_effort", "max"),
        ("ask.claude_effort", "none"),
    ] {
        assert!(spec(name).unwrap().parse(bad).is_err(), "{name} took {bad}");
    }
    assert!(parse_document("[lanes]\nagy_carbon_effort = \"xhigh\"\n").is_err());
}

#[test]
fn printed_config_leaves_unset_efforts_unset() {
    let printed = UserConfig::default().to_toml_string();
    let read = super::super::parse_document(&printed).unwrap();
    for key in super::EFFORT_KEYS {
        assert_eq!(read.configured_effort(key.name), None, "{}", key.name);
        assert!(
            printed.contains(&format!("# {} = ", key.field)),
            "{}",
            key.name
        );
    }
}
