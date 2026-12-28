use std::fs;
use std::path::Path;

use super::*;
use crate::user_config::redirect_user_config;

fn matched(policy: &SensitiveFiles, path: &str) -> bool {
    policy.matches(Path::new(path))
}

#[test]
fn sensitive_names_are_recognised_in_any_case() {
    for name in [
        ".env",
        ".ENV",
        ".envrc",
        ".env.local",
        ".env.production",
        ".env.example.local",
        "prod.env",
        ".netrc",
        "_netrc",
        ".pgpass",
        ".git-credentials",
        ".pypirc",
        ".htpasswd",
        ".credentials.json",
        "Credentials.json",
        "secrets.yaml",
        "secrets.yml",
        "secrets.json",
        "secrets.toml",
        "service-account.json",
        "service_account-prod.JSON",
        "id_rsa",
        "id_dsa",
        "id_ecdsa",
        "id_ed25519",
        "id_ecdsa_sk",
        "id_ed25519_sk",
        "server.pem",
        "tls.key",
        "a.p12",
        "a.pfx",
        "a.jks",
        "release.keystore",
        "putty.ppk",
        ".key",
        ".pem",
    ] {
        assert!(is_sensitive_name(name), "{name}");
    }
}

#[test]
fn ordinary_and_template_names_are_left_alone() {
    for name in [
        ".env.example",
        ".env.local.example",
        ".env.sample",
        ".env.template",
        ".env.tpl",
        ".env.dist",
        ".env.defaults",
        ".env.schema",
        "example.env",
        "sample.env",
        "template.env",
        "environment.ts",
        ".environment",
        "env",
        ".npmrc",
        "id_rsa.pub",
        "keys.rs",
        "secrets.rs",
        "service-account.md",
        "credentials.toml.md",
    ] {
        assert!(!is_sensitive_name(name), "{name}");
    }
}

#[test]
fn only_the_basename_is_judged() {
    let policy = SensitiveFiles::with_allow(&[]);
    assert!(matched(&policy, "/repo/app/.env"));
    assert!(!matched(&policy, "/repo/.env/bin/python"));
    assert!(!matched(&policy, "/"));
}

#[test]
fn a_system_file_is_a_bundle_or_roots_world_readable_file() {
    assert!(super::is_system_file("ca-bundle.crt", 1000, 0o100600));
    assert!(super::is_system_file("anything.pem", 0, 0o100644));
    assert!(!super::is_system_file("server.key", 0, 0o100600));
    assert!(!super::is_system_file("project-env", 1000, 0o100644));
}

#[test]
fn a_brace_list_in_an_allow_glob_is_refused_with_a_reason() {
    for raw in ["*.{pem,key}", "conf/{a}.env"] {
        let error = super::check_allow_list(raw).unwrap_err().to_string();
        assert!(error.contains("braces"), "{raw}: {error}");
    }
}

#[test]
fn a_bare_allow_glob_matches_the_basename() {
    let policy = SensitiveFiles::with_allow(&["*.PEM", ".env.test"]);
    assert!(!matched(&policy, "/repo/certs/a.pem"));
    assert!(!matched(&policy, ".env.test"));
    assert!(matched(&policy, "/repo/.env"));
}

#[test]
fn a_path_allow_glob_matches_whole_trailing_components() {
    let policy = SensitiveFiles::with_allow(&["tests/fixtures/*.pem"]);
    assert!(!matched(&policy, "/repo/tests/fixtures/a.pem"));
    assert!(!matched(&policy, "tests/fixtures/a.pem"));
    assert!(!matched(&policy, "../Tests/Fixtures/a.pem"));
    assert!(matched(&policy, "/repo/mytests/fixtures/a.pem"));
    assert!(matched(&policy, "/repo/tests/fixtures/deep/a.pem"));
    assert!(matched(&policy, "/repo/fixtures/a.pem"));
}

#[test]
fn only_a_double_star_crosses_directories_and_dot_dot_cannot_borrow_one() {
    let policy = SensitiveFiles::with_allow(&["tests/**/*.pem"]);
    assert!(!matched(&policy, "/repo/tests/a/b/c.pem"));
    assert!(matched(&policy, "/repo/tests/../prod/c.pem"));
}

#[test]
fn invalid_and_match_everything_globs_are_refused_and_dropped() {
    for glob in [
        "*", "**", "**/*", "*/**", "/**", "*.*", ".*", "**/.*", "a[", "a**",
    ] {
        assert!(check_allow_list(glob).is_err(), "{glob}");
        let policy = SensitiveFiles::with_allow(&[glob]);
        assert!(matched(&policy, "/repo/dir/.env"), "{glob}");
    }
    check_allow_list("").unwrap();
    check_allow_list(" tests/fixtures/*.pem , .env.test ,").unwrap();
    assert!(check_allow_list(".env.test,*").is_err());
}

#[test]
fn load_reads_the_user_allow_list_and_drops_only_the_bad_entry() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "[guard]\nsensitive_files_allow = \"*, .env.test\"\n").unwrap();
    let _redirect = redirect_user_config(path);
    let policy = SensitiveFiles::load();
    assert!(!matched(&policy, "/repo/.env.test"));
    assert!(matched(&policy, "/repo/.env"));
}
