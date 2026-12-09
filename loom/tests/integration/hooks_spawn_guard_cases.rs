use super::*;

#[test]
fn gated_untyped_or_placeholder_spawn_denied() {
    if skip_unless_gate_visible("cases::gated_untyped_or_placeholder_spawn_denied") {
        return;
    }
    let (_temp, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());

    for subagent_type in [None, Some("general-purpose"), Some("claude"), Some("Plan")] {
        let tool_input = match subagent_type {
            Some(t) => json!({"subagent_type": t}),
            None => json!({}),
        };
        let out = gated_task(&hook, tool_input, cwd.path(), home.path(), work.path());

        assert_eq!(
            out.code, 2,
            "subagent_type={subagent_type:?} stderr={}",
            out.stderr
        );
        assert!(
            out.stderr.contains(UNTYPED_MSG_LEAD),
            "subagent_type={subagent_type:?} stderr={}",
            out.stderr
        );
    }
}

/// The untyped-spawn denial lists the typed agents to use; the lead is one of them.
#[test]
fn gated_untyped_denial_names_the_lead_engineer() {
    if skip_unless_gate_visible("cases::gated_untyped_denial_names_the_lead_engineer") {
        return;
    }
    let (_temp, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    let out = gated_task(&hook, json!({}), cwd.path(), home.path(), work.path());
    assert_eq!(out.code, 2, "stderr={}", out.stderr);
    assert!(
        out.stderr.contains("loom-lead-engineer (opus"),
        "stderr={}",
        out.stderr
    );
}

/// A lead's own spawn passes the gate: no caller check stops a subagent from
/// spawning, its typed worker still gets the preamble and its defined tier,
/// and the ledger names the lead as the caller.
#[test]
fn lead_engineer_spawns_a_typed_worker_inside_a_stage() {
    if skip_unless_gate_visible("cases::lead_engineer_spawns_a_typed_worker_inside_a_stage") {
        return;
    }
    let (_temp, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    write_agent_def(cwd.path(), "loom-software-developer", "haiku");
    let payload = json!({
        "tool_name": "Agent",
        "agent_id": "lead-agent-1",
        "agent_type": "loom-lead-engineer",
        "tool_input": {
            "subagent_type": "loom-software-developer",
            "description": "parser piece",
            "prompt": "build the parser",
        },
    });

    let out = gated_payload(&hook, &payload, cwd.path(), home.path(), work.path());

    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    let updated = &v["hookSpecificOutput"]["updatedInput"];
    assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "allow");
    assert_eq!(updated["model"], "haiku");
    assert_eq!(updated["prompt"], with_preamble("build the parser"));
    let line: Value = serde_json::from_str(&read_spawn_line(work.path())).expect("spawn line");
    assert_eq!(line["caller"], "lead-agent-1");
    assert_eq!(line["agent_type"], "loom-software-developer");
}

#[test]
fn ungated_untyped_spawn_warns_instead_of_blocking() {
    let (_temp, hook) = setup_hook();
    let (home, cwd) = (temp(), temp());

    let out = run_hook(&hook, "Task", json!({}), cwd.path(), home.path(), &[]);

    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    let ctx = get_str(&v, &["hookSpecificOutput", "additionalContext"])
        .expect("additionalContext present");
    assert!(ctx.starts_with("LOOM_HOOK_WARN:"), "ctx={ctx}");

    // An explicit model inherits nothing, so the message must not claim it does.
    let with_model = json!({"subagent_type": "general-purpose", "model": "haiku"});
    let out = run_hook(&hook, "Task", with_model, cwd.path(), home.path(), &[]);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    let ctx = get_str(&v, &["hookSpecificOutput", "additionalContext"]).expect("context");
    assert!(
        ctx.contains("Generic agent type 'general-purpose' spawned with explicit model 'haiku'")
            && ctx.contains("loom-software-engineer (sonnet, default)")
            && !ctx.contains(UNTYPED_MSG_LEAD),
        "ctx={ctx}"
    );
}

#[test]
fn ungated_untyped_spawn_without_model_pins_sonnet() {
    let (_temp, hook) = setup_hook();
    let (home, cwd) = (temp(), temp());
    let input = json!({"subagent_type": "general-purpose", "prompt": "p1", "description": "d1"});
    let out = run_hook(&hook, "Task", input, cwd.path(), home.path(), &[]);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    let output = &v["hookSpecificOutput"];
    assert_eq!(output["permissionDecision"], "allow");
    assert_eq!(output["updatedInput"]["model"], "sonnet");
    assert_eq!(output["updatedInput"]["prompt"], "p1");
    assert_eq!(output["updatedInput"]["description"], "d1");
    let ctx = output["additionalContext"].as_str().expect("context");
    assert!(ctx.starts_with("LOOM_HOOK_WARN:"), "ctx={ctx}");
    assert!(
        ctx.contains("Untyped spawn outside a loom stage"),
        "ctx={ctx}"
    );
    assert!(!ctx.contains(UNTYPED_MSG_LEAD), "ctx={ctx}");

    let input = json!({"subagent_type": "general-purpose", "model": "haiku"});
    let out = run_hook(&hook, "Task", input, cwd.path(), home.path(), &[]);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    let output = &v["hookSpecificOutput"];
    assert!(output.get("updatedInput").is_none());
    assert!(output.get("permissionDecision").is_none());

    let out = run_hook(&hook, "Task", json!({}), cwd.path(), home.path(), &[]);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    assert_eq!(
        v["hookSpecificOutput"]["updatedInput"],
        json!({"model": "sonnet"})
    );
}

#[test]
fn typed_spawn_without_model_fills_in_defined_tier_and_preserves_other_keys() {
    let (_temp, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    write_agent_def(cwd.path(), "loom-software-engineer", "sonnet");

    let prompt = format!("{PREAMBLE_LINE}\ndo the xyz123 task");
    let description = "xyz123-description";
    let tool_input = json!({
        "subagent_type": "loom-software-engineer",
        "description": description,
        "prompt": prompt,
    });
    let out = gated_task(&hook, tool_input, cwd.path(), home.path(), work.path());

    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    assert_eq!(
        get_str(&v, &["hookSpecificOutput", "permissionDecision"]),
        Some("allow")
    );
    assert_eq!(
        get_str(&v, &["hookSpecificOutput", "updatedInput", "model"]),
        Some("sonnet")
    );
    assert_eq!(
        get_str(&v, &["hookSpecificOutput", "updatedInput", "description"]),
        Some(description)
    );
    assert_eq!(
        get_str(&v, &["hookSpecificOutput", "updatedInput", "prompt"]),
        Some(prompt.as_str())
    );
}

#[test]
fn explicit_model_escalation_only_warns_above_defined_tier() {
    let (_temp, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    write_agent_def(cwd.path(), "loom-senior-software-engineer", "opus");
    write_agent_def(cwd.path(), "loom-software-engineer", "sonnet");
    let prompt = format!("{PREAMBLE_LINE}\ndo the task");

    let at_tier = json!({
        "subagent_type": "loom-senior-software-engineer", "model": "opus", "prompt": prompt,
    });
    let out = gated_task(&hook, at_tier, cwd.path(), home.path(), work.path());
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert!(
        !out.stdout.contains("LOOM_HOOK_WARN") && !out.stdout.contains("updatedInput"),
        "explicit model matching the defined tier must neither warn nor rewrite: stdout={}",
        out.stdout
    );

    let escalated = json!({
        "subagent_type": "loom-software-engineer", "model": "opus", "prompt": prompt,
    });
    let out = gated_task(&hook, escalated, cwd.path(), home.path(), work.path());
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    let ctx = get_str(&v, &["hookSpecificOutput", "additionalContext"])
        .expect("additionalContext present");
    assert!(
        ctx.contains("LOOM_HOOK_WARN:") && ctx.contains("escalation"),
        "ctx={ctx}"
    );
}

#[test]
fn spawn_ledger_records_ordered_fields() {
    let (_temp, hook) = setup_hook();
    let (home, cwd) = (temp(), temp());
    write_agent_def(cwd.path(), "loom-software-engineer", "sonnet");
    let prompt = format!("{PREAMBLE_LINE}\ndo the ledger task");
    let description = "ledger-description-xyz";

    let work_a = temp();
    let tool_input_a = json!({
        "subagent_type": "loom-software-engineer", "description": description, "prompt": prompt,
    });
    let out_a = gated_task(&hook, tool_input_a, cwd.path(), home.path(), work_a.path());
    assert_eq!(out_a.code, 0, "stderr={}", out_a.stderr);

    let line_a = read_spawn_line(work_a.path());
    assert_spawn_key_order(&line_a);
    let v_a: Value = serde_json::from_str(&line_a).expect("parse spawn line a");
    assert_eq!(v_a["stage_id"], "test-stage");
    assert_eq!(v_a["caller"], "main");
    assert_eq!(v_a["agent_type"], "loom-software-engineer");
    assert_eq!(v_a["model"], "sonnet");
    assert_eq!(v_a["model_source"], "definition");
    assert_eq!(v_a["description"], description);
    assert!(v_a["ts"].as_str().is_some_and(|s| !s.is_empty()));

    let work_b = temp();
    let tool_input_b = json!({
        "subagent_type": "loom-software-engineer", "model": "sonnet",
        "description": description, "prompt": prompt,
    });
    let out_b = gated_task(&hook, tool_input_b, cwd.path(), home.path(), work_b.path());
    assert_eq!(out_b.code, 0, "stderr={}", out_b.stderr);

    let v_b: Value = serde_json::from_str(&read_spawn_line(work_b.path())).expect("parse line b");
    assert_eq!(v_b["model_source"], "explicit");
}

#[test]
fn non_spawn_tool_is_ignored() {
    let (_temp, hook) = setup_hook();
    let (home, cwd) = (temp(), temp());

    let out = run_hook(
        &hook,
        "Bash",
        json!({"command": "echo hi"}),
        cwd.path(),
        home.path(),
        &[],
    );

    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert!(out.stdout.trim().is_empty(), "stdout={}", out.stdout);
}

/// No `LOOM_*` variable is set: the prepend works in every session.
#[test]
fn prompt_without_preamble_gains_it_once_in_the_same_input_as_the_model() {
    let (_temp, hook) = setup_hook();
    let (home, cwd) = (temp(), temp());
    write_agent_def(cwd.path(), "loom-software-engineer", "sonnet");
    let prompt = "  keep: ' \" \\ $(x) `y` λ\n\ttab\n\n";
    let input = json!({
        "subagent_type": "loom-software-engineer", "description": "d", "prompt": prompt,
    });

    let out = run_hook(&hook, "Agent", input, cwd.path(), home.path(), &[]);

    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert_eq!(out.stdout.lines().count(), 1, "stdout={}", out.stdout);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    let updated = &v["hookSpecificOutput"]["updatedInput"];
    assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "allow");
    assert_eq!(updated["model"], "sonnet");
    assert_eq!(updated["description"], "d");
    let rewritten = updated["prompt"].as_str().expect("rewritten prompt");
    assert_eq!(rewritten, with_preamble(prompt));
    assert_eq!(rewritten.matches(PREAMBLE_LINE).count(), 1);

    // A prompt that already carries the line keeps it once, unchanged.
    let again = json!({"subagent_type": "loom-software-engineer", "prompt": rewritten});
    let out = run_hook(&hook, "Agent", again, cwd.path(), home.path(), &[]);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    assert_eq!(v["hookSpecificOutput"]["updatedInput"]["prompt"], rewritten);
}

/// `Explore` is a typed spawn, so it receives the preamble and with it the
/// lookups it has no CLAUDE.md to learn them from.
#[test]
fn explore_spawn_prompt_names_the_loom_lookups() {
    let (_temp, hook) = setup_hook();
    let (home, cwd) = (temp(), temp());
    let input = json!({
        "subagent_type": "Explore", "description": "d", "prompt": "find the parser",
    });

    let out = run_hook(&hook, "Agent", input, cwd.path(), home.path(), &[]);

    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse stdout json");
    let rewritten = v["hookSpecificOutput"]["updatedInput"]["prompt"]
        .as_str()
        .expect("rewritten prompt");
    assert_eq!(rewritten, with_preamble("find the parser"));
    assert!(
        rewritten.contains("loom map --find-all"),
        "prompt={rewritten}"
    );
}
