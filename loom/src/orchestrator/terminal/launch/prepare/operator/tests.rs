use super::super::tests_launch_capsule::{fixture, Fixture};
use super::*;
use crate::claude::CONFIG_DIR_ENV;
use crate::fs::work_dir::write_plan_sandbox;
use crate::plan::schema::FilesystemConfig;
use crate::process::sign_in::SESSION_KEY_ENV;
use crate::sandbox::settings::policy::HostVariables;
use crate::test_stand_in::StandIn;
use std::process::{Command, Stdio};
use std::time::Duration;

/// How long one hook run may take on a loaded machine.
const HOOK_BOUND: Duration = Duration::from_secs(30);

fn prepare(fixture: &Fixture, source: &[(&str, &str)]) -> (OperatorCapsule, Value) {
    let pairs = source
        .iter()
        .map(|(name, value)| (name.into(), value.into()));
    let source: Environment = pairs.collect();
    let sign_in = SignInEnv::from_source(source.clone());
    let capsule = prepare_confined(&fixture.host, &fixture.repo, source, &sign_in).unwrap();
    let settings = std::fs::read_to_string(&capsule.settings_path).unwrap();
    (capsule, serde_json::from_str(&settings).unwrap())
}

fn lists(settings: &Value, pointer: &str, item: &str) -> bool {
    let list = settings.pointer(pointer).unwrap().as_array().unwrap();
    list.iter()
        .any(|entry| entry == item || entry["name"] == item)
}

#[test]
fn the_capsule_denies_loom_state_and_git_hooks_and_ignores_a_leftover_plan() {
    let fixture = fixture();
    let leftover = SandboxConfig {
        enabled: false,
        filesystem: FilesystemConfig {
            allow_write: vec!["leftover/**".to_owned()],
            ..FilesystemConfig::default()
        },
        ..SandboxConfig::default()
    };
    write_plan_sandbox(&fixture.work_dir, &leftover).unwrap();
    let (capsule, settings) = prepare(&fixture, &[]);

    let deny = "/sandbox/filesystem/denyWrite";
    let allow = "/sandbox/filesystem/allowWrite";
    for dir in [".loom", ".git/hooks", ".worktrees", ".claude"] {
        let path = fixture.repo.canonicalize().unwrap().join(dir);
        assert!(lists(&settings, deny, path.to_str().unwrap()), "{dir}");
    }
    assert!(fixture.repo.join(".claude").is_dir());
    assert_eq!(settings["sandbox"]["enabled"], true);
    assert!(lists(
        &settings,
        allow,
        capsule.scratch_dir.to_str().unwrap()
    ));
    assert!(lists(&settings, allow, "doc/loom/knowledge/**"));
    assert!(!lists(&settings, allow, "leftover/**"));
    assert!(!settings
        .pointer(deny)
        .unwrap()
        .to_string()
        .contains("knowledge"));
    let expected = ["--settings", &capsule.settings_path, "--setting-sources"];
    assert_eq!(capsule.args[..3], expected);
    assert_eq!(capsule.args[3..], ["user,project", "--strict-mcp-config"]);
}

#[test]
fn a_host_that_cannot_confine_is_refused_and_nothing_is_written() {
    let mut fixture = fixture();
    let refusal = require_host(&fixture.host, || Some("no sandbox here".to_owned()));
    assert_eq!(refusal.unwrap_err().to_string(), "no sandbox here");

    fixture.host.capsule_support.settings = false;
    let error = prepare_with(&fixture.host, &fixture.repo).err().unwrap();
    assert!(error.to_string().contains("--settings"), "{error:#}");
    assert!(!fixture.work_dir.join("capsules").exists());
    assert!(!fixture.host.scratch_root.exists());
}

#[test]
fn a_failure_after_the_scratch_directory_leaves_neither_it_nor_a_capsule() {
    let mut fixture = fixture();
    fixture.host.facts.hook_path = vec![PathBuf::from("/a:b")];
    let none = SignInEnv::default();
    assert!(prepare_confined(&fixture.host, &fixture.repo, Vec::new(), &none).is_err());
    for dir in [fixture.work_dir.join("capsules"), fixture.host.scratch_root] {
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
    }
}

#[test]
fn claude_gets_its_credentials_and_the_agents_commands_do_not() {
    let fixture = fixture();
    let login = fixture.temp.path().join(".credentials.json");
    std::fs::write(&login, "{}").unwrap();
    let config_dir = fixture.temp.path().to_str().unwrap();
    let (capsule, settings) = prepare(
        &fixture,
        &[
            ("ANTHROPIC_API_KEY", "invented-key"),
            ("AWS_SECRET_ACCESS_KEY", "invented-secret"),
            ("AWS_REGION", "eu-west-1"),
            ("AWS_fn%%", "() { :; }"),
            ("HTTPS_PROXY", "http://user:pw@proxy.example"),
            ("CLAUDE_CONFIG_DIR", config_dir),
            ("GITHUB_TOKEN", "canary"),
            ("LOOM_STAGE_ID", "canary"),
        ],
    );
    let has = |name: &str| capsule.env.iter().any(|(held, _)| held == name);
    let denied = |name: &str| lists(&settings, "/sandbox/credentials/envVars", name);

    let key = (SESSION_KEY_ENV.into(), "invented-key".into());
    assert!(capsule.env.contains(&key));
    for secret in [SESSION_KEY_ENV, "AWS_SECRET_ACCESS_KEY", "HTTPS_PROXY"] {
        assert!(has(secret) && denied(secret), "{secret}");
    }
    for location in ["AWS_REGION", CONFIG_DIR_ENV] {
        assert!(has(location) && !denied(location), "{location}");
    }
    for dropped in [
        "ANTHROPIC_API_KEY",
        "AWS_fn%%",
        "GITHUB_TOKEN",
        "LOOM_STAGE_ID",
    ] {
        assert!(!has(dropped), "{dropped}");
    }
    let helper = settings["apiKeyHelper"].as_str().unwrap();
    assert!(helper.contains(SESSION_KEY_ENV));
    assert!(!settings.to_string().contains("invented"));
    let login = format!("/{}", login.canonicalize().unwrap().display());
    assert!(lists(&settings, "/sandbox/filesystem/denyRead", &login));
}

fn signed_in(source: &[(&str, &str)]) -> SignInEnv {
    SignInEnv::from_source(source.iter().copied())
}

#[test]
fn a_gateway_url_keeps_every_sign_in_variable_without_a_probe() {
    let held = signed_in(&[
        ("ANTHROPIC_BASE_URL", "invented"),
        ("ANTHROPIC_AUTH_TOKEN", "invented"),
    ]);
    let chosen = operator_sign_in(held.clone(), || panic!("must not probe"));
    assert_eq!(chosen.pairs(), held.pairs());
}

#[test]
fn a_working_login_keeps_the_key_out_and_passes_custom_headers_alone() {
    let key = ("ANTHROPIC_API_KEY", "invented-key");
    let headers = ("ANTHROPIC_CUSTOM_HEADERS", "invented-header");
    assert!(operator_sign_in(signed_in(&[key]), SignInEnv::default).is_empty());

    let held = signed_in(&[key, headers]);
    let logged_in = operator_sign_in(held.clone(), SignInEnv::default);
    assert_eq!(logged_in.pairs(), signed_in(&[headers]).pairs());
    let logged_out = operator_sign_in(held.clone(), || held.clone());
    assert_eq!(logged_out.pairs(), held.pairs());
}

#[test]
fn a_gateway_keeps_the_operators_own_api_key_helper_in_place_of_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    let home = dir.path().join("home");
    for scope in [home.join(".claude"), repo.join(".claude")] {
        std::fs::create_dir_all(scope).unwrap();
    }
    let source: Environment = vec![("HOME".into(), home.clone().into())];
    let key = ("ANTHROPIC_API_KEY", "invented-key");
    let url = ("ANTHROPIC_BASE_URL", "invented-url");
    let held = signed_in(&[key, url]);
    let chosen = || beside_operator_helper(&repo, &source, held.clone()).pairs();
    let without_key = signed_in(&[url]).pairs();

    assert_eq!(chosen(), held.pairs());
    for scope in [&home, &repo] {
        let settings = scope.join(".claude/settings.json");
        for unusable in ["{", "{}"] {
            std::fs::write(&settings, unusable).unwrap();
            assert_eq!(chosen(), held.pairs(), "{unusable}");
        }
        std::fs::write(&settings, r#"{"apiKeyHelper": "printf invented"}"#).unwrap();
        assert_eq!(chosen(), without_key, "{}", scope.display());
        std::fs::remove_file(&settings).unwrap();
    }

    let local = repo.join(".claude/settings.local.json");
    std::fs::write(local, r#"{"apiKeyHelper": "printf invented"}"#).unwrap();
    assert_eq!(chosen(), held.pairs(), "the session does not load it");
}

#[test]
fn a_helper_the_session_does_not_need_is_removed() {
    let mut settings = json!({ "apiKeyHelper": "printf stale" });
    set_api_key_helper(&mut settings, &SignInEnv::default());
    assert_eq!(settings, json!({}));
}

#[test]
fn gateway_secrets_reach_claude_and_not_the_agents_commands() {
    let fixture = fixture();
    let secrets = [
        ("ANTHROPIC_API_KEY", "invented-key"),
        ("ANTHROPIC_AUTH_TOKEN", "invented-token"),
        ("ANTHROPIC_CUSTOM_HEADERS", "invented-header"),
    ];
    let (capsule, settings) = prepare(&fixture, &secrets);
    for name in [
        SESSION_KEY_ENV,
        "ANTHROPIC_AUTH_TOKEN",
        "ANTHROPIC_CUSTOM_HEADERS",
    ] {
        assert!(capsule.env.iter().any(|(held, _)| held == name), "{name}");
        assert!(
            lists(&settings, "/sandbox/credentials/envVars", name),
            "{name}"
        );
    }
}

/// A refused value must not reach the session: its caches are not granted.
#[test]
fn the_session_gets_the_relocated_tool_homes_loom_accepts_and_no_other() {
    let mut fixture = fixture();
    let base = fixture.temp.path().canonicalize().unwrap();
    let (home, cargo) = (base.join("home"), base.join("opt/cargo"));
    for dir in [&home, &cargo] {
        std::fs::create_dir_all(dir).unwrap();
    }
    fixture.host.home = Some(home.clone());
    let _variables = HostVariables::set(&[("CARGO_HOME", &cargo), ("RUSTUP_HOME", &home)]);
    let source = [
        ("CARGO_HOME", cargo.to_str().unwrap()),
        ("RUSTUP_HOME", home.to_str().unwrap()),
    ];

    let (capsule, settings) = prepare(&fixture, &source);

    let exported = (OsString::from("CARGO_HOME"), OsString::from(&cargo));
    assert!(capsule.env.contains(&exported));
    let refused = capsule.env.iter().any(|(name, _)| name == "RUSTUP_HOME");
    assert!(!refused);
    let registry = cargo.join("registry").display().to_string();
    assert!(lists(
        &settings,
        "/sandbox/filesystem/allowWrite",
        &registry
    ));
}

#[test]
fn a_moved_config_directory_gets_the_claude_write_denies() {
    let fixture = fixture();
    let config = fixture.temp.path().join("claude-config");
    std::fs::create_dir_all(config.join("hooks")).unwrap();
    for file in ["settings.json", ".claude.json"] {
        std::fs::write(config.join(file), "{}").unwrap();
    }
    let (_, settings) = prepare(&fixture, &[(CONFIG_DIR_ENV, config.to_str().unwrap())]);
    let config = config.canonicalize().unwrap();
    let write = "/sandbox/filesystem/denyWrite";
    for (name, tail) in [
        ("hooks", "/**"),
        ("settings.json", ""),
        (".claude.json", ""),
    ] {
        let path = config.join(name).display().to_string();
        assert!(lists(&settings, write, &path), "{name}");
        let rule = format!("Edit(/{path}{tail})");
        assert!(lists(&settings, "/permissions/deny", &rule), "{rule}");
    }
    let absent = config.join("plugins").display().to_string();
    assert!(!settings.to_string().contains(&absent));
}

const FILE_TOOLS: [&str; 7] = [
    "Read",
    "Glob",
    "Grep",
    "Edit",
    "MultiEdit",
    "Write",
    "NotebookEdit",
];

#[test]
fn the_file_tools_are_bound_by_the_credential_hook_and_no_read_rule() {
    let fixture = fixture();
    let (capsule, settings) = prepare(&fixture, &[]);

    let deny = settings.pointer("/permissions/deny").unwrap();
    for rule in deny.as_array().unwrap() {
        assert!(!rule.as_str().unwrap().starts_with("Read("), "{rule}");
    }
    let hooks = settings.pointer("/hooks/PreToolUse").unwrap();
    for tool in FILE_TOOLS {
        let wired = hooks.as_array().unwrap().iter().any(|entry| {
            let command = entry["hooks"][0]["command"].as_str().unwrap();
            entry["matcher"] == tool && command.ends_with("credential-guard.sh")
        });
        assert!(wired, "{tool}");
    }
    let marker = (
        OsString::from("LOOM_OPERATOR_CAPSULE"),
        OsString::from(&capsule.settings_path),
    );
    assert!(capsule.env.contains(&marker));
    for stage in ["LOOM_STAGE_ID", "LOOM_SESSION_ID", "LOOM_WORK_DIR"] {
        assert!(
            !capsule.env.iter().any(|(name, _)| name == stage),
            "{stage}"
        );
    }
}

/// The exit code of the fixture's installed `credential-guard.sh` for one file
/// tool call on `path`, in a session holding only `LOOM_OPERATOR_CAPSULE`.
fn guard(fixture: &Fixture, capsule: &str, tool: &str, path: &Path) -> Option<i32> {
    let hooks = fixture.host.facts.hooks_dir.as_ref().unwrap();
    let payload = json!({
        "tool_name": tool,
        "tool_input": { "file_path": path, "pattern": "x" },
        "cwd": fixture.repo,
    });
    let mut command = Command::new("bash");
    command
        .arg(hooks.join("credential-guard.sh"))
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", fixture.temp.path())
        .env("CLAUDE_PROJECT_DIR", &fixture.repo)
        .env("LOOM_OPERATOR_CAPSULE", capsule)
        .current_dir(&fixture.repo)
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    let mut hook = StandIn::exits_alone(&mut command);
    let stdin = hook.child().stdin.take().unwrap();
    serde_json::to_writer(stdin, &payload).unwrap();
    hook.wait_within(HOOK_BOUND).code()
}

#[test]
fn the_hook_applies_the_capsule_read_denies_to_an_operator_session() {
    let fixture = fixture();
    let secret = fixture.temp.path().join("aws-config");
    std::fs::write(&secret, "secret").unwrap();
    let source = [("AWS_CONFIG_FILE", secret.to_str().unwrap())];
    let (capsule, _) = prepare(&fixture, &source);
    let read = |path: &Path| guard(&fixture, &capsule.settings_path, "Read", path);

    assert_eq!(read(&secret), Some(2));
    assert_eq!(read(&fixture.repo.join("src/a.rs")), Some(0));
    let history = fixture.work_dir.join("terminal-history/s.terminal");
    assert_eq!(read(&history), Some(2));
    let walk = guard(&fixture, &capsule.settings_path, "Grep", &fixture.work_dir);
    assert_eq!(walk, Some(2), "a search rooted at the state root");
}

#[test]
fn the_hook_fails_closed_when_the_capsule_is_missing_or_malformed() {
    let fixture = fixture();
    let ordinary = fixture.repo.join("src/a.rs");
    let capsule = fixture.temp.path().join("capsule.json");
    let path = capsule.to_str().unwrap();
    assert_eq!(guard(&fixture, path, "Read", &ordinary), Some(2));
    assert_eq!(guard(&fixture, "", "Read", &ordinary), Some(2), "empty");
    std::fs::write(&capsule, "{ not json").unwrap();
    assert_eq!(guard(&fixture, path, "Read", &ordinary), Some(2));
}

#[test]
fn secret_files_named_by_provider_variables_are_read_denied() {
    let fixture = fixture();
    let temp = fixture.temp.path().canonicalize().unwrap();
    let files = [
        "GOOGLE_APPLICATION_CREDENTIALS",
        "AWS_SHARED_CREDENTIALS_FILE",
        "AWS_WEB_IDENTITY_TOKEN_FILE",
        "AWS_CONFIG_FILE",
        "CLAUDE_CODE_CLIENT_KEY",
        "ANTHROPIC_IDENTITY_TOKEN_FILE",
        "AZURE_FEDERATED_TOKEN_FILE",
        "AZURE_CLIENT_CERTIFICATE_PATH",
        "AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE",
    ];
    let mut source = Vec::new();
    for name in files {
        let file = temp.join(name.to_lowercase());
        std::fs::write(&file, "secret").unwrap();
        source.push((name, file.display().to_string()));
    }
    for name in ["CLOUDSDK_CONFIG", "AZURE_CONFIG_DIR"] {
        let dir = temp.join(name.to_lowercase());
        std::fs::create_dir(&dir).unwrap();
        source.push((name, dir.display().to_string()));
    }
    let pairs: Vec<_> = source.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let (_, settings) = prepare(&fixture, &pairs);

    for (name, path) in &source {
        let denied = format!("/{path}");
        assert!(
            lists(&settings, "/sandbox/filesystem/denyRead", &denied),
            "{name}"
        );
    }
}

#[test]
fn claude_gets_its_tls_and_login_endpoint_variables() {
    let fixture = fixture();
    let tls = [
        "NODE_TLS_REJECT_UNAUTHORIZED",
        "NODE_USE_SYSTEM_CA",
        "CLAUDE_CODE_CERT_STORE",
    ];
    let url = "CLAUDE_CODE_CUSTOM_OAUTH_URL";
    let mut source: Vec<_> = tls.iter().map(|name| (*name, "1")).collect();
    source.push((url, "https://login.example"));
    let (capsule, settings) = prepare(&fixture, &source);
    let has = |name: &str| capsule.env.iter().any(|(held, _)| held == name);
    let denied = |name: &str| lists(&settings, "/sandbox/credentials/envVars", name);

    for name in tls {
        assert!(has(name) && !denied(name), "{name}");
    }
    assert!(has(url) && denied(url), "{url}");
}
