//! Restore and "What a turn changed" for files that two overlapping turns changed.

use std::fs;

use anyhow::{Context, Result};
use serde_json::{json, Value};
use tempfile::TempDir;

use super::route_tests::{served, take_authoring, SECTION};
use crate::plan_server::files::texts::TurnId;
use crate::plan_server::tests::support::{bootstrap, get, json_body, post_json, skip};
use crate::plan_server::RunningServer;

const ALONE: &str = "doc/product/demo/section_02.md";
const REFUSAL: &str =
    "Another chat's turn ran while this file changed. Restore is not available for it.";

/// Turns `a` and `b` run together while `SECTION` changes once; turn `c` changes `ALONE` alone.
fn overlapped_turns(dir: &TempDir, server: &RunningServer) -> Result<()> {
    let store = server.ctx.services().text_store().context("text store")?;
    let turn = |session: &str| TurnId(format!("{session}/1"));
    let end = |session: &str| store.end_turn(&turn(session), dir.path(), &server.ctx.project());
    store.begin_turn(&turn("a"));
    store.begin_turn(&turn("b"));
    fs::write(dir.path().join(SECTION), "# Both\n")?;
    end("a");
    end("b");
    store.begin_turn(&turn("c"));
    fs::write(dir.path().join(ALONE), "# Alone after\n")?;
    end("c");
    Ok(())
}

#[test]
fn restore_is_refused_for_a_file_two_turns_overlapped() -> Result<()> {
    if skip("restore_is_refused_for_a_file_two_turns_overlapped") {
        return Ok(());
    }
    let (dir, server) = served(&[(SECTION, "# Before\n"), (ALONE, "# Alone before\n")])?;
    overlapped_turns(&dir, &server)?;
    let cookie = bootstrap(&server);
    take_authoring(&server, &cookie)?;
    let listed = |session: &str| -> Value {
        let path = format!("/api/turn-sections?session={session}&turn=1");
        json_body(&get(&server, &path, &cookie))["files"].clone()
    };
    for session in ["a", "b"] {
        let files = listed(session);
        assert_eq!(files[0]["path"], SECTION, "{files}");
        assert_eq!(files[0]["shared"], true, "{files}");
    }
    assert_eq!(listed("c")[0]["shared"], Value::Null);

    let restore = |session: &str, path: &str| -> Value {
        let body = json!({"session": session, "turn": "1", "paths": [path], "force": true});
        let response = post_json(&server, "/api/restore", &cookie, &body.to_string());
        json_body(&response)["files"][0].clone()
    };
    let refused = restore("a", SECTION);
    assert_eq!(refused["result"], "refused", "{refused}");
    assert_eq!(refused["reason"], REFUSAL);
    assert_eq!(fs::read_to_string(dir.path().join(SECTION))?, "# Both\n");
    assert_eq!(restore("c", ALONE)["result"], "restored");
    assert_eq!(
        fs::read_to_string(dir.path().join(ALONE))?,
        "# Alone before\n"
    );
    server.stop()?;
    Ok(())
}

/// A torn-down session's turn is ended after the turn that outlived it: both are marked.
#[test]
fn a_turn_ended_by_teardown_marks_the_surviving_turns_file_shared() -> Result<()> {
    if skip("a_turn_ended_by_teardown_marks_the_surviving_turns_file_shared") {
        return Ok(());
    }
    let (dir, server) = served(&[(SECTION, "# Before\n")])?;
    let store = server.ctx.services().text_store().context("text store")?;
    let turn = |session: &str| TurnId(format!("{session}/1"));
    let end = |session: &str| store.end_turn(&turn(session), dir.path(), &server.ctx.project());
    let rel = std::path::Path::new(SECTION);
    store.begin_turn(&turn("dead"));
    store.begin_turn(&turn("alive"));
    fs::write(dir.path().join(SECTION), "# Both\n")?;
    end("alive");
    assert!(!store.turn_shared(&turn("alive"), rel));
    end("dead");
    assert!(store.turn_shared(&turn("alive"), rel));
    server.stop()?;
    Ok(())
}
