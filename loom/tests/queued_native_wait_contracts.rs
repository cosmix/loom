//! Contract of stage codex-lane (plan Decision 7): `loom subagents watch` on a
//! codex unit queued behind a predecessor waits to its own timeout and names
//! the predecessor; the stage's stall budget does not apply to a queued unit.

#[allow(dead_code)]
#[path = "subagent_owned_wait/support.rs"]
mod support;
#[allow(dead_code)]
#[path = "subagent_owned_wait/support_more.rs"]
mod support_more;

use loom::native_worker::model::Provider;
use std::fs;
use std::time::Duration;

use chrono::Utc;
use loom::native_worker::ids::NATIVE_DEADLINE_SECS;
use loom::native_worker::model::{NativeManifest, Predecessor};
use loom::native_worker::store::create_queued_invocation;
use loom::utils::sha256_hex;
use support::{assert_exit, Fixture, LOOM_SESSION, STAGE, UNIT_ID};

const BRIEF: &[u8] = b"brief";

fn seed_queued_unit(fixture: &Fixture) {
    let manifest = NativeManifest {
        provider: Provider::Codex,
        v: 1,
        stage_id: STAGE.into(),
        unit_id: UNIT_ID.into(),
        invocation_id: "inv-00000000000000000000000000000001".into(),
        owner_session_id: LOOM_SESSION.into(),
        workspace_root: fixture.repo.clone(),
        brief_path: fixture.repo.join("brief.md"),
        brief_sha256: sha256_hex(BRIEF),
        model: "gpt-6.1-terra".into(),
        effort: "xhigh".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        subagents: false,
        subagents_off: None,
    };
    let after = [Predecessor {
        provider: Provider::Codex,
        unit_id: "unit-p".into(),
        invocation_id: "inv-00000000000000000000000000000002".into(),
    }];
    create_queued_invocation(&fixture.work, &manifest, BRIEF, &after).expect("queued invocation");
}

/// Gives the fixture's stage a stall budget of one second.
fn set_stall_budget_one_second(fixture: &Fixture) {
    let path = fixture.work.join(format!("stages/01-{STAGE}.md"));
    let text = fs::read_to_string(&path).expect("read stage");
    let close = text.rfind("---\n").expect("closing frontmatter fence");
    let edited = format!(
        "{}subagent_timeout_secs: 1\n{}",
        &text[..close],
        &text[close..]
    );
    fs::write(&path, edited).expect("write stage");
}

#[test]
fn watch_waits_through_a_queued_unit() {
    let fixture = Fixture::new("queued-native-wait");
    seed_queued_unit(&fixture);
    set_stall_budget_one_second(&fixture);
    std::thread::sleep(Duration::from_secs(2));

    let worker = format!("codex:{UNIT_ID}");
    let output = fixture.run(&["subagents", "watch", "--worker", &worker, "--timeout", "3"]);

    assert_exit(&output, 2);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    let expected = format!("codex:{UNIT_ID} queued after codex:unit-p");
    assert!(lines.contains(&expected.as_str()), "{lines:?}");
    assert!(
        !lines.iter().any(|line| line.contains("stalled")),
        "{lines:?}"
    );
}
