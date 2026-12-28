//! The project's sensitive files in a planning session's `denyRead`. File contents are made up.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;

use serde_json::Value;

use super::tests_kinds::Fixture;
use super::tests_kinds_fixture::kinds;
use super::{assert_planning_settings, read_denies};
use crate::user_config::{redirect_user_config, UserConfigRedirect};

/// A project holding fake sensitive files, away from the host's config, whose allow list
/// is `allow`.
fn fixture(files: &[&str], allow: &str) -> (Fixture, UserConfigRedirect) {
    fixture_with(files, "", allow)
}

/// [`fixture`] with an extra list as well.
fn fixture_with(files: &[&str], extra: &str, allow: &str) -> (Fixture, UserConfigRedirect) {
    let f = Fixture::new();
    let path = f.home.join("config.toml");
    fs::write(
        &path,
        format!(
            "[guard]\nsensitive_files_extra = \"{extra}\"\nsensitive_files_allow = \"{allow}\"\n"
        ),
    )
    .unwrap();
    let redirect = redirect_user_config(path);
    for file in files {
        let file = f.root.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "KEY=fake\n").unwrap();
    }
    (f, redirect)
}

fn deny_read(settings: &Value) -> Vec<String> {
    settings["sandbox"]["filesystem"]["denyRead"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry.as_str().unwrap().to_owned())
        .collect()
}

/// The `denyRead` entries below the project root, relative to it and sorted, without the
/// state root's own.
fn denied_in_project(f: &Fixture, settings: &Value) -> Vec<String> {
    let prefix = format!("{}/", f.root.display());
    let mut names: Vec<String> = deny_read(settings)
        .iter()
        .filter_map(|entry| entry.strip_prefix(&prefix).map(str::to_owned))
        .filter(|entry| !entry.starts_with(".loom/"))
        .collect();
    names.sort();
    names
}

#[test]
fn every_kind_denies_the_existing_sensitive_files_and_nothing_else() {
    let files = [
        ".env",
        ".env.example",
        "packages/api/.env.local",
        "certs/test.pem",
    ];
    let (f, _config) = fixture(&files, "certs/test.pem");
    for kind in kinds() {
        let settings = f.build(&kind, &[]).unwrap();
        let denied = denied_in_project(&f, &settings);
        assert_eq!(denied, [".env", "packages/api/.env.local"], "{kind:?}");
        assert_planning_settings(&settings, true).unwrap();
    }
}

#[test]
fn extra_files_and_closed_directories_are_denied() {
    let files = [
        ".env",
        "db/dump.sql",
        "db/seed.sql",
        "ops/keys/deep/a",
        "ops/readme",
        "vault/a",
        "vault/README.md",
    ];
    let (f, _config) = fixture_with(&files, "*.sql,ops/keys/,vault/", "seed.sql,vault/README.md");
    for kind in kinds() {
        let settings = f.build(&kind, &[]).unwrap();
        let denied = denied_in_project(&f, &settings);
        assert_eq!(
            denied,
            [".env", "db/dump.sql", "ops/keys", "vault/a"],
            "{kind:?}"
        );
        assert_planning_settings(&settings, true).unwrap();
    }
}

#[test]
fn the_guard_read_denies_do_not_walk_the_project() {
    let (f, _config) = fixture(&[".env"], "");
    let reads = read_denies(&f.home, &f.root, &f.runtime.dir, f.session.path()).unwrap();
    assert!(
        !reads.denied.iter().any(|entry| entry.ends_with(".env")),
        "{reads:?}"
    );
}

#[test]
fn a_link_out_of_the_project_denies_its_target_file_only() {
    let (f, _config) = fixture(&[], "");
    let outside = f.home.join("dotfiles/project-env");
    fs::create_dir_all(outside.parent().unwrap()).unwrap();
    fs::write(&outside, "KEY=fake\n").unwrap();
    symlink(&outside, f.root.join(".env")).unwrap();
    // Turning an env file off by linking it to the null device must not deny the device.
    symlink("/dev/null", f.root.join(".envrc")).unwrap();
    let denied = deny_read(&f.build(&kinds()[0], &[]).unwrap());
    assert!(
        denied.contains(&outside.display().to_string()),
        "{denied:?}"
    );
    assert!(
        !denied.iter().any(|entry| entry == "/dev/null"),
        "{denied:?}"
    );
}

#[test]
fn a_glob_character_is_spelled_literally_or_left_out() {
    let files = ["app/[slug]/.env", "a*b/.env", "c?d/.env", ".env"];
    let (f, _config) = fixture(&files, "");
    let settings = f.build(&kinds()[0], &[]).unwrap();
    assert_eq!(
        denied_in_project(&f, &settings),
        [".env", "app/[[]slug]/.env"]
    );
}

#[test]
fn a_path_that_is_not_utf8_does_not_fail_the_session() {
    let (f, _config) = fixture(&[".env"], "");
    // Below the docs root, so that no write list has to name it.
    let dir = f.root.join("doc").join(OsStr::from_bytes(b"bad\xff"));
    // Some filesystems refuse such a name; there is nothing to leave out then.
    if fs::create_dir(&dir).is_err() {
        return;
    }
    fs::write(dir.join(".env"), "KEY=fake\n").unwrap();
    let settings = f.build(&kinds()[0], &[]).unwrap();
    assert_eq!(denied_in_project(&f, &settings), [".env"]);
}

#[test]
fn without_the_os_sandbox_there_is_no_list() {
    let (f, _config) = fixture(&[".env"], "");
    let kind = kinds()[0].clone();
    let settings = super::build_settings(
        &f.inputs(&kind, false),
        &crate::planning::paths::LockedSet::scan(&f.root).unwrap(),
        &[],
    )
    .unwrap();
    assert!(settings["sandbox"].get("filesystem").is_none());
}

/// Bash in a planning session can read the whole host, so an entry naming a
/// place outside the project counts too.
#[test]
fn an_absolute_entry_outside_the_project_is_denied() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    for file in ["vault/deep/a", "notes/x.txt", "notes/x.md", "other/.env"] {
        let file = home.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "KEY=fake\n").unwrap();
    }
    let base = home.display();
    let extra = format!("{base}/vault/,{base}/no*/*.txt");
    let (f, _config) = fixture_with(&[], &extra, "");
    let denied = deny_read(&f.build(&kinds()[0], &[]).unwrap());
    let outside = denied
        .iter()
        .filter(|entry| entry.starts_with(&format!("{base}/")));
    let mut outside: Vec<&String> = outside.collect();
    outside.sort();
    assert_eq!(
        outside,
        [&format!("{base}/notes/x.txt"), &format!("{base}/vault")]
    );
}
