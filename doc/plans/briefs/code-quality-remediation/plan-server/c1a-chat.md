# plan-server / C1a: chat consumers (codex unit)

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory. No git, no `.loom/`; run no test that needs tmux, a git repository fixture or the network (compile it, say so in the report). Wave 2, beside C1b, C2, C3a and C3b, whose files are disjoint from yours.

## Goal

Every `ctx.extensions().get::<T>()` and `.insert(..)` in `src/plan_server/chat/` becomes a `ctx.services()` call. `GuidanceSlot` and `ChecklistGuidance` are deleted; the chat's guidance provider lives in a `Slot` field of `ChatState`. The `None` branches that could only run while `ChatState` or the leases were missing are deleted. When the wave ends no file of yours mentions `extensions()`, and `.services()` appears in `chat/mod.rs`, `chat/dispatch.rs`, `chat/drafts.rs` and `chat/message.rs`.

## Files owned

`src/plan_server/chat/**` and nothing else. You edit no file outside it.

## Read only

`src/plan_server/services.rs` (S1 wrote it before your wave), `src/plan_server/extensions.rs`, `src/plan_server/services_contract_tests.rs` (frozen). S1 already widened `ChatState` to `pub(super)`, `chat::background` to `pub(super) mod`, `chat/background/mod.rs` `mod state` and `Board` to `pub(in crate::plan_server)`; keep those lines.

Services API (`ctx.services()` returns `&Services`). Built in, never fail, return `&Arc<T>`: `run_jobs`, `dashboard`, `pressure_running`, `leases` (`AuthoringLeases`), `catalogue`, `board`, `chat_state`, `validation`. Slots, return `Option<Arc<T>>`: `text_store`, `search`, `concept`, `review`, `bridge`, `rebuilds`, `pressure_runs`, `settle_queue`, `guidance`, `web_fetch`. Setters: `set_<accessor>(Arc<T>)` for each slot (a second call warns and changes nothing), `set_driver_stop(Arc<AtomicBool>)`. `crate::plan_server::services::Slot<T: ?Sized>` has `new`, `Default`, `set(Arc<T>) -> bool`, `get() -> Option<Arc<T>>`, `get_or_init` and `#[cfg(test)] replace(Arc<T>)`. Test helpers: `#[cfg(test)] Services::replace_rebuilds`, `PlanContext::for_test(&Path) -> Arc<PlanContext>`. `ApiRequest.ctx` is `&Arc<PlanContext>`.

## Pinned names shared with C1b (settled; neither unit waits for the other)

- You write `ChatState.guidance`: field `pub(in crate::plan_server) guidance: Slot<dyn GuidanceProvider>`, with `Slot` from `crate::plan_server::services`. `ChatState` keeps `#[derive(Default)]`.
- You write `pub(crate) fn install_with(ctx: &Arc<PlanContext>, host: Arc<dyn SessionHost>, guidance: Arc<dyn GuidanceProvider>, config_overrides: impl FnOnce(&mut BridgeConfig))` in `chat/mod.rs`. `pub fn install(ctx: &Arc<PlanContext>)` keeps its signature (the summaries tests call it).
- C1b writes `pub(crate) fn provider(ctx: &PlanContext) -> Arc<PlanGuidance>` in `src/plan_server/guidance/mod.rs` (loads the models, builds the provider, sets `services().guidance()`, returns it). You call `crate::plan_server::guidance::provider(ctx)` and pass the result as the `guidance` argument (an `Arc<PlanGuidance>` coerces to `Arc<dyn GuidanceProvider>`). `PlanGuidance` is `pub(crate)` in `guidance/mod.rs`.
- You keep `chat/guidance.rs` exports `GuidanceProvider`, `validate_feature`, `validate_plan` exactly as they are; C1b's `guidance/provider.rs` and tests import them.
- C1b keeps `commands::install(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>)`, `commands::{Builder, Catalogue}` and `commands::tests::call_route(ctx: &Arc<PlanContext>, query: &str) -> ApiResponse`. Your `tests_dispatch/commands.rs` calls it with `&f.ctx` (an `Arc<PlanContext>`), which compiles before and after C1b's edit.

## Start from

`install_with`, `bridge_config`, `turn_pins`, `DriverStop` and `ChatState` in `chat/mod.rs`; `launch`, `remember_holder`, `bridge`, `chat_state` in `chat/dispatch.rs`; `chat_state` in `chat/drafts/handlers.rs`; `GuidanceSlot`, `ChecklistGuidance`, `offered`, `FixedGuidance` in `chat/guidance.rs`.

## Steps

1. `chat/mod.rs`: add the `guidance` field. In `install_with`: take `state` as `Arc::clone(ctx.services().chat_state())` and `leases` as `Arc::clone(ctx.services().leases())`; call `state.guidance.set(guidance)` before `bridge_config`; keep `*lock(&state.returned) = returned::load(ctx)`. `bridge_config(ctx, state: &Arc<ChatState>)`: `closing_message` becomes `Arc::new(move || state.guidance.get().map(|provider| provider.closing_message()).unwrap_or_default())` (read at delivery, as the slot was). Replace the four inserts with `ctx.services().set_bridge(Arc::clone(&bridge))`; delete the slot, leases and state inserts. `install_with` returns `bool`: when `set_bridge` returns `false` it returns `false` at once, before `publish::subscribe`, `follow_*`, `background::install`, `commands::install`, the shutdown hook, `bridge.run` and `spawn_recovery`, so a refused install starts nothing; otherwise it returns `true`. Place `set_bridge` before every one of those calls (the bridge is built but not yet running). `install(ctx)` ignores the result: `routes::install_all` is already gated once per context by `Services::begin_install` (S1). Delete `DriverStop` (the struct, its `Drop`, its doc line) and call `ctx.services().set_driver_stop(stop)` where it was inserted. `turn_pins` reads `ctx.services().text_store()`. `install(ctx)` passes `crate::plan_server::guidance::provider(ctx)`.
2. `chat/dispatch.rs` `launch`: the provider is `state.guidance.get()`, with `Err(UNAVAILABLE.to_owned())` on `None` (a bare `ChatState` in a test may hold none). `remember_holder` calls `ctx.services().chat_state().remember_holder(&conn.browser)` with no `if let`. Delete `chat_state(ctx) -> Result<..>`: its callers (`dispatch.rs` ~194 and ~216, `kickoff_cmd.rs` ~17, `draft_continue.rs` ~27, `draft_cmd.rs` ~113 and ~137) bind `let state = ctx.services().chat_state();` and drop the `?`; clone the `Arc` only where a callee takes ownership. `bridge(ctx)` reads `ctx.services().bridge()` and keeps its `UNAVAILABLE` error: the bridge is a slot.
3. `chat/drafts/handlers.rs`: delete the local `chat_state` helper with its 503 `unavailable` closure; `listing` and `detail` use `req.ctx.services().chat_state()` directly and lose their `match` on `Err`. `chat/drafts.rs` `running` and `chat/message.rs` `chat_table` read `ctx.services().bridge()` and keep their `None` behaviour.
4. `chat/guidance.rs`: delete `GuidanceSlot`, `ChecklistGuidance`, `offered` and the imports only they used; fix the module doc and the doc line above the deleted slot. Run `rg -n 'FixedGuidance|session_brief|session_feature|offers_step|opening|BRIEF|PLUGIN' src/plan_server` and put under `#[cfg(test)]` each item that only tests still use (`FixedGuidance` is one; `offers_step` stays while `session_feature` uses it). Never change the visibility or `cfg` of `GuidanceProvider`, `validate_feature` or `validate_plan`.
5. `chat/background/mod.rs`: `board` is `Arc::clone(ctx.services().board())`; delete the insert. `chat/background/tests.rs` reads accessors.
6. Tests in `chat/**`: each `extensions().get::<T>()` becomes its accessor (built-ins lose `.unwrap()`); each insert becomes its setter. Every `install_with(..)` call gains the provider argument (`Arc::new(FixedGuidance)` unless the test needs another). The six swaps of `GuidanceSlot` (`tests_dispatch/recording.rs`, `scopes.rs` three, `start.rs` two) become `f.ctx.services().chat_state().guidance.replace(provider)`. `chat/tests.rs` ~229 reads `state.guidance.get()`. `tests_returned.rs::state_of` returns `Arc::clone(f.ctx.services().chat_state())`. A test context built with `ReadOnly::from_problems(vec![])`, `OwnWrites::default()` and a loopback `BindInfo` becomes `PlanContext::for_test(root)`; keep `PlanContext::new` where the test pins the token or bind, uses `with_runtime`, or passes read-only problems.
7. Delete from `chat/guidance/tests.rs` the tests of the deleted items: `checklist_guidance_refuses_an_offer_the_checklist_does_not_offer`, `kickoff_ids_are_offered_without_a_matching_checklist_or_feature`, `plan_follow_ups_is_offered_for_a_feature_with_a_metaplan_that_is_not_done`, `slot_replaces_provider_without_invalidating_an_existing_snapshot`, `checklist_provider_refuses_an_offer_from_another_feature`. Also delete `a_start_with_an_id_the_checklist_does_not_offer_is_refused_by_the_provider` in `chat/tests_dispatch/start.rs`: it relies on the default `ChecklistGuidance` refusing an id, and `FixedGuidance` accepts every id. Its twin `a_replaced_provider_decides_which_offer_ids_start_a_chat` stays, with its swap written as in step 6. Switch the `ChecklistGuidance` call in `an_offer_shared_by_two_features_asks_the_session_to_select` to `FixedGuidance`. Name these six deletions in your report: the stage files them as expected test-integrity events. Delete no other test.

## Traps

- `provider(ctx)` runs inside `chat::install`, before `install_with`; `routes.rs` no longer calls `guidance::install`.
- `install_with` must still run once per context in production: a second `set_bridge` is refused, leaves the first bridge, and `install_with` returns `false` before any side effect. Add one test in `chat/tests.rs`: install twice on one context with a fake host; the second call returns `false`, `ctx.services().bridge()` is `Arc::ptr_eq` to the first, and the shutdown registry holds one `chat sessions` hook (or, if the registry exposes no count, the fake host records no second driver start). Any other test that installs twice on one context is a defect to report.
- Never add a `static` mutex or cell anywhere.
- `web_fetch::settings(ctx)` and `web_fetch::policy(ctx)` keep their signatures (C2 owns the file); `chat/fetch_cmd.rs` and `bridge_config` call them.
- Do not change any assertion except to swap an accessor or setter in it; the only deleted tests are the six of step 7.
- Other units' test files may not compile until they finish; errors outside `chat/` are theirs. A test that fails because a slot is empty has an install-order bug: report it.

## Done when

`rg -n 'xtensions|GuidanceSlot|ChecklistGuidance|DriverStop' src/plan_server/chat` is empty; `cargo check --lib` passes once C1b has written `guidance::provider`; the chat tests compile.

## Proof

The test commands need the whole library to compile, which holds once every unit of the wave has returned; until then `cargo check --lib` is your proof and the main agent runs the rest after the wave.

```bash
cargo check --lib
cargo test --lib plan_server::chat:: --no-run
cargo test --lib plan_server::chat::guidance
cargo test --lib plan_server::chat::tests_drafts
```
