# L1: the sort session (lead engineer)

Read `doc/plans/briefs/findings-rethink/common.md` first: D12 and D14 are your spec; the
proposal `doc/plans/findings-rethink.md` section 4.2 describes the step. Load `loom-rust` through
`Skill(skill="loom-skills", args="loom-rust")`. You are a `loom-lead-engineer`: settle the design
below with your team of at most 3, then review and validate their work. The findings-core stage
has merged: `planning::findings::apply::apply_sort`, `loom plan findings apply` and the new
ledger types exist; read them first.

## Files you own

- `loom/src/plan_server/findings_sort/**` (new: queue, triggers, spawner, routes)
- `loom/src/plan_session/bridge/gate.rs` (`check_capacity`) and the `SessionKind` enum with every
  exhaustive match site that must learn `FindingsSort` (survey: bridge gate/driver/opening/start/
  recovery/ending/publish, `plan_server/chat/{access,release,background/groups}`,
  `commands/owner.rs:255`, `review/turn_routes.rs:64`, `permission.rs:184`; find all with
  `rg -n "SessionKind::Summary" loom/src`)
- `loom/src/plan_server/summaries/rebuilds/session.rs` (ignore `FindingsSort` ends: lines ~50,
  143, 288)
- `loom/src/planning/guidance/mod.rs` (`SessionGuidanceKind::FindingsSort { feature, ids }`) and
  the guidance renderer for it, `loom/src/planning/guidance/plugin.rs` (a `skills/sort-findings/*`
  prefix branch)
- `loom/src/plan_session/sandbox/permissions.rs`, `sandbox/mod.rs`, `sandbox/assert.rs`,
  `plan_session/guard/mod.rs` (the new kind's target and rules), their tests
  (`sandbox/tests_kinds.rs`, `tests_kinds_fixture.rs`, `tests_hosted.rs`)
- `loom/src/user_config/**`, `loom/src/fs/work_dir/config_sections/plan_config.rs`
  (`plan.findings_sort`)
- `loom/src/plan_server/mod.rs` or wherever `summaries::install(ctx)` is called (install the sort
  service beside it), `loom/src/plan_server/trace/view_route.rs` (enqueue after the
  `import_pending` call C3 added) and `loom/src/plan_server/trace/mod.rs` (route registration)
- `loom/src/plan_server/wire/trace.rs`, `wire/trace/**`, `wire/fixtures/trace.json`,
  `web/src/plan/api/schema-trace.ts`, `web/src/plan/api/fixtures/trace.json` (the `findings_sort` field)

## Where things are

- Summary scheduler: `plan_server/summaries/scheduler.rs` (`SessionSpawner` trait, pure),
  `spawner.rs` `RealSpawner::start_summary` (~:40-73) builds `StartRequest { kind:
  SessionKind::Summary, guidance, opening_origin: None, offer: None, feature: None, plan: None,
  extra_env }`; `plan_session/bridge/launch.rs:25-37` `StartRequest`; `backend.rs` (claude or codex
  by `plan.summary_backend`); `codex_spawner.rs` (`runs_outside_bridge`).
- Capacity today: `bridge/gate.rs:110-125` (one Summary and one non-Summary).
- Permissions: `sandbox/permissions.rs:77-82` `permission_mode`, `:143-148` `summary()` (read-only
  plus `Bash(loom plan summary *)`).
- Settings: `user_config/keys.rs:235-320` (`plan.summary_backend` style `KeySpec`), `plan.rs`
  `PlanSection`, `plan_config.rs:49-51` (`deny_unknown_fields`), `plan_keys_tests.rs`.

## Required outcome

1. D14 capacity, queue, triggers, setting and the `POST /api/findings/sort {feature}` route
   (handler in `plan_server/findings_sort/`, registered in `findings_routes()` in
   `plan_server/trace/mod.rs`; access `Action::TriageFindings` (add it to the hosted access
   table the way the status routes are); answers 409 with a reason when the setting is `off`).
2. A sort state per feature the web can read: add `findings_sort: { state: "idle"|"queued"|
   "running"|"failed"|"off"|"manual", detail: string|null, unsorted: number }` to the trace wire
   view (Rust `wire/trace.rs`, fixture, and the web twin `web/src/plan/api/schema-trace.ts` plus
   `web/src/plan/api/fixtures/trace.json`; W4 renders it). `failed` carries the reason (no session
   could start, the session failed, or N decisions were refused).
3. The session's guidance hands it the batch (at most 40 unsorted entries: id, text, `Where:`,
   source), existing groups (id, title, summary, importance), the feature's plans with states,
   stage ids and `Resolves:`, and the path where it must write its result JSON; it ends by running
   `loom plan findings apply --feature <f> --result <path>`. The skill text is W3's; you own the
   wiring and the guidance data.
4. Authoring sessions may run `loom plan findings set *` and `loom plan findings add *` (allowed
   in solo, asked in hosted like the other writer rules at `permissions.rs:118-124`), so the
   findings chat (C2, W3) can change statuses; update the rule-string tests.
5. Failure behaviour per proposal 4.2 (never blocks import, the page or a run; partial apply keeps
   what applied).

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_server::findings_sort
cargo test --manifest-path loom/Cargo.toml --lib plan_session::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::summaries
cargo test --manifest-path loom/Cargo.toml --lib user_config::
```
