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
fn the_secrets_of_other_ecosystems_are_recognised() {
    for name in [
        ".dev.vars",
        ".dev.vars.production",
        "credentials",
        "credentials.yaml",
        "credentials.yml",
        "credentials.toml",
        "credentials.ini",
        ".secrets",
        "secrets.ini",
        "secrets.properties",
        ".vault-token",
        ".dockercfg",
        ".my.cnf",
        ".s3cfg",
        ".boto",
        "kubeconfig",
        ".kubeconfig",
        "rclone.conf",
        "secring.gpg",
        "local.settings.json",
        "terraform.tfvars",
        "terraform.tfstate",
        "terraform.tfstate.backup",
        "AuthKey_1.p8",
        "team.kdbx",
        "prod.tfstate",
        "ci.agekey",
        "office.ovpn",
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
        ".dev.vars.example",
        "credentials.rs",
        "credentials.py",
        "secrets.go",
        "credentials.yml.enc",
        "export-credentials",
        "kubeconfig.go",
        "prod.tfvars",
        "appsettings.Production.json",
        "wp-config.php",
        "application.properties",
        "google-services.json",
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
    assert!(super::names::is_system_file(
        "ca-bundle.crt",
        1000,
        0o100600
    ));
    assert!(super::names::is_system_file("anything.pem", 0, 0o100644));
    assert!(!super::names::is_system_file("server.key", 0, 0o100600));
    assert!(!super::names::is_system_file("project-env", 1000, 0o100644));
}

#[test]
fn a_brace_list_in_a_glob_is_refused_with_a_reason() {
    for raw in ["*.{pem,key}", "conf/{a}.env"] {
        let error = check_list(raw).unwrap_err().to_string();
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
        assert!(check_list(glob).is_err(), "{glob}");
        let policy = SensitiveFiles::with_allow(&[glob]);
        assert!(matched(&policy, "/repo/dir/.env"), "{glob}");
    }
    check_list("").unwrap();
    check_list(" tests/fixtures/*.pem , .env.test ,").unwrap();
    assert!(check_list(".env.test,*").is_err());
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

fn extras(extra: &[&str]) -> SensitiveFiles {
    SensitiveFiles::with_lists(extra, &[])
}

#[test]
fn an_extra_glob_closes_files_and_the_allow_list_wins() {
    let policy = SensitiveFiles::with_lists(&["*.sql", "config/prod.yaml"], &["seed.sql", ".env"]);
    for path in [
        "/repo/a.SQL",
        "a.sql",
        "/repo/config/prod.yaml",
        "/repo/id_rsa",
    ] {
        assert!(matched(&policy, path), "{path}");
    }
    for path in [
        "/repo/seed.sql",
        "/repo/.env",
        "/repo/myconfig/prod.yaml",
        "/repo/prod.yaml",
    ] {
        assert!(!matched(&policy, path), "{path}");
    }
}

#[test]
fn a_directory_entry_covers_everything_below_it() {
    for entry in ["ops/keys/", "ops/keys/**", "./ops/keys/", "**/ops/keys/"] {
        let policy = extras(&[entry]);
        for path in [
            "/r/ops/keys/a",
            "/r/x/ops/keys/deep/er/b",
            "ops/keys/a",
            "/r/OPS/Keys/a",
        ] {
            assert!(matched(&policy, path), "{entry} {path}");
        }
        for path in [
            "/r/ops/keys",
            "/r/keys/a",
            "/r/ops/keys/../a",
            "/r/myops/keys/a",
        ] {
            assert!(!matched(&policy, path), "{entry} {path}");
        }
        assert!(policy.closes_dir(Path::new("/r/ops/keys")), "{entry}");
        assert!(policy.closes_dir(Path::new("/r/ops/keys/deep")), "{entry}");
        assert!(!policy.closes_dir(Path::new("/r/ops")), "{entry}");
    }
}

#[test]
fn an_absolute_or_home_entry_names_one_place() {
    let home = dirs::home_dir().unwrap();
    let policy =
        SensitiveFiles::with_lists(&["/srv/keys/", "~/vault/", "~/x.txt"], &["~/vault/ok"]);
    assert!(matched(&policy, "/srv/keys/a/b"));
    assert!(!matched(&policy, "/other/srv/keys/a"));
    for (name, closed) in [
        ("vault/a", true),
        ("x.txt", true),
        ("vault/ok", false),
        ("y/x.txt", false),
    ] {
        assert_eq!(policy.matches(&home.join(name)), closed, "{name}");
    }
}

#[test]
fn an_absolute_entry_holds_for_both_spellings_of_a_linked_path() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    fs::create_dir(base.join("real")).unwrap();
    std::os::unix::fs::symlink(base.join("real"), base.join("alias")).unwrap();
    let policy = extras(&[&format!("{}/alias/keys/", base.display())]);
    for name in ["alias/keys/a", "real/keys/a"] {
        assert!(policy.matches(&base.join(name)), "{name}");
    }
}

#[test]
fn an_entry_naming_a_project_holds_in_its_stage_worktrees() {
    let policy = SensitiveFiles::with_lists(&["shop/ops/"], &["shop/ci/dev.env"]);
    assert!(matched(&policy, "/src/shop/.worktrees/stage-1/ops/key"));
    assert!(!matched(&policy, "/src/other/.worktrees/stage-1/ops/key"));
    assert!(!matched(&policy, "/src/shop/.worktrees/stage-1/ci/dev.env"));
}

#[test]
fn a_directory_entry_for_everything_or_a_climbing_one_is_refused() {
    for glob in ["/", "*/", "**/", "~/", "~/**", "./", "../keys/", "a/../b"] {
        assert!(check_list(glob).is_err(), "{glob}");
        assert!(!extras(&[glob]).has_extras(), "{glob}");
    }
}

#[test]
fn load_reads_the_extra_list_and_a_broken_config_leaves_the_built_in_names() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let _redirect = redirect_user_config(path.clone());
    let both =
        "[guard]\nsensitive_files_extra = \"a[, *.sql\"\nsensitive_files_allow = \"b.sql\"\n";
    fs::write(&path, both).unwrap();
    for policy in [SensitiveFiles::load(), SensitiveFiles::load_quietly()] {
        assert!(matched(&policy, "/r/a.sql") && matched(&policy, "/r/.env"));
        assert!(!matched(&policy, "/r/b.sql"));
    }
    fs::write(&path, "[guard\n").unwrap();
    assert!(matched(&SensitiveFiles::load_quietly(), "/r/.env"));
}

#[test]
fn both_lists_take_every_entry_form() {
    let home = dirs::home_dir().unwrap();
    let file = home.join("shop/ops/keys/a.pem");
    for entry in [
        "*.pem",
        "ops/*/*.pem",
        "ops/",
        "ops/keys/**",
        "~/shop/ops/",
        "~/shop/ops/keys/a.pem",
    ] {
        assert!(extras(&[entry]).names_extra(&file), "{entry}");
        assert!(
            !SensitiveFiles::with_allow(&[entry]).matches(&file),
            "{entry}"
        );
        assert!(
            !SensitiveFiles::with_lists(&["ops/"], &[entry]).matches(&file),
            "{entry}"
        );
    }
}

#[test]
fn a_helm_template_is_no_secret_unless_an_entry_closes_it() {
    let policy = extras(&[]);
    for path in ["/r/chart/templates/secrets.yaml", "templates/secrets.yml"] {
        assert!(!matched(&policy, path), "{path}");
        assert!(matched(&extras(&["templates/"]), path), "{path}");
    }
    for path in [
        "/r/templates/prod/secrets.yaml",
        "/r/mytemplates/secrets.yaml",
        "/r/templates/secrets.json",
        "secrets.yaml",
    ] {
        assert!(matched(&policy, path), "{path}");
    }
}
