//! The findings ledger under the real sandbox: a solo chat writes it through `loom plan
//! findings set|add` (the lock in the plan lock directory and the temporary sibling of the
//! no-follow replace both work), a hosted chat cannot, and a sort writes only its own result
//! directory, never the drafts every chat writes.
//! Building the solo settings creates the plan lock directory, as the server does at start.

use std::fs;
use std::path::{Path, PathBuf};

use loom::plan_session::kind::{sort_result, SessionKind};
use loom::plan_session::sandbox::{write_session_sandbox, SandboxInputs};
use serial_test::serial;

use super::fixture::{Fixture, LOOM, SESSION_ID};
use super::srt::{quote, Confined};
use super::{assert_ok, assert_refused, confined, hosted_settings, loom};

const LEDGER: &str = "doc/plans/alpha/findings.md";
const ENTRY: &str = "# Findings\n\n## F-1 One\n\nStatus: open\n\nOne.\n";
const SET: &str = "plan findings set --feature alpha --ids F-1 --status dropped";

/// Put the fixture ledger of feature `alpha` in place and return its path.
fn put_ledger(fx: &Fixture) -> PathBuf {
    let ledger = fx.root.join(LEDGER);
    fs::create_dir_all(ledger.parent().unwrap()).unwrap();
    fs::write(&ledger, ENTRY).unwrap();
    ledger
}

/// The settings a findings sort session of the fixture is launched with.
fn sort_settings(fx: &Fixture) -> serde_json::Value {
    let kind = SessionKind::FindingsSort;
    let inputs = SandboxInputs {
        project_root: &fx.root,
        runtime: &fx.runtime,
        session_dir: &fx.session,
        kind: &kind,
        loom_bin: Path::new(LOOM),
        home: &fx.home,
        sandbox: true,
    };
    let files = write_session_sandbox(&inputs, &[]).expect("write the sort sandbox");
    serde_json::from_str(&fs::read_to_string(files.settings).unwrap()).unwrap()
}

#[test]
#[serial]
fn a_solo_chat_sets_and_adds_findings() {
    let Some((fx, confined)) = confined("a_solo_chat_sets_and_adds_findings") else {
        return;
    };
    let ledger = put_ledger(&fx);

    assert_ok(&confined.run(&loom(SET), &[]), "loom plan findings set");
    let text = fs::read_to_string(&ledger).unwrap();
    assert!(text.contains("Status: dropped"), "{text}");

    let add = loom("plan findings add --feature alpha --text 'x'");
    assert_ok(&confined.run(&add, &[]), "loom plan findings add");
    let text = fs::read_to_string(&ledger).unwrap();
    assert!(text.contains("## F-2"), "{text}");
}

#[test]
#[serial]
fn a_hosted_chat_cannot_set_a_finding() {
    let Some((mut fx, _)) = confined("a_hosted_chat_cannot_set_a_finding") else {
        return;
    };
    let ledger = put_ledger(&fx);
    fx.settings = hosted_settings(&fx);

    let probe = Confined::new(&fx).run(&loom(SET), &[]);

    assert_refused(&probe, "a hosted loom plan findings set");
    assert_eq!(fs::read_to_string(&ledger).unwrap(), ENTRY);
}

#[test]
#[serial]
fn a_findings_sort_writes_its_result_and_not_the_ledger_or_drafts() {
    let name = "a_findings_sort_writes_its_result_and_not_the_ledger_or_drafts";
    let Some((mut fx, _)) = confined(name) else {
        return;
    };
    let ledger = put_ledger(&fx);
    fx.settings = sort_settings(&fx);
    let confined = Confined::new(&fx);

    let probe = confined.run(&format!("echo x >> {}", quote(&ledger)), &[]);
    assert_refused(&probe, "a sort's write to the ledger");
    assert_eq!(fs::read_to_string(&ledger).unwrap(), ENTRY);

    let draft = fx.runtime.drafts.join("x.md");
    let probe = confined.run(&format!("printf x > {}", quote(&draft)), &[]);
    assert_refused(&probe, "a sort's write to the drafts");
    assert!(!draft.exists(), "the draft write landed");

    let result = sort_result(&fx.runtime.dir, SESSION_ID);
    let probe = confined.run(&format!("printf x > {}", quote(&result)), &[]);
    assert_ok(&probe, "a sort's write of its result");
    assert!(result.is_file(), "the result write did not land");
}
