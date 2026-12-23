use std::fs;
use std::os::unix::fs::symlink;
use std::sync::Barrier;
use std::thread;

use chrono::Utc;
use serde_json::json;
use tempfile::{tempdir, TempDir};

use super::*;

const STAGE: &str = "orders-api";

fn token(unit_id: &str) -> ClaimToken {
    ClaimToken {
        unit_id: unit_id.to_owned(),
        attempt: 1,
        kind: UnitKind::Implement,
        agent_type: "loom-software-developer".to_owned(),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        prompt_head: token::prompt_head(STAGE, unit_id, 1, "doc/b.md"),
        scope: None,
        admitted_at: Utc::now(),
    }
}

fn review_token() -> ClaimToken {
    ClaimToken {
        kind: UnitKind::Review,
        agent_type: REVIEWER_AGENT_TYPE.to_owned(),
        model: None,
        effort: None,
        ..token("r1")
    }
}

/// A work directory whose stage has a queue file and these admitted tokens.
fn stage_with(drained: bool, tokens: &[ClaimToken]) -> TempDir {
    let work = tempdir().unwrap();
    queue::update(work.path(), STAGE, |queue| {
        queue.drained_at = drained.then(Utc::now);
        Ok(())
    })
    .unwrap();
    for token in tokens {
        token::write(work.path(), STAGE, token).unwrap();
    }
    work
}

/// The call that matches `token`.
fn call(token: &ClaimToken) -> Value {
    let mut input = json!({
        "subagent_type": token.agent_type,
        "description": format!("{}: build it", token.unit_id),
        "prompt": format!("{}\n\nDo the work.", token.prompt_head),
    });
    for (key, value) in [("model", &token.model), ("effort", &token.effort)] {
        if let Some(value) = value {
            input[key] = json!(value);
        }
    }
    json!({ "tool_name": "Agent", "tool_input": input })
}

/// The call that matches `token`, with one field of its input replaced.
fn call_with(token: &ClaimToken, key: &str, value: Value) -> Value {
    let mut call = call(token);
    call["tool_input"][key] = value;
    call
}

fn call_without(token: &ClaimToken, key: &str) -> Value {
    let mut call = call(token);
    call["tool_input"].as_object_mut().unwrap().remove(key);
    call
}

fn denied(work: &TempDir, payload: &Value) -> String {
    deny_text(decide(work.path(), STAGE, payload))
}

fn deny_text(verdict: ClaimVerdict) -> String {
    match verdict {
        ClaimVerdict::Deny(text) => text,
        other => panic!("expected a denial, got {other:?}"),
    }
}

fn allowed(unit_id: &str) -> ClaimVerdict {
    ClaimVerdict::Allow {
        unit_id: unit_id.to_owned(),
    }
}

fn assert_only_admitted(work: &TempDir, tokens: &[ClaimToken]) {
    assert_eq!(token::admitted(work.path(), STAGE).unwrap(), tokens);
    assert!(token::claimed(work.path(), STAGE).unwrap().is_empty());
}

#[test]
fn a_stage_without_a_queue_passes() {
    let work = tempdir().unwrap();
    let verdict = decide(work.path(), STAGE, &call(&token("w1")));
    assert_eq!(verdict, ClaimVerdict::Pass);
}

#[test]
fn an_unreadable_queue_denies() {
    let w1 = token("w1");
    let work = stage_with(false, std::slice::from_ref(&w1));
    let file = queue::stage_dir(work.path(), STAGE)
        .unwrap()
        .join("queue.json");
    let elsewhere = work.path().join("elsewhere.json");
    fs::rename(&file, &elsewhere).unwrap();
    symlink(&elsewhere, &file).unwrap();

    let text = denied(&work, &call(&w1));

    assert!(text.contains("unit queue cannot be read"), "{text}");
    // Every claim is refused, so nothing is offered: no rule to spawn what is listed, no line.
    assert!(!text.contains("admitted units below"), "{text}");
    assert!(!text.contains("- w1:"), "{text}");
    assert_only_admitted(&work, &[w1]);
}

#[test]
fn the_matching_call_is_allowed_and_claims_the_token() {
    let w1 = token("w1");
    let work = stage_with(false, std::slice::from_ref(&w1));

    assert_eq!(decide(work.path(), STAGE, &call(&w1)), allowed("w1"));

    assert!(token::admitted(work.path(), STAGE).unwrap().is_empty());
    assert_eq!(token::claimed(work.path(), STAGE).unwrap(), [w1]);
}

#[test]
fn a_prompt_of_the_head_alone_is_allowed() {
    let w1 = token("w1");
    let work = stage_with(false, std::slice::from_ref(&w1));
    let payload = call_with(&w1, "prompt", json!(w1.prompt_head));
    assert_eq!(decide(work.path(), STAGE, &payload), allowed("w1"));
}

#[test]
fn a_spawn_the_queue_does_not_name_is_denied() {
    let w1 = token("w1");
    let work = stage_with(false, std::slice::from_ref(&w1));

    let text = denied(&work, &call_with(&w1, "description", json!("w9: x")));

    for part in [
        "unit w9 is not admitted",
        token::spawn_line(&w1, None).as_str(),
        "Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents",
        "A teammate of an agent team is a spawn like any other",
        "loom subagents start --unit-id",
    ] {
        assert!(text.contains(part), "{part:?} is missing in: {text}");
    }
    assert_only_admitted(&work, &[w1]);
}

#[test]
fn a_description_without_a_unit_is_denied() {
    let w1 = token("w1");
    let work = stage_with(false, std::slice::from_ref(&w1));
    for description in ["w1", "build it", "", ": x", " w1: x", "w1 : x"] {
        let text = denied(&work, &call_with(&w1, "description", json!(description)));
        assert!(
            text.starts_with("the description must start with the unit id and a colon\n"),
            "{description:?}: {text}"
        );
    }
    assert_only_admitted(&work, &[w1]);
}

#[test]
fn a_path_in_the_description_is_denied() {
    let w1 = token("w1");
    let work = stage_with(false, std::slice::from_ref(&w1));
    for description in ["../w1: x", "../admitted/w1: x", "W1: x"] {
        let text = denied(&work, &call_with(&w1, "description", json!(description)));
        assert!(
            text.starts_with("the description must start"),
            "{description:?}: {text}"
        );
    }
    assert_only_admitted(&work, &[w1]);
}

#[test]
fn each_difference_is_denied_and_keeps_the_token() {
    let w1 = token("w1");
    let work = stage_with(false, std::slice::from_ref(&w1));
    let head = &w1.prompt_head;
    let attempt_2 = token::prompt_head(STAGE, "w1", 2, "doc/b.md");
    let agent = "runs as loom-software-developer, not loom-software-engineer";
    let model = "runs with model \"haiku\", and the call has";
    let effort = "runs with effort \"high\", and the call has";
    let first_line = "the prompt's first line must be the unit's prompt head";
    let cases = [
        (
            call_with(&w1, "subagent_type", json!("loom-software-engineer")),
            agent,
        ),
        (call_with(&w1, "model", json!("claude-haiku-5")), model),
        (call_without(&w1, "model"), model),
        (call_with(&w1, "effort", json!("medium")), effort),
        (call_without(&w1, "effort"), effort),
        (
            call_with(&w1, "prompt", json!(format!("{head} \nx"))),
            first_line,
        ),
        (
            call_with(&w1, "prompt", json!(format!("\n{head}"))),
            first_line,
        ),
        (call_with(&w1, "prompt", json!(attempt_2)), first_line),
    ];
    for (payload, reason) in cases {
        let text = denied(&work, &payload);
        assert!(text.contains(reason), "{reason:?} is missing in: {text}");
        assert_only_admitted(&work, std::slice::from_ref(&w1));
    }
}

#[test]
fn a_review_token_compares_the_agent_type_only() {
    let review = review_token();
    let work = stage_with(false, std::slice::from_ref(&review));
    let mut payload = call_with(&review, "model", json!("opus"));
    payload["tool_input"]["effort"] = json!("low");
    assert_eq!(decide(work.path(), STAGE, &payload), allowed("r1"));
}

#[test]
fn a_reviewer_passes_once_the_queue_has_drained() {
    let work = stage_with(true, &[]);
    let reviewer = call_with(&review_token(), "description", json!("look again"));
    assert_eq!(decide(work.path(), STAGE, &reviewer), ClaimVerdict::Pass);

    let mut writer = reviewer;
    writer["tool_input"]["subagent_type"] = json!("loom-software-engineer");
    denied(&work, &writer);
}

#[test]
fn a_reviewer_the_queue_does_not_name_is_denied_before_the_drain() {
    let work = stage_with(false, &[token("w1")]);
    let text = denied(&work, &call(&review_token()));
    assert!(
        text.contains("Until the queue has drained the daemon queues every review"),
        "{text}"
    );
}

#[test]
fn an_admitted_review_token_is_claimed_after_the_drain_too() {
    let review = review_token();
    let work = stage_with(true, std::slice::from_ref(&review));

    denied(
        &work,
        &call_with(&review, "description", json!("look again")),
    );
    assert_only_admitted(&work, std::slice::from_ref(&review));

    assert_eq!(decide(work.path(), STAGE, &call(&review)), allowed("r1"));
}

#[test]
fn unreadable_tokens_deny_a_reviewer_after_the_drain() {
    let work = stage_with(true, &[token("w1")]);
    let file = token::admitted_dir(work.path(), STAGE)
        .unwrap()
        .join("w1.json");
    fs::write(file, "not JSON").unwrap();

    let text = denied(&work, &call(&review_token()));

    assert!(text.contains("admitted units cannot be read"), "{text}");
    assert!(text.ends_with(NONE_ADMITTED), "{text}");
}

#[test]
fn a_second_identical_call_is_denied() {
    let w1 = token("w1");
    let work = stage_with(false, std::slice::from_ref(&w1));
    assert_eq!(decide(work.path(), STAGE, &call(&w1)), allowed("w1"));

    let text = denied(&work, &call(&w1));

    assert!(text.contains("unit w1 is not admitted"), "{text}");
    assert_eq!(token::claimed(work.path(), STAGE).unwrap(), [w1]);
}

#[test]
fn a_token_rewritten_after_the_comparison_goes_back() {
    let rewritten = ClaimToken {
        attempt: 2,
        ..token("w1")
    };
    let work = stage_with(false, std::slice::from_ref(&rewritten));

    let reason = claim(work.path(), STAGE, &token("w1")).unwrap_err();

    assert_eq!(
        reason,
        "unit w1 changed while it was claimed; spawn it again"
    );
    assert_only_admitted(&work, &[rewritten]);
}

#[test]
fn concurrent_identical_calls_admit_one() {
    let w1 = token("w1");
    let work = stage_with(false, std::slice::from_ref(&w1));
    let payload = call(&w1);
    let barrier = Barrier::new(8);

    let verdicts: Vec<ClaimVerdict> = thread::scope(|scope| {
        let threads: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    decide(work.path(), STAGE, &payload)
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });

    let count = |wanted: fn(&ClaimVerdict) -> bool| verdicts.iter().filter(|v| wanted(v)).count();
    assert_eq!(count(|v| *v == allowed("w1")), 1, "{verdicts:?}");
    assert_eq!(
        count(|v| matches!(v, ClaimVerdict::Deny(_))),
        7,
        "{verdicts:?}"
    );
}

#[test]
fn a_malformed_call_is_denied() {
    let w1 = token("w1");
    let work = stage_with(false, std::slice::from_ref(&w1));
    for payload in [
        json!({ "tool_name": "Agent" }),
        json!([]),
        call_with(&w1, "prompt", json!(7)),
        call_with(&w1, "model", json!(7)),
        call_with(&w1, "effort", Value::Null),
        call_without(&w1, "subagent_type"),
        call_without(&w1, "description"),
    ] {
        let text = denied(&work, &payload);
        assert!(text.starts_with("the Agent call is malformed\n"), "{text}");
    }
    assert_only_admitted(&work, &[w1]);
}

#[test]
fn a_denial_with_nothing_admitted_names_the_watch() {
    let work = stage_with(false, &[]);
    let text = denied(&work, &call(&token("w1")));
    assert!(
        text.ends_with("\nNo unit is admitted now: run `loom subagents watch --queue` and spawn what it names."),
        "{text}"
    );
}

#[test]
fn the_envelope_is_one_line_with_exact_keys() {
    assert_eq!(
        envelope(&allowed("w1")),
        r#"{"verdict":"allow","unit":"w1"}"#
    );
    assert_eq!(envelope(&ClaimVerdict::Pass), r#"{"verdict":"pass"}"#);
    assert_eq!(
        envelope(&ClaimVerdict::Deny("one \"two\"\nthree".to_owned())),
        r#"{"verdict":"deny","reason":"one \"two\"\nthree"}"#
    );
}

#[test]
fn a_target_the_environment_does_not_name_denies() {
    let work = tempdir().unwrap();
    let dir = work.path().join(".loom/work");
    fs::create_dir_all(&dir).unwrap();
    let dir = dir.to_str().unwrap().to_owned();
    let stage = || Some(STAGE.to_owned());

    assert!(target(stage(), Some(dir.clone())).is_some());
    for (stage_id, work_dir) in [
        (None, Some(dir.clone())),
        (Some("../x".to_owned()), Some(dir.clone())),
        (stage(), None),
        (stage(), Some(format!("{dir}/absent/.loom/work"))),
    ] {
        let target = target(stage_id, work_dir);
        assert_eq!(target, None);
        let verdict = answer(target, "{}".as_bytes());
        assert_eq!(verdict, ClaimVerdict::Deny(NO_TARGET.to_owned()));
    }
}

#[test]
fn a_payload_that_is_not_json_denies() {
    let work = tempdir().unwrap();
    let target = Some((STAGE.to_owned(), work.path().to_path_buf()));
    let text = deny_text(answer(target, "not JSON".as_bytes()));
    assert!(text.starts_with("the payload is not JSON"), "{text}");
}
