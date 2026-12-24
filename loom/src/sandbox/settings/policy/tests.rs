use super::super::{build_settings, generate_settings_json, SettingsTarget};
use super::*;
use crate::models::stage::{
    CommandConfinement, FilesystemConfig, LinuxConfig, NetworkConfig, PermissionMode,
};
use serde_json::json;

fn config() -> MergedSandboxConfig {
    MergedSandboxConfig {
        enabled: true,
        auto_allow: true,
        allow_unsandboxed_escape: false,
        excluded_commands: Vec::new(),
        filesystem: FilesystemConfig {
            deny_read: vec!["~/.ssh/**".to_string(), "../../**".to_string()],
            deny_write: Vec::new(),
            allow_write: Vec::new(),
        },
        network: NetworkConfig::default(),
        linux: LinuxConfig::default(),
        permission_mode: PermissionMode::Auto,
        command_confinement: CommandConfinement::default(),
    }
}

/// Every credential path is mandatory, not just the OAuth token: the four
/// directories `default_deny_read` supplies must survive a plan that omitted
/// them. A path the plan already lists is not duplicated, and parent-traversal
/// entries never reach the OS sandbox, where they resolve too broadly.
#[test]
fn adds_mandatory_credentials_and_filters_parent_traversal() {
    let tmp = tempfile::tempdir().unwrap();
    let tmp = tmp.path().canonicalize().unwrap();
    let _redirect = crate::user_config::redirect_user_config(tmp.join("config.toml"));
    let paths = deny_read_patterns(&config());
    let redirected_agy = format!("/{}/agy", tmp.display());
    assert_eq!(
        paths,
        [
            "~/.ssh/**",
            "~/.aws/**",
            "~/.config/gcloud/**",
            "~/.gnupg/**",
            "~/.claude/.credentials.json",
            "~/.config/gh/hosts.yml",
            "~/.netrc",
            "~/.npmrc",
            "~/.git-credentials",
            "~/.docker/config.json",
            "~/.kube/config",
            "~/.pypirc",
            "~/.cargo/credentials.toml",
            "~/.cargo/credentials",
            "~/.codex/auth.json",
            "~/.loom/agy",
            redirected_agy.as_str(),
        ]
    );
}

#[test]
fn agy_root_denies_cover_default_and_redirected() {
    let tmp = tempfile::tempdir().unwrap();
    let tmp = tmp.path().canonicalize().unwrap();
    let home = tmp.join("home");
    let default_dir = home.join(".loom");
    let redirected = tmp.join("redirect");
    std::fs::create_dir_all(&default_dir).unwrap();
    std::fs::create_dir_all(&redirected).unwrap();
    let link = tmp.join("link");
    std::os::unix::fs::symlink(&default_dir, &link).unwrap();
    let both = vec![
        "~/.loom/agy".to_string(),
        format!("/{}/agy", redirected.display()),
    ];

    assert_eq!(
        agy_root_denies(Some(&home), Some(&default_dir)),
        ["~/.loom/agy"]
    );
    assert_eq!(agy_root_denies(Some(&home), Some(&redirected)), both);
    assert_eq!(agy_root_denies(Some(&home), Some(&link)), ["~/.loom/agy"]);
    assert_eq!(agy_root_denies(None, Some(&redirected)), both);
}

#[test]
fn stage_settings_deny_the_agy_root() {
    let settings = generate_settings_json(&config());
    assert!(settings["sandbox"]["filesystem"]["denyRead"]
        .as_array()
        .unwrap()
        .contains(&json!("~/.loom/agy")));
}

#[test]
fn stages_deny_codex_auth_and_receive_only_plan_domains_and_package_caches() {
    let mut config = config();
    config.network.allowed_domains = vec!["crates.io".into()];
    let settings = generate_settings_json(&config);
    let fs = &settings["sandbox"]["filesystem"];
    assert_eq!(fs["allowWrite"], json!(PACKAGE_MANAGER_CACHE_WRITE_PATHS));
    assert_eq!(
        settings["sandbox"]["network"]["allowedDomains"],
        json!(["crates.io"])
    );
    assert!(fs["denyRead"]
        .as_array()
        .unwrap()
        .contains(&json!(CODEX_AUTH_DENY_READ_PATH)));
}

#[test]
fn every_credential_file_entry_is_a_plain_home_path() {
    for path in CREDENTIAL_FILE_DENY_READ_PATHS {
        assert!(path.starts_with("~/"), "{path} must be home-relative");
        assert!(
            !path.contains(['*', '?', '[', ']', '{']),
            "{path} must be a plain path, not a glob"
        );
    }
}

#[test]
fn emits_explicit_false_sandbox_booleans() {
    let mut config = config();
    config.auto_allow = false;
    config.allow_unsandboxed_escape = false;

    let sandbox = sandbox_settings(&config);

    assert_eq!(sandbox["autoAllowBashIfSandboxed"], json!(false));
    assert_eq!(sandbox["allowUnsandboxedCommands"], json!(false));
}

#[test]
fn enabled_network_is_strict_without_domains() {
    let mut config = config();
    config.network.allowed_domains = Vec::new();
    config.network.additional_domains = Vec::new();

    let network = network_settings(&config).unwrap();

    assert_eq!(network["strictAllowlist"], json!(true));
    assert!(
        network["allowedDomains"].is_null()
            || network["allowedDomains"]
                .as_array()
                .is_some_and(|domains| domains.is_empty())
    );
}

#[test]
fn allow_write_is_plan_paths_then_package_caches() {
    let mut config = config();
    config.filesystem.allow_write = vec!["src/**".to_string()];

    let filesystem = filesystem_settings(&config).unwrap();
    let allow_write: Vec<&str> = filesystem["allowWrite"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();

    assert_eq!(allow_write.first(), Some(&"src/**"));
    for expected in PACKAGE_MANAGER_CACHE_WRITE_PATHS {
        assert!(
            allow_write.contains(&expected),
            "missing package-manager cache {expected}"
        );
    }
}

#[test]
fn public_path_diagnostics_match_emitted_plan_grants() {
    use crate::sandbox::{detect_path_escape, PathEscapeAttempt};
    let mut config = config();
    let paths = [
        "src/**",
        "../sibling",
        "../.worktrees/other",
        "/tmp/cache",
        "..",
        "dir/..",
    ];
    config.filesystem.allow_write = paths.iter().map(|path| (*path).to_string()).collect();
    let settings = generate_settings_json(&config);
    let grants = settings["sandbox"]["filesystem"]["allowWrite"]
        .as_array()
        .unwrap();
    let permissions = settings["permissions"]["allow"].as_array().unwrap();
    for path in paths {
        let safe = detect_path_escape(path) == PathEscapeAttempt::Safe;
        assert_eq!(grants.contains(&json!(path)), safe, "{path}");
        let rule = super::super::super::grant_paths::edit_rule(path);
        assert_eq!(permissions.contains(&json!(rule)), safe, "{path}");
    }
    for traversal in ["../sibling", "../.worktrees/other", "..", "dir/.."] {
        assert!(
            !grants.contains(&json!(traversal)),
            "{traversal} was granted"
        );
    }
    assert!(grants.contains(&json!("src/**")));
    assert!(grants.contains(&json!("/tmp/cache")));
}

#[test]
fn every_stage_gets_the_package_caches_even_with_no_plan_entries() {
    let config = config();
    assert!(config.filesystem.allow_write.is_empty());

    let filesystem = filesystem_settings(&config).unwrap();

    assert_eq!(
        filesystem["allowWrite"],
        json!(PACKAGE_MANAGER_CACHE_WRITE_PATHS)
    );
}

#[test]
fn rejects_every_command_exclusion() {
    let mut config = config();
    config.excluded_commands = vec!["git:*".to_string()];
    let error = validate_emittable(&config).unwrap_err().to_string();
    assert!(error.contains("excluded_commands"));
    assert!(error.contains("outside the host sandbox"));
}

#[test]
fn test_generate_settings_never_emits_excluded_commands() {
    let config = MergedSandboxConfig {
        enabled: true,
        auto_allow: true,
        allow_unsandboxed_escape: false,
        excluded_commands: vec!["loom".to_string(), "git".to_string()],
        filesystem: FilesystemConfig::default(),
        network: NetworkConfig::default(),
        linux: LinuxConfig::default(),
        permission_mode: PermissionMode::Auto,
        command_confinement: CommandConfinement::default(),
    };

    let json = generate_settings_json(&config);
    assert!(json["sandbox"]["excludedCommands"].is_null());

    let error = build_settings(
        &config,
        &SettingsTarget {
            is_worktree: false,
            state_root: None,
            existing: &json!({}),
            cwd: None,
        },
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("excluded_commands"));
}

#[test]
fn enabled_sandbox_never_allows_nested_user_namespaces() {
    let mut config = config();
    config.enabled = true;
    let json = generate_settings_json(&config);
    assert!(!json["sandbox"]
        .as_object()
        .unwrap()
        .keys()
        .any(|key| key.ends_with("UserNamespaces")));
}

const SECRET_NAMES: [&str; 5] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "ANTHROPIC_CUSTOM_HEADERS",
    "LOOM_CLAUDE_API_KEY",
];

#[test]
fn stage_settings_deny_every_secret_sign_in_variable() {
    let settings = generate_settings_json(&config());
    let denied: Vec<_> = settings["sandbox"]["credentials"]["envVars"]
        .as_array()
        .expect("an enabled sandbox denies the sign-in variables")
        .iter()
        .map(|entry| (entry["name"].as_str(), entry["mode"].as_str()))
        .collect();
    let wanted: Vec<_> = SECRET_NAMES.map(|name| (Some(name), Some("deny"))).into();
    assert_eq!(denied, wanted);
    assert!(settings.get("apiKeyHelper").is_none());
}

#[test]
fn a_disabled_sandbox_emits_no_credentials_block() {
    let mut config = config();
    config.enabled = false;
    assert!(sandbox_settings(&config).get("credentials").is_none());
}

#[test]
fn the_api_key_helper_appears_only_with_a_key_and_never_holds_it() {
    let configured = json!({ "apiKeyHelper": "operator-helper" });
    for without_key in [
        SignInEnv::default(),
        SignInEnv::from_source([("ANTHROPIC_AUTH_TOKEN", "token-value")]),
    ] {
        let mut settings = configured.clone();
        add_api_key_helper(&mut settings, &without_key);
        assert_eq!(settings, configured);
    }

    let sign_in = SignInEnv::from_source([("ANTHROPIC_API_KEY", "sk-secret-value")]);
    let mut settings = generate_settings_json(&config());
    let mut expected = settings.clone();
    add_api_key_helper(&mut settings, &sign_in);
    expected["apiKeyHelper"] = json!(r#"printf %s "$LOOM_CLAUDE_API_KEY""#);
    assert_eq!(settings, expected);
    assert!(!settings.to_string().contains("sk-secret-value"));
}
