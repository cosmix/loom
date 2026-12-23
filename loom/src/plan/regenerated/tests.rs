use std::fs;

use tempfile::TempDir;

use super::*;
use crate::orchestrator::provision::{read_provision_snapshot, write_provision_snapshot};
use crate::plan::schema::ProvisionEntry;

fn entry(paths: &[&str], command: &str, working_dir: &str) -> RegeneratedPath {
    RegeneratedPath {
        paths: paths.iter().map(|path| (*path).to_string()).collect(),
        command: command.to_string(),
        working_dir: working_dir.to_string(),
    }
}

#[test]
fn a_glob_matches_from_the_repository_root() {
    let entries = [
        entry(&["web/dist/**"], "bun run build", "web"),
        entry(&["uv.lock"], "uv lock", "."),
    ];
    assert!(is_regenerated("web/dist/assets/app.js", &entries));
    assert!(is_regenerated("web/dist/index.html", &entries));
    assert!(!is_regenerated("docs/web/dist/a.js", &entries));
    assert!(!is_regenerated("web/distance/a.js", &entries));

    assert!(is_regenerated("uv.lock", &entries));
    assert!(!is_regenerated("sub/uv.lock", &entries));
}

#[test]
fn star_does_not_cross_a_separator() {
    let entries = [entry(&["web/*.js"], "bun run build", "web")];
    assert!(is_regenerated("web/a.js", &entries));
    assert!(!is_regenerated("web/a/b.js", &entries));
}

#[test]
fn globs_are_case_sensitive() {
    let entries = [entry(&["web/dist/**"], "bun run build", "web")];
    assert!(is_regenerated("web/dist/a.js", &entries));
    assert!(!is_regenerated("web/DIST/a.js", &entries));
}

#[test]
fn an_entry_is_joined_to_its_working_dir() {
    assert_eq!(from_root("web", "dist/**"), "web/dist/**");
    assert_eq!(from_root(".", "src/store/*.py"), "src/store/*.py");
    assert_eq!(from_root("loom", "./src/a.rs"), "loom/src/a.rs");
    assert_eq!(from_root("web", "../uv.lock"), "uv.lock");
}

#[test]
fn a_leading_dot_slash_is_dropped() {
    let entries = [entry(&["web/dist/**"], "bun run build", "web")];
    assert!(is_regenerated("./web/dist/a.js", &entries));
}

#[test]
fn a_leading_dot_slash_on_a_glob_is_dropped() {
    let entries = [
        entry(&["./web/dist/**"], "bun run build", "web"),
        entry(&["./uv.lock"], "uv lock", "."),
    ];
    assert!(is_regenerated("web/dist/a.js", &entries));
    assert!(is_regenerated("./uv.lock", &entries));
    assert_eq!(matching("uv.lock", &entries), vec![&entries[1]]);
}

#[test]
fn matching_returns_entries_in_plan_order() {
    let entries = [
        entry(&["web/**"], "bun run all", "web"),
        entry(&["web/dist/**"], "bun run build", "web"),
    ];
    let matched = matching("web/dist/app.js", &entries);
    assert_eq!(matched, vec![&entries[0], &entries[1]]);
    assert!(is_regenerated("web/dist/app.js", &entries));

    assert!(matching("src/main.rs", &entries).is_empty());
    assert!(!is_regenerated("src/main.rs", &entries));
}

#[test]
fn no_entries_match_nothing() {
    assert!(!is_regenerated("web/dist/app.js", &[]));
    assert!(matching("web/dist/app.js", &[]).is_empty());
}

#[test]
fn the_snapshot_round_trips_every_field() {
    let work = TempDir::new().unwrap();
    let entries = vec![
        entry(&["web/dist/**"], "bun run build", "web"),
        entry(&["src/gen/**/*.py", "uv.lock"], "uv lock", "."),
        entry(&["Cargo.lock"], "cargo generate-lockfile", "loom"),
    ];
    write_snapshot(work.path(), &entries).unwrap();
    assert_eq!(read_snapshot(work.path()).unwrap(), entries);
}

#[test]
fn a_second_write_replaces_the_first() {
    let work = TempDir::new().unwrap();
    let first = vec![
        entry(&["web/dist/**"], "bun run build", "web"),
        entry(&["uv.lock"], "uv lock", "."),
    ];
    let second = vec![entry(&["Cargo.lock"], "cargo generate-lockfile", "loom")];
    write_snapshot(work.path(), &first).unwrap();
    write_snapshot(work.path(), &second).unwrap();
    assert_eq!(read_snapshot(work.path()).unwrap(), second);
}

#[test]
fn no_entries_removes_the_section() {
    let work = TempDir::new().unwrap();
    let entries = vec![entry(&["web/dist/**"], "bun run build", "web")];
    write_snapshot(work.path(), &entries).unwrap();
    write_snapshot(work.path(), &[]).unwrap();

    let raw = fs::read_to_string(work.path().join("config.toml")).unwrap();
    assert!(!raw.contains("plan_regenerated"), "{raw}");
    assert!(read_snapshot(work.path()).unwrap().is_empty());
}

#[test]
fn the_snapshot_leaves_the_provision_section_alone() {
    let work = TempDir::new().unwrap();
    let provision = vec![ProvisionEntry {
        working_dir: "web".to_string(),
        command: "bun install --frozen-lockfile".to_string(),
    }];
    write_provision_snapshot(work.path(), &provision).unwrap();

    let entries = vec![entry(&["web/dist/**"], "bun run build", "web")];
    write_snapshot(work.path(), &entries).unwrap();
    assert_eq!(read_provision_snapshot(work.path()).unwrap(), provision);

    write_snapshot(work.path(), &[]).unwrap();
    assert_eq!(read_provision_snapshot(work.path()).unwrap(), provision);
}

#[test]
fn a_command_with_quotes_and_a_newline_round_trips() {
    let work = TempDir::new().unwrap();
    let command = "printf '%s' \"a\\b\"\necho 'done'";
    let entries = vec![entry(&["web/dist/**"], command, "web")];
    write_snapshot(work.path(), &entries).unwrap();
    let read = read_snapshot(work.path()).unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].command, command);
}

#[test]
fn a_missing_section_reads_as_no_entries() {
    let empty_work = TempDir::new().unwrap();
    assert!(read_snapshot(empty_work.path()).unwrap().is_empty());

    let other_work = TempDir::new().unwrap();
    fs::write(
        other_work.path().join("config.toml"),
        "[plan]\nplan_id = \"p\"\n",
    )
    .unwrap();
    assert!(read_snapshot(other_work.path()).unwrap().is_empty());
}

#[test]
fn a_literal_entry_covers_itself_and_what_lies_below_it() {
    for glob in ["web/dist", "web/dist/", "./web/dist"] {
        let entries = [entry(&[glob], "bun run build", "web")];
        assert!(is_regenerated("web/dist", &entries), "{glob}");
        assert!(is_regenerated("web/dist/app.js", &entries), "{glob}");
        assert!(!is_regenerated("web/distance/app.js", &entries), "{glob}");
        assert_eq!(matching("web/dist/a/b.js", &entries).len(), 1, "{glob}");
    }
    let bracketed = [entry(&["web/app/[id]/gen.ts"], "bun run gen", "web")];
    assert!(is_regenerated("web/app/[id]/gen.ts", &bracketed));
    assert!(!is_regenerated("web/app/about/gen.ts", &bracketed));
}

#[test]
fn a_directory_entry_under_a_double_star_glob_is_regenerated() {
    let entries = [
        entry(&["web/dist/**"], "bun run build", "web"),
        entry(&["services/*/gen/**"], "buf generate", "."),
    ];
    assert!(is_regenerated("web/dist", &entries));
    assert!(is_regenerated("web/dist/", &entries));
    assert!(is_regenerated("services/orders/gen", &entries));
    assert!(!is_regenerated("web", &entries));
    assert!(!is_regenerated("services/orders", &entries));
}
