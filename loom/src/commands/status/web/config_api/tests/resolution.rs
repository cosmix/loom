//! How `effective.value` resolves across the three config sources (default,
//! user, project) — the property that keeps the settings page from
//! disagreeing with the daemon about the value actually in force.

use crate::fs::work_dir::{
    read_context_config, read_plan_config, read_pressure_config, resolve_context_ceiling_tokens,
    resolve_stage_model_effort,
};
use crate::models::stage::StageType;
use crate::user_config::keys::spec;
use crate::user_config::{ConfigValue, UserConfig};

use super::super::wire::Source;
use super::{entry, parse, scratch, Scratch};

/// The projection must agree with the functions loom itself resolves through.
/// A settings page that disagrees with the daemon about the value in force is
/// worse than none. Shared by the three tests below, one per source, so a
/// failure names which tier disagreed.
fn assert_effective_agrees_with_resolution(scratch: &Scratch) {
    let payload = parse(&scratch.base);
    let work = scratch.work();
    assert_eq!(
        entry(&payload, "plan.summary_backend").effective.value,
        ConfigValue::Text(
            read_plan_config(&work)
                .summary_backend()
                .map(str::to_owned)
                .unwrap_or_else(|| UserConfig::load().plan_summary_backend().to_owned()),
        )
    );
    assert_eq!(
        entry(&payload, "context.ceiling_tokens").effective.value,
        ConfigValue::Number(resolve_context_ceiling_tokens(&work, None))
    );
}

/// Source: default. Neither workspace-backed key is set anywhere.
#[test]
fn effective_value_for_default_source_agrees_with_resolution() {
    let scratch = scratch();
    assert_effective_agrees_with_resolution(&scratch);
}

/// Source: user. Both workspace-backed keys set in the user config only.
#[test]
fn effective_value_for_user_source_agrees_with_resolution() {
    let scratch = scratch();
    crate::user_config::set(
        spec("context.ceiling_tokens").unwrap(),
        ConfigValue::Number(640_000),
    )
    .expect("set the user ceiling");
    crate::user_config::set(
        spec("plan.summary_backend").unwrap(),
        ConfigValue::Text("codex".to_owned()),
    )
    .expect("set the user backend");

    let payload = parse(&scratch.base);
    assert_eq!(
        entry(&payload, "plan.summary_backend").effective.source,
        Source::User
    );
    assert_eq!(
        entry(&payload, "context.ceiling_tokens").user.value,
        ConfigValue::Number(640_000)
    );
    assert_effective_agrees_with_resolution(&scratch);
}

/// Source: project, shadowing user values set on the same keys.
#[test]
fn effective_value_for_project_source_agrees_with_resolution() {
    let scratch = scratch();
    crate::user_config::set(
        spec("context.ceiling_tokens").unwrap(),
        ConfigValue::Number(640_000),
    )
    .expect("set the user ceiling");
    crate::user_config::set(
        spec("plan.summary_backend").unwrap(),
        ConfigValue::Text("codex".to_owned()),
    )
    .expect("set the user backend");

    scratch.write_project(
        "context",
        "ceiling_tokens",
        toml_edit::Value::from(900_000_i64),
    );
    scratch.write_project(
        "planning",
        "summary_backend",
        toml_edit::Value::from("claude"),
    );

    let payload = parse(&scratch.base);
    for name in ["plan.summary_backend", "context.ceiling_tokens"] {
        assert_eq!(
            entry(&payload, name).effective.source,
            Source::Project,
            "{name}"
        );
        assert!(
            entry(&payload, name).project.as_ref().unwrap().set,
            "{name}"
        );
    }
    assert_effective_agrees_with_resolution(&scratch);
}

/// The reported bug: with neither `[planning]` nor `[context]` present in the
/// project file, the project tier's OWN displayed value must be the user
/// tier's value — the web dialog showed "claude" here while the summary
/// builder correctly used codex.
#[test]
fn project_value_falls_through_to_the_user_tier_when_neither_section_is_present() {
    let scratch = scratch();
    crate::user_config::set(
        spec("context.ceiling_tokens").unwrap(),
        ConfigValue::Number(640_000),
    )
    .expect("set the user ceiling");
    crate::user_config::set(
        spec("plan.summary_backend").unwrap(),
        ConfigValue::Text("codex".to_owned()),
    )
    .expect("set the user backend");

    let payload = parse(&scratch.base);
    for (name, expected) in [
        (
            "plan.summary_backend",
            ConfigValue::Text("codex".to_owned()),
        ),
        ("context.ceiling_tokens", ConfigValue::Number(640_000)),
    ] {
        let entry = entry(&payload, name);
        let project = entry.project.as_ref().expect("project scope");
        assert_eq!(project.value, expected, "{name}");
        assert!(!project.set, "{name}");
        assert_eq!(entry.effective.source, Source::User, "{name}");
    }
    assert_effective_agrees_with_resolution(&scratch);
}

/// A project `[context]` that sets only `model_window_tokens` supplies the
/// ceiling itself, even with a user ceiling set for a different window.
#[test]
fn a_project_window_only_context_section_supplies_the_ceiling() {
    let scratch = scratch();
    crate::user_config::set(
        spec("context.ceiling_tokens").unwrap(),
        ConfigValue::Number(640_000),
    )
    .expect("set the user ceiling");
    scratch.write_project(
        "context",
        "model_window_tokens",
        toml_edit::Value::from(200_000_i64),
    );

    let payload = parse(&scratch.base);
    let ceiling = entry(&payload, "context.ceiling_tokens");
    assert_eq!(ceiling.effective.source, Source::Project);
    assert_eq!(
        ceiling.effective.value,
        ConfigValue::Number(resolve_context_ceiling_tokens(&scratch.work(), None))
    );
    assert_effective_agrees_with_resolution(&scratch);
}

/// A `[context]` holding only `prompt_cache_split` sets no registry key, so it
/// falls through to the user tier.
#[test]
fn a_present_but_keyless_section_falls_through_to_the_user_tier() {
    let scratch = scratch();
    crate::user_config::set(
        spec("context.ceiling_tokens").unwrap(),
        ConfigValue::Number(640_000),
    )
    .expect("set the user ceiling");
    scratch.write_project(
        "context",
        "prompt_cache_split",
        toml_edit::Value::from(true),
    );

    let payload = parse(&scratch.base);
    let ceiling = entry(&payload, "context.ceiling_tokens");
    assert_eq!(ceiling.effective.source, Source::User);
    assert_eq!(ceiling.effective.value, ConfigValue::Number(640_000));
    let project = ceiling.project.as_ref().expect("project scope");
    assert!(!project.set, "the section sets no ceiling of its own");
    assert_eq!(
        project.value,
        ConfigValue::Number(640_000),
        "an unsupplied key reports the user tier's own value"
    );
    assert_eq!(ceiling.user.value, ConfigValue::Number(640_000));
    assert_eq!(
        ceiling.effective.value,
        ConfigValue::Number(resolve_context_ceiling_tokens(&scratch.work(), None))
    );
}

/// `[pressure]`/`[models]` shadow a KEY at a time, not a section at a time —
/// the case a section-level fallback would get wrong. The project section
/// sets ONLY `claude_model`; the user file sets `claude_model` AND
/// `codex_model`. `codex_model` must resolve to the USER value, not the
/// built-in a section-level fallback would report the moment any key in
/// `[pressure]` is present, and it must agree with the exact chain
/// [`read_pressure_config`]'s accessors and [`UserConfig`]'s pressure getters
/// implement.
#[test]
fn pressure_falls_through_key_by_key_not_section_by_section() {
    let scratch = scratch();
    crate::user_config::set(
        spec("pressure.claude_model").unwrap(),
        ConfigValue::Text("haiku".to_owned()),
    )
    .expect("set the user claude model");
    crate::user_config::set(
        spec("pressure.codex_model").unwrap(),
        ConfigValue::Text("gpt-6.1-terra".to_owned()),
    )
    .expect("set the user codex model");
    scratch.write_project("pressure", "claude_model", toml_edit::Value::from("sonnet"));

    let payload = parse(&scratch.base);
    let claude = entry(&payload, "pressure.claude_model");
    assert_eq!(claude.effective.source, Source::Project);
    assert_eq!(
        claude.effective.value,
        ConfigValue::Text("sonnet".to_owned())
    );

    let codex = entry(&payload, "pressure.codex_model");
    assert_eq!(codex.effective.source, Source::User);
    assert_eq!(
        codex.effective.value,
        ConfigValue::Text("gpt-6.1-terra".to_owned())
    );

    let project = read_pressure_config(&scratch.work());
    let user = UserConfig::load();
    assert_eq!(
        claude.effective.value,
        ConfigValue::Text(
            project
                .claude_model()
                .unwrap_or_else(|| user.pressure_claude_model())
                .to_owned(),
        )
    );
    assert_eq!(
        codex.effective.value,
        ConfigValue::Text(
            project
                .codex_model()
                .unwrap_or_else(|| user.pressure_codex_model())
                .to_owned(),
        )
    );
}

/// The same key-level fallback for `[models]`: the project section sets ONLY
/// `standard_model`, so `standard_effort` must come from the user file rather
/// than the built-in — pinned against [`resolve_stage_model_effort`], the
/// single chain every stage-launching caller resolves through.
#[test]
fn models_falls_through_key_by_key_not_section_by_section() {
    let scratch = scratch();
    crate::user_config::set(
        spec("models.standard_model").unwrap(),
        ConfigValue::Text("haiku".to_owned()),
    )
    .expect("set the user standard model");
    crate::user_config::set(
        spec("models.standard_effort").unwrap(),
        ConfigValue::Text("low".to_owned()),
    )
    .expect("set the user standard effort");
    scratch.write_project("models", "standard_model", toml_edit::Value::from("sonnet"));

    let payload = parse(&scratch.base);
    let model = entry(&payload, "models.standard_model");
    assert_eq!(model.effective.source, Source::Project);
    assert_eq!(
        model.effective.value,
        ConfigValue::Text("sonnet".to_owned())
    );

    let effort = entry(&payload, "models.standard_effort");
    assert_eq!(effort.effective.source, Source::User);
    assert_eq!(effort.effective.value, ConfigValue::Text("low".to_owned()));

    let (expected_model, expected_effort) =
        resolve_stage_model_effort(&scratch.work(), StageType::Standard, None, None);
    assert_eq!(model.effective.value, ConfigValue::Text(expected_model));
    assert_eq!(effort.effective.value, ConfigValue::Text(expected_effort));
}

/// A malformed project `[context]` section must fail resolution the same way
/// `read_context_config` does — both go through
/// `ContextConfig::resolve_with_user_ceiling`, so the settings page cannot
/// report a ceiling the daemon would refuse to read.
#[test]
fn a_malformed_project_context_ceiling_fails_to_resolve() {
    let scratch = scratch();
    scratch.write_project("context", "ceiling_tokens", toml_edit::Value::from("bogus"));

    assert!(
        super::super::payload(&scratch.base).is_err(),
        "a malformed [context] section must fail to resolve"
    );
    assert!(read_context_config(&scratch.work()).is_err());
}

/// One invalid user-config key must not fail the payload: it reads as the
/// default, carries a note naming why, and every other key keeps its value.
#[test]
fn an_invalid_user_key_reports_the_value_in_use_with_a_note() {
    let scratch = scratch();
    std::fs::write(
        scratch.base.join("user-config.toml"),
        "[pressure]\ncodex_model = \"nonexistent-model\"\n[update]\ncheck_interval_hours = 6\n",
    )
    .unwrap();

    let payload = parse(&scratch.base);
    let bad = entry(&payload, "pressure.codex_model");
    assert!(!bad.user.set);
    assert_eq!(bad.effective.source, Source::Default);
    assert_eq!(bad.effective.value, bad.default);
    let note = bad.note.as_deref().unwrap();
    assert!(
        note.contains("\"nonexistent-model\" is not one of the expected values"),
        "{note}"
    );

    let good = entry(&payload, "update.check_interval_hours");
    assert_eq!(good.effective.value, ConfigValue::Number(6));
    assert_eq!(good.note, None);
}
