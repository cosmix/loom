//! The masks in a Linux launch: their place in the arguments of Codex and agy
//! launches, writable and read-only, and what a real boundary then refuses.
//! File contents are made up.
use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use super::agy_linux_tests::AgyFixture;
use super::codex_home_tests::RealFixture;
use super::spawn_payload;
use super::tests::{bind_sources, canonical_tempdir, finish, no_boundary, no_bwrap, position, sh};
use crate::user_config::redirect_user_config;

const NULL: &str = "/dev/null";

fn put(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "FAKE=1\n").unwrap();
}

/// Asserts `args` masks exactly `files` of `w`, after every other bind.
fn assert_masked(args: &[OsString], w: &Path, files: &[&str]) {
    let sources = bind_sources(args);
    let first = sources
        .iter()
        .position(|(_, source)| source == Path::new(NULL))
        .expect("a mask");
    assert_eq!(sources.len() - first, files.len(), "{args:?}");
    assert!(
        sources[first..]
            .iter()
            .all(|(flag, source)| flag == "--ro-bind" && source == Path::new(NULL)),
        "{args:?}"
    );
    for file in files {
        let path = w.join(file);
        let mask = ["--ro-bind".as_ref(), NULL.as_ref(), path.as_os_str()];
        assert!(position(args, &mask).is_some(), "{file}: {args:?}");
    }
}

#[test]
fn a_codex_launch_masks_after_every_bind() {
    if no_bwrap("a_codex_launch_masks_after_every_bind") {
        return;
    }
    let fixture = RealFixture::new();
    for file in [".env", ".env.example", ".claude/.credentials.json"] {
        put(&fixture.w.join(file));
    }
    let masked = [".env", ".claude/.credentials.json"];
    assert_masked(&fixture.argv(), &fixture.w, &masked);
}

#[test]
fn an_agy_launch_masks_writable_and_read_only() {
    if no_bwrap("an_agy_launch_masks_writable_and_read_only") {
        return;
    }
    let fixture = AgyFixture::new();
    for file in [".env", "app/.env.local", "app/.env.example"] {
        put(&fixture.w.join(file));
    }
    for writable in [true, false] {
        let args = fixture.argv(writable);
        assert_masked(&args, &fixture.w, &[".env", "app/.env.local"]);
    }
}

#[test]
fn a_running_boundary_cannot_open_or_move_a_masked_file() {
    if no_boundary("a_running_boundary_cannot_open_or_move_a_masked_file") {
        return;
    }
    let (_tmp, w) = canonical_tempdir();
    for file in [".env", ".env.example", "app/.env.local", "conf/dev"] {
        put(&w.join(file));
    }
    std::os::unix::fs::symlink("conf/dev", w.join(".envrc")).unwrap();
    let script = format!(
        "cd {} || exit 9
         for f in .env app/.env.local .envrc conf/dev; do cat $f && exit 1; done
         echo x > .env && exit 2
         mv .env moved && exit 3
         ln .env linked && exit 4
         mv app apps && cat apps/.env.local && exit 5
         cat .env.example",
        w.display()
    );
    let boundary = spawn_payload(&w, Path::new("/bin/sh"), &sh(&script)).unwrap();
    let done = finish(boundary, Duration::from_secs(20));
    assert!(done.status.success(), "{:?}: {}", done.status, done.stderr);
    assert_eq!(done.stdout, "FAKE=1\n", "only the template is readable");
    let denied = done.stderr.matches("Permission denied").count();
    assert!(denied >= 6, "{}", done.stderr);
    let kept = std::fs::read_to_string(w.join(".env")).unwrap();
    assert_eq!(kept, "FAKE=1\n", "the host file is untouched");
}

#[test]
fn a_running_boundary_cannot_open_extra_files_or_a_closed_directory() {
    if no_boundary("a_running_boundary_cannot_open_extra_files_or_a_closed_directory") {
        return;
    }
    let (_tmp, w) = canonical_tempdir();
    let config = w.parent().unwrap().join(format!(
        "{}-config.toml",
        w.file_name().unwrap().to_str().unwrap()
    ));
    let lists = "[guard]\nsensitive_files_extra = \"*.sql,ops/keys/\"\n";
    std::fs::write(&config, lists).unwrap();
    let _redirect = redirect_user_config(config.clone());
    for file in ["app/dump.sql", "ops/keys/deep/a", "ops/readme"] {
        put(&w.join(file));
    }
    let script = format!(
        "cd {} || exit 9
         cat app/dump.sql && exit 1
         cat ops/keys/deep/a && exit 2
         ls ops/keys && exit 3
         echo x > ops/keys/new && exit 4
         chmod 700 ops/keys && exit 5
         mv ops/keys ops/other && exit 6
         cat ops/readme",
        w.display()
    );
    let boundary = spawn_payload(&w, Path::new("/bin/sh"), &sh(&script)).unwrap();
    let done = finish(boundary, Duration::from_secs(20));
    std::fs::remove_file(config).unwrap();
    assert!(done.status.success(), "{:?}: {}", done.status, done.stderr);
    assert_eq!(done.stdout, "FAKE=1\n", "only the readme is readable");
    assert!(w.join("ops/keys/deep/a").exists(), "the host is untouched");
    assert!(!w.join("ops/keys/new").exists());
}
