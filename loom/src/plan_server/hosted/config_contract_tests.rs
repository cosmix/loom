//! Contracts for the hosted settings: `hosted-file-setting-beats-flag`,
//! `hosted-project-file-beats-user-file`, `hosted-check-reports-every-problem`,
//! `entra-app-proxy-defaults` and `operator-note-keeps-no-detail`.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;

use clap::Parser;
use tempfile::TempDir;

use super::check::check;
use super::config::{HostedConfig, IdentityMode, IpNet, ProviderKind};
use super::identity::{Identified, IdentityGate, PersonId};
use crate::cli::PlanServeArgs;
use crate::plan_server::lifecycle::hosted_note;
use crate::test_git::TestRepo;
use crate::user_config::{redirect_user_config, UserConfigRedirect};
use crate::web_server::http::RequestHead;

/// `loom plan`'s flags, parsed as the command line parses them.
#[derive(Parser)]
struct Serve {
    #[command(flatten)]
    args: PlanServeArgs,
}

fn args(flags: &[&str]) -> PlanServeArgs {
    let argv = std::iter::once("loom-plan").chain(flags.iter().copied());
    Serve::try_parse_from(argv)
        .unwrap_or_else(|error| panic!("parse {flags:?}: {error}"))
        .args
}

/// A user file at `<TempDir>/config.toml`, redirected for this thread, holding `text`.
struct UserFile {
    dir: TempDir,
    _redirect: UserConfigRedirect,
}

impl UserFile {
    fn new(text: &str) -> UserFile {
        let dir = tempfile::tempdir().expect("user directory");
        let redirect = redirect_user_config(dir.path().join("config.toml"));
        let file = UserFile {
            dir,
            _redirect: redirect,
        };
        file.write(text);
        file
    }

    fn write(&self, text: &str) {
        std::fs::write(self.dir.path().join("config.toml"), text).expect("write the user file");
    }
}

/// A git repository with no `.loom/work`.
fn repository() -> TempDir {
    TestRepo::new().into_temp_dir()
}

fn project_file(repo: &Path, text: &str) {
    let work = repo.join(".loom/work");
    std::fs::create_dir_all(&work).expect("create .loom/work");
    std::fs::write(work.join("config.toml"), text).expect("write the project file");
}

fn checked(flags: &[&str], cwd: &Path) -> HostedConfig {
    check(&args(flags), cwd)
        .unwrap_or_else(|problems| panic!("check refused:\n{}", problems.join("\n")))
}

fn nets(ranges: &[&str]) -> Vec<IpNet> {
    ranges
        .iter()
        .map(|range| range.parse::<IpNet>().expect("range"))
        .collect()
}

#[test]
fn hosted_file_setting_beats_flag() {
    let user = UserFile::new("[plan]\ntrusted_proxies = \"10.0.0.0/8\"\n");
    let repo = repository();
    let flags = ["--hosted", "--trusted-proxy", "192.168.1.1"];

    let config = checked(&flags, repo.path());
    assert_eq!(
        config.trusted_proxies,
        nets(&["10.0.0.0/8"]),
        "the user file beats the flag"
    );

    user.write("[plan]\n");
    let config = checked(&flags, repo.path());
    assert_eq!(
        config.trusted_proxies,
        nets(&["192.168.1.1/32"]),
        "the flag when no file sets it"
    );
}

#[test]
fn hosted_project_file_beats_user_file() {
    let _user = UserFile::new("[plan]\ntrusted_proxies = \"10.0.0.0/8\"\n");
    let repo = repository();
    project_file(
        repo.path(),
        "[planning]\ntrusted_proxies = \"10.1.0.0/16\"\n",
    );

    let config = checked(&["--hosted", "--trusted-proxy", "192.168.1.1"], repo.path());
    assert_eq!(
        config.trusted_proxies,
        nets(&["10.1.0.0/16"]),
        "the project file wins"
    );
}

#[test]
fn hosted_check_reports_every_problem() {
    let _user = UserFile::new(
        "[plan]\ncolour = \"red\"\nprovider = \"authelia\"\npublic_url = \"ftp://x\"\n\
         port = 70000\nclaude_turns = \"six\"\n",
    );
    let not_a_repository = tempfile::tempdir().expect("plain directory");

    let problems = match check(&args(&["--hosted"]), not_a_repository.path()) {
        Ok(_) => panic!("check accepted a file with five bad settings"),
        Err(problems) => problems,
    };
    let report = problems.join("\n");
    let needles = [
        "plan.colour",
        "plan.sign_out_url",
        "plan.public_url",
        "plan.port",
        "plan.claude_turns",
        "repository",
    ];
    let mut lines = Vec::new();
    for needle in needles {
        let line = problems
            .iter()
            .position(|line| line.to_lowercase().contains(needle))
            .unwrap_or_else(|| panic!("no problem line names {needle}:\n{report}"));
        lines.push(line);
    }
    let mut distinct = lines.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        needles.len(),
        "one line per problem:\n{report}"
    );
}

const ENTRA_USER: &str = "[plan]\nsuperowners = \" ada , bo@example.com,\"\n";
const ENTRA_FLAGS: [&str; 5] = [
    "--hosted",
    "--provider",
    "entra-app-proxy",
    "--trusted-proxy",
    "10.0.0.5",
];
const MICROSOFT_SIGN_OUT: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/logout";

fn connector() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5)), 40_000)
}

fn entra_head(headers: &[(&str, &str)]) -> RequestHead {
    RequestHead {
        method: "GET".into(),
        path: "/api/server".into(),
        query: None,
        upgrade_websocket: false,
        origin: None,
        host: Some("planner.example.com".into()),
        cookie: None,
        content_type: None,
        content_length: None,
        csrf_token: None,
        headers: headers
            .iter()
            .map(|(name, value)| (name.to_ascii_lowercase(), (*value).to_owned()))
            .collect(),
    }
}

fn sign_out(config: &HostedConfig) -> Option<String> {
    IdentityGate::new(config, None).sign_out_url(&entra_head(&[]), connector())
}

fn assert_entra_person(config: &HostedConfig) {
    let head = entra_head(&[
        ("X-Entra-User-Id", "1f2e"),
        ("X-Entra-User-Name", "Ada"),
        ("X-Entra-User-Email", "ada@example.com"),
    ]);
    match IdentityGate::new(config, None).admit(&head, connector(), false) {
        Ok(Identified::Person(person)) => {
            assert_eq!(person.id, PersonId("1f2e".into()));
            assert_eq!(person.display_name, "Ada");
            assert_eq!(person.email.as_deref(), Some("ada@example.com"));
        }
        Ok(_) => panic!("Entra headers from the connector admitted no person"),
        Err(_) => panic!("Entra headers from the connector were refused"),
    }
}

#[test]
fn entra_app_proxy_defaults() {
    let user = UserFile::new(ENTRA_USER);
    let repo = repository();

    let config = checked(&ENTRA_FLAGS, repo.path());
    let provider = config.provider.as_ref().expect("a provider");
    assert!(
        matches!(provider.kind, ProviderKind::EntraAppProxy),
        "entra kind"
    );
    assert!(
        matches!(provider.mode, IdentityMode::Headers),
        "headers mode"
    );
    assert_eq!(
        config.superowners,
        ["ada".to_string(), "bo@example.com".to_string()]
    );
    assert_eq!(sign_out(&config).as_deref(), Some(MICROSOFT_SIGN_OUT));
    assert_entra_person(&config);

    user.write(&format!(
        "{ENTRA_USER}sign_out_url = \"https://login.example.com/out\"\n"
    ));
    let config = checked(&ENTRA_FLAGS, repo.path());
    assert_eq!(
        sign_out(&config).as_deref(),
        Some("https://login.example.com/out")
    );

    user.write(&format!("{ENTRA_USER}identity = \"assertion\"\n"));
    let problems = match check(&args(&ENTRA_FLAGS), repo.path()) {
        Ok(_) => panic!("check accepted entra-app-proxy in assertion mode"),
        Err(problems) => problems,
    };
    let named: Vec<&String> = problems
        .iter()
        .filter(|line| line.contains("plan.identity"))
        .collect();
    assert_eq!(named.len(), 1, "one plan.identity line in {problems:?}");
}

#[test]
fn operator_note_keeps_no_detail() {
    let sentinel = "SENTINEL-7f3a-document-text";
    let event = hosted_note(&format!("summary engine failed: {sentinel}"));
    let line = serde_json::to_string(&event).expect("serialise the note");

    assert!(line.contains("\"note\""), "a note event: {line}");
    assert!(line.contains("summary engine failed"), "{line}");
    assert!(
        !line.contains(sentinel),
        "the note carries the detail: {line}"
    );
}
