//! The Seatbelt rules for the files found, evaluated with the SBPL reader of
//! `seatbelt_profile_contract_tests.rs`: rendered, never launched on this host.
//! File contents are made up.
use std::path::Path;

use super::super::seatbelt_profile::{profile, SeatbeltBoundarySpec, SeatbeltHome};
use super::super::seatbelt_profile_contract_tests::{permits, rules, Target};
use super::seatbelt_rules;
use crate::fs::sensitive::{tree, SensitiveFiles};

/// A Codex boundary spec over the worktree `w` below a canonical temp root.
fn spec(w: &Path, writable: bool) -> SeatbeltBoundarySpec {
    let root = w.parent().unwrap();
    for dir in ["codex-home/sessions", "tmp"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    SeatbeltBoundarySpec {
        worktree: w.to_path_buf(),
        tmp: root.join("tmp"),
        home: SeatbeltHome::Codex(root.join("codex-home")),
        read_roots: vec![w.to_path_buf()],
        protected: vec![w.join(".git")],
        hidden: Vec::new(),
        proxy_socket: root.join("proxy/p.sock"),
        bridge_port: 40123,
        worktree_writable: writable,
    }
}

const READ: &str = "file-read-data";
const WRITES: [&str; 3] = ["file-write-create", "file-write-data", "file-write-unlink"];

#[test]
fn the_seatbelt_rules_deny_the_files_found_and_nothing_else() {
    let (_dir, w) = tree(&[".env", ".env.example", "app/conf/.env.local", "app/ok.pem"]);
    for writable in [true, false] {
        let mut text = profile(&spec(&w, writable)).unwrap();
        let policy = SensitiveFiles::with_allow(&["ok.pem"]);
        text.push_str(&seatbelt_rules(&w, &policy).unwrap());
        let rules = rules(&text);
        let expect = |op: &str, path: &Path, granted: bool| {
            let path = path.to_str().unwrap();
            let actual = permits(&rules, op, &Target::File(path));
            assert_eq!(actual, granted, "{op} on {path}:\n{text}");
        };
        for name in [".env", "app/conf/.env.local"] {
            let data = Path::new("/System/Volumes/Data");
            let file = w.join(name);
            for path in [data.join(file.strip_prefix("/").unwrap()), file] {
                expect(READ, &path, false);
                expect("file-read-metadata", &path, true);
                WRITES.iter().for_each(|op| expect(op, &path, false));
            }
        }
        for name in [".env.example", "app/ok.pem", "app/conf/new"] {
            expect(READ, &w.join(name), true);
            WRITES
                .iter()
                .for_each(|op| expect(op, &w.join(name), writable));
        }
        // A renamed parent would carry the file away from its rule.
        for dir in ["app", "app/conf"] {
            expect("file-write-unlink", &w.join(dir), false);
        }
    }
}

#[test]
fn a_worktree_without_sensitive_files_adds_no_seatbelt_rule() {
    let (_dir, w) = tree(&[".env.example", "src/main.rs"]);
    let policy = SensitiveFiles::with_allow(&[]);
    assert_eq!(seatbelt_rules(&w, &policy).unwrap(), "");
}

#[test]
fn a_path_no_profile_can_name_does_not_stop_the_launch() {
    let (_dir, w) = tree(&["a\u{1}.pem", "b.pem"]);
    let policy = SensitiveFiles::with_allow(&[]);
    let text = seatbelt_rules(&w, &policy).unwrap();
    assert!(text.contains("b.pem") && !text.contains("a\u{1}"), "{text}");
}

#[test]
fn the_seatbelt_rules_deny_extra_files_and_closed_directories() {
    let (_dir, w) = tree(&["app/dump.sql", "ops/keys/a", "ops/readme"]);
    let policy = SensitiveFiles::with_lists(&["*.sql", "ops/keys/"], &[]);
    let mut text = profile(&spec(&w, true)).unwrap();
    text.push_str(&seatbelt_rules(&w, &policy).unwrap());
    let rules = rules(&text);
    let permitted = |op: &str, name: &str| {
        let path = w.join(name);
        permits(&rules, op, &Target::File(path.to_str().unwrap()))
    };
    for name in ["app/dump.sql", "ops/keys/a", "ops/keys/later"] {
        assert!(!permitted(READ, name), "{name}:\n{text}");
        assert!(WRITES.iter().all(|op| !permitted(op, name)), "{name}");
    }
    assert!(permitted(READ, "ops/readme") && permitted(READ, "app/new"));
    assert!(!permitted("file-write-unlink", "ops"), "the parent stays");
}
