use super::*;

const KEY: &str = "invented-key-value";
const TOKEN: &str = "invented-token-value";

fn pair(name: &'static str, value: &str) -> (&'static str, OsString) {
    (name, OsString::from(value))
}

#[test]
fn debug_names_a_held_key_and_never_its_value() {
    let env = SignInEnv::from_source([(API_KEY, KEY), ("ANTHROPIC_AUTH_TOKEN", TOKEN)]);
    for rendered in [format!("{env:?}"), format!("{env:#?}")] {
        assert!(rendered.contains(API_KEY), "{rendered}");
        assert!(rendered.contains("ANTHROPIC_AUTH_TOKEN"), "{rendered}");
        assert!(!rendered.contains("invented"), "{rendered}");
    }
}

#[test]
fn session_pairs_rename_the_key_and_keep_the_others() {
    let source = SIGN_IN_ENV_NAMES.map(|name| (name, format!("value of {name}")));
    let env = SignInEnv::from_source(source.clone());

    let native: Vec<_> = source.iter().map(|(n, v)| pair(n, v)).collect();
    assert_eq!(env.pairs(), native);

    let mut renamed = native;
    renamed[0].0 = SESSION_KEY_ENV;
    assert_eq!(env.session_pairs(), renamed);
}

#[test]
fn an_empty_value_and_an_unrelated_name_are_not_held() {
    let env = SignInEnv::from_source([
        (API_KEY, ""),
        (SESSION_KEY_ENV, ""),
        ("CLAUDE_CODE_OAUTH_TOKEN", ""),
        ("GITHUB_TOKEN", TOKEN),
    ]);
    assert!(env.is_empty(), "{env:?}");
    assert!(env.pairs().is_empty());
}

#[test]
fn the_session_name_stands_in_for_an_absent_key_only() {
    let inside_session = SignInEnv::from_source([(SESSION_KEY_ENV, KEY)]);
    assert_eq!(inside_session.pairs(), [pair(API_KEY, KEY)]);

    let empty_native = SignInEnv::from_source([(SESSION_KEY_ENV, KEY), (API_KEY, "")]);
    assert_eq!(empty_native.pairs(), [pair(API_KEY, KEY)]);

    for source in [
        [(SESSION_KEY_ENV, "other"), (API_KEY, KEY)],
        [(API_KEY, KEY), (SESSION_KEY_ENV, "other")],
    ] {
        assert_eq!(SignInEnv::from_source(source).pairs(), [pair(API_KEY, KEY)]);
    }
}

#[test]
fn the_helper_exists_only_with_a_key_and_prints_the_session_variable() {
    let token_only = SignInEnv::from_source([("ANTHROPIC_AUTH_TOKEN", TOKEN)]);
    assert_eq!(token_only.api_key_helper(), None);
    assert_eq!(SignInEnv::default().api_key_helper(), None);

    let env = SignInEnv::from_source([(API_KEY, "invented $HOME 'key'")]);
    let helper = env.api_key_helper().expect("a held key has a helper");
    assert_eq!(helper, r#"printf %s "$LOOM_CLAUDE_API_KEY""#);
    let output = Command::new("/bin/sh")
        .args(["-c", helper])
        .env_clear()
        .envs(env.session_pairs())
        .output()
        .unwrap();
    assert_eq!(output.stdout, b"invented $HOME 'key'");
}

#[test]
fn apply_to_adds_the_held_variables_under_their_own_names() {
    let mut command = Command::new("claude");
    command.env_clear();
    SignInEnv::from_source([(SESSION_KEY_ENV, KEY)]).apply_to(&mut command);

    let envs: Vec<_> = command.get_envs().collect();
    assert_eq!(envs, [(API_KEY.as_ref(), Some(KEY.as_ref()))]);
}

#[test]
fn the_deny_list_has_every_secret_name_and_not_the_endpoint() {
    let denies = credential_denies();
    let entries = denies["envVars"].as_array().unwrap();
    let names: Vec<&str> = entries
        .iter()
        .map(|entry| entry["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "ANTHROPIC_CUSTOM_HEADERS",
            "LOOM_CLAUDE_API_KEY",
        ]
    );
    assert!(entries.iter().all(|entry| entry["mode"] == "deny"));
}
