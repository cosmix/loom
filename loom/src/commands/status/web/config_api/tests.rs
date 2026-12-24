//! Tests for the `/api/config` projection and its write path.
//!
//! None of these open a socket: the transport gates (`Origin`, CSRF, the body
//! cap) are exercised over loopback in `web::tests::config_api`, while
//! everything here calls [`super::payload`] and [`super::update`] directly.
//!
//! Every test runs against a scratch tree AND a redirected user config, so the
//! suite can never read or write the operator's real `~/.loom/config.toml` —
//! see `user_config::redirect` for why that redirect is the only way there from
//! the lib test binary.

use std::path::PathBuf;

use tempfile::TempDir;

use crate::fs::work_dir::{insert_key, update_config, WorkDir};
use crate::models::constants::DEFAULT_CONTEXT_CEILING_TOKENS;
use crate::user_config::keys::{spec, KeySpec, KEYS};
use crate::user_config::keys_hosted::is_operator_key;
use crate::user_config::{redirect_user_config, ConfigValue, UserConfigRedirect};

use super::wire::{ConfigKind, ConfigPayload, ConfigUpdated, Source};
use super::{entries, payload};

mod pressure_matrix;
mod removed_key;
mod resolution;
mod typed_values;
mod updates;

const FIXTURE: &str = include_str!("../../../../../../web/src/api/fixtures/config.json");

/// A scratch tree plus a user-config redirect, both inside one `TempDir`.
struct Scratch {
    /// Held for its `Drop`: the tree disappears with it.
    _temp: TempDir,
    /// The served base — the directory holding `.loom/work`.
    base: PathBuf,
    /// Held for its `Drop`: the redirect lasts exactly as long as the tree.
    _redirect: UserConfigRedirect,
}

impl Scratch {
    /// The `.loom/work` directory, for the resolution functions this suite
    /// pins the projection against.
    fn work(&self) -> PathBuf {
        self.base.join(".loom").join("work")
    }

    /// Set a project-scope key the way an operator's editor would.
    fn write_project(&self, section: &str, field: &str, value: toml_edit::Value) {
        update_config(&self.work(), |doc| insert_key(doc, section, field, value))
            .expect("write the workspace config");
    }
}

fn scratch_tree() -> (TempDir, PathBuf, UserConfigRedirect) {
    let temp = tempfile::tempdir().expect("create scratch tree");
    let base = temp.path().to_path_buf();
    // The recorded incident this guards against is a scratch root that came
    // back empty and sent writes at the operator's real home.
    assert!(
        base.is_absolute() && base.components().count() > 2,
        "scratch tree resolved to {}, which is not a temporary directory",
        base.display()
    );
    let redirect = redirect_user_config(base.join("user-config.toml"));
    (temp, base, redirect)
}

/// A scratch tree with an initialized workspace.
fn scratch() -> Scratch {
    let (temp, base, redirect) = scratch_tree();
    WorkDir::new(&base)
        .expect("build work dir")
        .initialize()
        .expect("initialize work dir");
    Scratch {
        _temp: temp,
        base,
        _redirect: redirect,
    }
}

/// A scratch tree with no workspace at all — the project scope unavailable.
fn scratch_without_workspace() -> Scratch {
    let (temp, base, redirect) = scratch_tree();
    Scratch {
        _temp: temp,
        base,
        _redirect: redirect,
    }
}

fn parse(base: &std::path::Path) -> ConfigPayload {
    serde_json::from_str(&payload(base).expect("build the config payload"))
        .expect("payload is JSON")
}

fn entry<'a>(payload: &'a ConfigPayload, name: &str) -> &'a super::wire::ConfigEntry {
    payload
        .entries
        .iter()
        .find(|entry| entry.name == name)
        .unwrap_or_else(|| panic!("payload carries {name}"))
}

fn dashboard_keys() -> impl Iterator<Item = &'static KeySpec> {
    KEYS.iter().filter(|key| !is_operator_key(key))
}

#[test]
fn entries_are_the_dashboard_keys_in_registry_order() {
    let scratch = scratch();
    let payload = parse(&scratch.base);
    let names: Vec<&str> = payload.entries.iter().map(|e| e.name.as_str()).collect();
    let expected: Vec<&str> = dashboard_keys().map(|key| key.name).collect();
    assert_eq!(names, expected);
    for (entry, key) in payload.entries.iter().zip(dashboard_keys()) {
        assert_eq!(entry.help, key.help);
        assert_eq!(entry.kind, ConfigKind::from(&key.kind));
    }
}

#[test]
fn test_config_omits_operator_keys() {
    let scratch = scratch();
    let payload = parse(&scratch.base);
    assert!(payload
        .entries
        .iter()
        .all(|entry| entry.name != "plan.trusted_proxies"));
}

#[test]
fn test_update_refuses_operator_keys_at_either_scope() {
    let scratch = scratch();
    for scope in ["user", "project"] {
        let body =
            format!(r#"{{"scope":"{scope}","name":"plan.trusted_proxies","value":"192.0.2.1"}}"#);
        let (status, response) = super::update(&scratch.base, body.as_bytes());
        assert_eq!(status, 400, "{response}");
        assert!(response.contains("plan.trusted_proxies"), "{response}");
        assert!(response.contains("loom config"), "{response}");
    }
}

#[test]
fn enum_kinds_carry_their_variants_verbatim() {
    let scratch = scratch();
    let payload = parse(&scratch.base);
    assert_eq!(
        entry(&payload, "plan.summary_backend").kind,
        ConfigKind::Enum {
            variants: vec!["claude".to_owned(), "codex".to_owned()],
        }
    );
    let ConfigKind::Enum { variants } = &entry(&payload, "pressure.claude_model").kind else {
        panic!("pressure.claude_model is an enum key");
    };
    assert_eq!(variants, crate::claude::CLAUDE_MODELS);
}

#[test]
fn only_the_workspace_backed_keys_carry_a_project_scope() {
    let scratch = scratch();
    let payload = parse(&scratch.base);
    for entry in &payload.entries {
        let key = dashboard_keys().find(|key| key.name == entry.name).unwrap();
        let project = matches!(
            key.section,
            "pressure" | "models" | "plan" | "docs" | "ceilings" | "lanes" | "ask"
        ) || entry.name == "context.ceiling_tokens";
        let expected = if project {
            vec!["user".to_owned(), "project".to_owned()]
        } else {
            vec!["user".to_owned()]
        };
        assert_eq!(entry.scopes, expected, "{}", entry.name);
        assert_eq!(entry.project.is_some(), project, "{}", entry.name);
    }
    for name in ["native.codex_subagents", "native.agy_subagents"] {
        let native = entry(&payload, name);
        assert_eq!(native.scopes, ["user"], "{name}");
        assert!(native.project.is_none(), "{name}");
    }
}

#[test]
fn without_a_workspace_every_project_scope_is_null() {
    let scratch = scratch_without_workspace();
    let payload = parse(&scratch.base);
    assert!(!payload.project.available);
    assert_eq!(payload.project.path, super::PROJECT_CONFIG_PATH);
    for entry in &payload.entries {
        assert!(entry.project.is_none(), "{}", entry.name);
        assert_ne!(entry.effective.source, Source::Project, "{}", entry.name);
    }
}

#[test]
fn a_default_tree_resolves_every_key_to_its_built_in() {
    let scratch = scratch();
    let payload = parse(&scratch.base);
    for entry in &payload.entries {
        assert!(!entry.user.set, "{}", entry.name);
        assert_eq!(entry.effective.source, Source::Default, "{}", entry.name);
        assert_eq!(entry.effective.value, entry.user.value, "{}", entry.name);
    }
    assert_eq!(
        entry(&payload, "context.ceiling_tokens").effective.value,
        ConfigValue::Number(DEFAULT_CONTEXT_CEILING_TOKENS)
    );
}

/// `web/src/api/fixtures/config.json` is what the page's zod schema is written
/// against, so it is pinned to a payload this server actually emits — one
/// covering all three `effective.source` values. When the dashboard gains a
/// key or an enum variant, regenerate the fixture to match the server payload.
///
/// To regenerate, run this test with `REGEN_FIXTURE=<path>` set: it writes
/// the payload it builds there as pretty JSON plus a trailing newline (the
/// existing `csrf_token` is kept, so nothing else varies between runs).
/// Afterwards run `node_modules/.bin/oxfmt src/api/fixtures/config.json`
/// from `web/`: the web gate's `oxfmt --check` rejects serde's pretty layout, and
/// this test compares parsed JSON, so the reformat does not affect it.
#[test]
fn the_config_fixture_matches_a_real_payload() {
    let scratch = scratch();
    crate::user_config::set(spec("update.check").unwrap(), ConfigValue::Bool(false))
        .expect("set the user update check");
    scratch.write_project(
        "context",
        "ceiling_tokens",
        toml_edit::Value::from(900_000_i64),
    );

    if let Ok(out) = std::env::var("REGEN_FIXTURE") {
        let mut p = parse(&scratch.base);
        p.csrf_token = serde_json::from_str::<ConfigPayload>(FIXTURE)
            .unwrap()
            .csrf_token;
        std::fs::write(out, serde_json::to_string_pretty(&p).unwrap() + "\n").unwrap();
    }
    let fixture: ConfigPayload = serde_json::from_str(FIXTURE).expect("fixture is JSON");
    let payload = parse(&scratch.base);
    assert_eq!(fixture.project, payload.project);
    assert_eq!(fixture.entries, payload.entries);
    // The token is minted per process, so only its shape can be pinned.
    assert_eq!(fixture.csrf_token.len(), 64);
    assert!(fixture.csrf_token.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn the_csrf_token_is_a_stable_64_character_hex_string() {
    let token = super::csrf::token();
    assert_eq!(token.len(), 64);
    assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(token, super::csrf::token(), "one token per process");
    assert!(super::csrf::verify(Some(token)));
    assert!(!super::csrf::verify(None));
    assert!(!super::csrf::verify(Some("")));
    assert!(!super::csrf::verify(Some(&"0".repeat(64))));
    assert!(!super::csrf::verify(Some(&token[..63])));
}

/// `default` has to survive both scopes setting the key, which is the whole
/// reason it is on the wire: `user.value` is the RESOLVED user value, so it
/// stops reporting the built-in the moment the file sets one, and the dialog
/// would have nothing left to offer as "reset".
#[test]
fn the_built_in_default_stays_reported_after_both_scopes_set_a_key() {
    let scratch = scratch();
    let built_in = ConfigValue::Number(DEFAULT_CONTEXT_CEILING_TOKENS);
    assert_eq!(
        entry(&parse(&scratch.base), "context.ceiling_tokens").default,
        built_in
    );

    crate::user_config::set(
        spec("context.ceiling_tokens").unwrap(),
        ConfigValue::Number(640_000),
    )
    .expect("set the user ceiling");
    scratch.write_project(
        "context",
        "ceiling_tokens",
        toml_edit::Value::from(900_000_i64),
    );

    let payload = parse(&scratch.base);
    let ceiling = entry(&payload, "context.ceiling_tokens");
    assert_eq!(ceiling.default, built_in);
    assert_eq!(ceiling.user.value, ConfigValue::Number(640_000));
    assert_eq!(
        ceiling.project.as_ref().unwrap().value,
        ConfigValue::Number(900_000)
    );
    assert_eq!(ceiling.effective.value, ConfigValue::Number(900_000));

    // And for a key with no project tier at all.
    crate::user_config::set(spec("update.check").unwrap(), ConfigValue::Bool(false))
        .expect("set the user update check");
    let payload = parse(&scratch.base);
    let check = entry(&payload, "update.check");
    assert_eq!(check.default, ConfigValue::Bool(true));
    assert_eq!(check.user.value, ConfigValue::Bool(false));
}

/// Every key's `default` must be what an all-`None` config resolves to - the
/// same numbers the getters own, not a second table on the wire.
#[test]
fn every_entry_reports_the_registrys_own_default() {
    let scratch = scratch();
    let payload = parse(&scratch.base);
    for (entry, key) in payload.entries.iter().zip(dashboard_keys()) {
        let (expected, origin) = crate::user_config::UserConfig::default().value_of(key);
        assert_eq!(origin, crate::user_config::Origin::Default, "{}", key.name);
        assert_eq!(entry.default, expected, "{}", key.name);
    }
}

/// The project scope covers `context.ceiling_tokens`, plus every
/// `[pressure]`/`[models]`/`[plan]`/`[docs]`/`[ceilings]`/`[lanes]`/`[ask]` key.
/// The `[native]` keys have user scope only. The key-level set is derived from [`KEYS`]
/// rather than typed out by hand, so this test keeps testing the right
/// thing when another key is added.
#[test]
fn project_scoped_covers_the_workspace_backed_keys() {
    let key_level: Vec<&str> = dashboard_keys()
        .filter(|key| {
            matches!(
                key.section,
                "pressure" | "models" | "plan" | "docs" | "ceilings" | "lanes" | "ask"
            )
        })
        .map(|key| key.name)
        .collect();
    let expected: Vec<&str> = ["context.ceiling_tokens"]
        .into_iter()
        .chain(key_level.iter().copied())
        .collect();

    let named: Vec<&str> = dashboard_keys()
        .filter(|key| entries::project_scoped(key))
        .map(|key| key.name)
        .collect();
    assert_eq!(named, expected);
}

/// A project write of a `plan.*` key lands in `[planning]`; the run-owned
/// `[plan]` table stays byte-identical.
#[test]
fn plan_keys_write_to_the_planning_table_and_leave_the_run_plan_table_alone() {
    let scratch = scratch();
    scratch.write_project("plan", "plan_id", toml_edit::Value::from("demo"));
    let config = scratch.work().join("config.toml");
    let plan_table = |text: &str| -> String {
        text.split("[planning]")
            .next()
            .unwrap_or_default()
            .to_owned()
    };
    let before = std::fs::read_to_string(&config).expect("read config");

    let workspace = crate::user_config::workspace::Workspace::open(&scratch.base)
        .expect("open workspace")
        .expect("workspace exists");
    workspace
        .write(
            spec("plan.overview_model").unwrap(),
            Some(ConfigValue::Text("opus".to_owned())),
        )
        .expect("write the project value");

    let after = std::fs::read_to_string(&config).expect("read config");
    let parsed: toml::Value = toml::from_str(&after).expect("config is TOML");
    assert_eq!(parsed["planning"]["overview_model"].as_str(), Some("opus"));
    assert!(parsed["plan"].get("overview_model").is_none(), "{after}");
    assert_eq!(
        plan_table(&before).trim_end(),
        plan_table(&after).trim_end()
    );
    let payload = parse(&scratch.base);
    let overview = entry(&payload, "plan.overview_model");
    assert_eq!(
        overview.effective.value,
        ConfigValue::Text("opus".to_owned())
    );
}

#[test]
fn the_waiting_figure_rides_on_its_key_only() {
    let scratch = scratch();
    let payload = parse(&scratch.base);
    assert_eq!(
        entry(&payload, "ceilings.check_commands").figure.as_deref(),
        Some("no finished plan of this project in the statistics archive yet")
    );
    for entry in &payload.entries {
        if entry.name != "ceilings.check_commands" {
            assert!(entry.figure.is_none(), "{}: {:?}", entry.name, entry.figure);
        }
    }
}

#[test]
fn a_seeded_plan_reaches_the_entry() {
    let scratch = scratch();
    let project = crate::planning::runtime::project_name(&scratch.base).expect("project name");
    crate::plan_stats::waits::contract_tests::seed_plan(&scratch.base, &project, 1, 42, 3);
    let payload = parse(&scratch.base);
    let figure = entry(&payload, "ceilings.check_commands")
        .figure
        .as_deref()
        .expect("ceilings.check_commands carries a figure");
    assert!(
        figure.starts_with("gate jobs waited"),
        "unexpected figure: {figure}"
    );
}

#[test]
fn a_tree_without_a_workspace_carries_no_figure() {
    let scratch = scratch_without_workspace();
    let payload = parse(&scratch.base);
    for entry in &payload.entries {
        assert!(entry.figure.is_none(), "{}: {:?}", entry.name, entry.figure);
    }
}

#[test]
fn a_post_reply_carries_the_waiting_figure() {
    let scratch = scratch();
    let body = r#"{"scope":"user","name":"ceilings.check_commands","value":6}"#;
    let (status, response) = super::update(&scratch.base, body.as_bytes());
    assert_eq!(status, 200, "{response}");
    let updated: ConfigUpdated =
        serde_json::from_str(&response).expect("response is a ConfigUpdated");
    assert_eq!(updated.entry.name, "ceilings.check_commands");
    assert_eq!(
        updated.entry.figure.as_deref(),
        Some("no finished plan of this project in the statistics archive yet")
    );
}

#[test]
fn posting_project_stage_slots_updates_the_next_run() {
    let scratch = scratch();
    let body = r#"{"scope":"project","name":"ceilings.max_parallel","value":3}"#;
    let (status, response) = super::update(&scratch.base, body.as_bytes());
    assert_eq!(status, 200, "{response}");
    assert_eq!(
        crate::user_config::ceilings::max_parallel_in_force(&scratch.work(), None),
        3
    );
}
