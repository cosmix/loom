//! Rule-shape and read-grant tests of the planning sandbox builder, over every session kind.

#[cfg(not(target_os = "macos"))]
use std::fs;
use std::path::Path;

use glob::{MatchOptions, Pattern};
use serde_json::json;

use super::tests_kinds::Fixture;
use super::tests_kinds_fixture::kinds;
use crate::plan_session::attachments::session_files;
use crate::plan_session::kind::SessionKind;

#[test]
fn no_kind_allows_an_edit_under_doc_loom() {
    let f = Fixture::new();
    let options = MatchOptions {
        require_literal_separator: true,
        ..MatchOptions::new()
    };
    for kind in kinds() {
        let settings = f.build(&kind, &[]).unwrap();
        for rule in settings["permissions"]["allow"].as_array().unwrap() {
            let Some(pattern) = rule.as_str().unwrap().strip_prefix("Edit(/") else {
                continue;
            };
            let pattern = Pattern::new(pattern.strip_suffix(')').unwrap()).unwrap();
            // Gitignore semantics: a pattern matching an ancestor directory covers the file.
            for rel in [
                "doc/loom",
                "doc/loom/knowledge",
                "doc/loom/summaries",
                "doc/loom/knowledge/x.md",
                "doc/loom/summaries/x.md",
            ] {
                assert!(
                    !pattern.matches_path_with(&f.root.join(rel), options),
                    "{kind:?}: {rule}"
                );
            }
        }
    }
}

// APFS rejects file names that are not valid UTF-8 (EILSEQ), so the fixture
// cannot exist on macOS.
#[cfg(not(target_os = "macos"))]
#[test]
fn non_utf8_state_root_fails_the_build() {
    use std::os::unix::ffi::OsStrExt;
    let f = Fixture::new();
    let work = f.root.join(".loom/work");
    let target = f
        .home
        .parent()
        .unwrap()
        .join(std::ffi::OsStr::from_bytes(b"state-\xff"));
    fs::create_dir(&target).unwrap();
    fs::remove_dir(&work).unwrap();
    std::os::unix::fs::symlink(&target, &work).unwrap();
    let error = f.build(&SessionKind::Authoring, &[]).unwrap_err();
    assert!(
        format!("{error:#}").contains("not valid UTF-8"),
        "{error:#}"
    );
}

#[test]
fn kind_rules_use_absolute_edits_and_no_inert_writes_or_read_denies() {
    let f = Fixture::new();
    for kind in kinds() {
        let settings = f.build(&kind, &[]).unwrap();
        for section in ["allow", "ask", "deny"] {
            for rule in settings["permissions"][section].as_array().unwrap() {
                let rule = rule.as_str().unwrap();
                assert!(!rule.starts_with("Write("), "{rule}");
                assert!(
                    !rule.starts_with("Edit(") || rule.starts_with("Edit(//"),
                    "{rule}"
                );
                assert!(section != "deny" || !rule.starts_with("Read("), "{rule}");
            }
        }
        let deny = settings["sandbox"]["filesystem"]["denyWrite"]
            .as_array()
            .unwrap();
        for (index, path) in deny.iter().enumerate() {
            for (other, ancestor) in deny.iter().enumerate() {
                assert!(
                    index == other
                        || !Path::new(path.as_str().unwrap())
                            .starts_with(ancestor.as_str().unwrap()),
                    "{path} beneath {ancestor}"
                );
            }
        }
    }
}

#[test]
fn summary_denies_web_search_without_allowing_it() {
    let settings = Fixture::new().build(&SessionKind::Summary, &[]).unwrap();
    assert!(!settings["permissions"]["allow"]
        .as_array()
        .unwrap()
        .contains(&json!("WebSearch")));
    assert!(settings["permissions"]["deny"]
        .as_array()
        .unwrap()
        .contains(&json!("WebSearch")));
}

#[test]
fn pressure_touch_rule_is_the_exact_completion_command() {
    let f = Fixture::new();
    let settings = f.build(&kinds()[2], &[]).unwrap();
    let touch: Vec<_> = settings["permissions"]["allow"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule.as_str().unwrap().starts_with("Bash(touch "))
        .collect();
    assert_eq!(
        touch,
        vec![&json!(format!(
            "Bash(touch -- {})",
            f.session.marker().display()
        ))]
    );
}

/// Uploads are owned per uploader: no session's settings grant a read of the shared store, and
/// a session may read its own staged files.
#[test]
fn no_kind_reads_the_shared_upload_store() {
    let f = Fixture::new();
    let store = f.runtime.attachments.to_string_lossy().into_owned();
    let own = session_files(f.session.path());
    for kind in kinds() {
        let settings = f.build(&kind, &[]).unwrap();
        assert!(
            !settings.to_string().contains(&store),
            "{kind:?}: {settings}"
        );
        let allow_read = &settings["sandbox"]["filesystem"]["allowRead"];
        assert!(
            allow_read.as_array().unwrap().contains(&json!(own)),
            "{kind:?}"
        );
        // A pressure session gets no runtime file rules: it is never sent a message.
        if !matches!(kind, SessionKind::Pressure { .. }) {
            let rule = format!("Read(/{}/**)", own.display());
            let allow = settings["permissions"]["allow"].as_array().unwrap();
            assert!(allow.contains(&json!(rule)), "{kind:?}: {allow:?}");
        }
    }
}
