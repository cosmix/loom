# plan-server / C1b: guidance, commands, concept and review consumers (codex unit)

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory. No git, no `.loom/`; run no test that needs tmux, a git repository fixture or the network (compile it, say so in the report). Wave 2, beside C1a, C2, C3a and C3b, whose files are disjoint from yours.

## Goal

Every `ctx.extensions().get::<T>()` and `.insert(..)` in `guidance/`, `commands/`, `concept/` and `review/` becomes a `ctx.services()` call. `guidance::install` is replaced by `guidance::provider`, which builds the production guidance provider and hands it to the caller. When the wave ends no file of yours mentions `extensions()`.

## Files owned

`src/plan_server/guidance/**`, `src/plan_server/commands/**`, `src/plan_server/concept/**`, `src/plan_server/review/**`. You edit no file outside them.

## Read only

`src/plan_server/services.rs` (S1 wrote it before your wave), `src/plan_server/extensions.rs`, `src/plan_server/services_contract_tests.rs` (frozen), `src/plan_server/chat/guidance.rs` (`GuidanceProvider`, `validate_feature`; C1a keeps them unchanged). S1 already widened `commands::owner` to `pub(super) mod`, `Catalogue::new` to `pub(in crate::plan_server)` and `review::state` to `pub(super) mod`; keep those lines.

Services API (`ctx.services()` returns `&Services`). Built in, never fail, return `&Arc<T>`: `run_jobs`, `dashboard`, `pressure_running`, `leases`, `catalogue` (`Catalogue`), `board`, `chat_state`, `validation`. Slots, return `Option<Arc<T>>`: `text_store`, `search`, `concept` (`ConceptState`), `review` (`ReviewState`), `bridge`, `rebuilds`, `pressure_runs`, `settle_queue`, `guidance` (`PlanGuidance`), `web_fetch`. Setters: `set_<accessor>(Arc<T>)` (a second call warns and changes nothing). `Slot<T: ?Sized>` has `new`, `set`, `get`, `get_or_init` and `#[cfg(test)] replace`. Test helpers: `#[cfg(test)] Services::replace_rebuilds`, `PlanContext::for_test(&Path) -> Arc<PlanContext>`. `ApiRequest.ctx` is `&Arc<PlanContext>`.

## Pinned names shared with C1a (settled; neither unit waits for the other)

- You write `pub(crate) fn provider(ctx: &PlanContext) -> Arc<PlanGuidance>` in `guidance/mod.rs`. C1a calls it inside `chat::install` and passes the result to `chat::install_with`.
- C1a writes `pub(crate) fn install_with(ctx: &Arc<PlanContext>, host: Arc<dyn SessionHost>, guidance: Arc<dyn GuidanceProvider>, config_overrides: impl FnOnce(&mut BridgeConfig))` in `chat/mod.rs`, and the field `pub(in crate::plan_server) guidance: Slot<dyn GuidanceProvider>` on `ChatState`. Your rewritten install test uses both.
- You change `commands::tests::call_route` to `call_route(ctx: &Arc<PlanContext>, query: &str) -> ApiResponse`. C1a's `chat/tests_dispatch/commands.rs` already passes `&f.ctx`. You keep `commands::install(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>)` and the `pub(crate) use` of `Builder` and `Catalogue`.

## Start from

`install` in `guidance/mod.rs`; `route` in `guidance/brief_route.rs`; `install` and `commands` handler in `commands/mod.rs`; `install_with` in `concept/engine.rs`; `setup::install` in `review/setup.rs`; `commands.rs` ~112 and `turn_routes.rs` ~27 in `review/`.

## Steps

1. `guidance/mod.rs`: delete `install` and the `GuidanceSlot` import. Add `pub(crate) fn provider(ctx: &PlanContext) -> Arc<PlanGuidance>`: the model loading and defaults fallback of the old `install` (`GuidanceModels::load(ctx.root())`, on error warn and `GuidanceModels::resolve(&PlanConfig::default(), &UserConfig::default())`), then `let provider = Arc::new(PlanGuidance::new(models)); ctx.services().set_guidance(Arc::clone(&provider)); provider`. Drop the `Arc<PlanContext>` import if unused.
2. `guidance/brief_route.rs` reads `req.ctx.services().guidance()` and keeps its 500 `internal` answer on `None` (a test context may hold no provider).
3. `commands/mod.rs` `install(ctx, bridge)`: `let catalogue = Arc::clone(ctx.services().catalogue());` in place of `Catalogue::new()` and the insert; the `commands` handler reads `req.ctx.services().catalogue()` and replaces `catalogue.zip(session).and_then(..)` with `session.and_then(|id| catalogue.table(id))`, so a missing session or a catalogue with no table still answers the loading table. The `None` arm for a missing catalogue is gone. `commands/owner.rs`: only visibility or doc lines S1 left; do not change `Catalogue`'s behaviour.
4. `concept/engine.rs`: `ctx.services().set_concept(Arc::clone(&state))`; fix the doc line at ~24 that says "shared through `ctx.extensions()`". `concept/routes.rs` reads `rebuilds()` and `concept()` (keep the `None` answer for `concept`). `review/setup.rs`: `ctx.services().set_review(Arc::clone(&state))`. `review/commands.rs` ~112 reads `review()`; `review/turn_routes.rs` ~27 reads `bridge()` and keeps its `None` behaviour. Fix the module doc of `review/state.rs` that says "held in the context's extensions".
5. Tests in your files: each `extensions().get::<T>()` becomes its accessor (built-ins lose `.unwrap()`), each insert its setter (`guidance/tests.rs` ~93 `set_guidance`; `concept/tests_rebuilds.rs` ~240 `set_rebuilds`, or `replace_rebuilds` when the context ran `install_all` or `start`). A test context with the standard setup (`ReadOnly::from_problems(vec![])`, `OwnWrites::default()`, loopback `BindInfo`) becomes `PlanContext::for_test(root)`; keep `PlanContext::new` where the test pins the token or bind, uses `with_runtime`, or passes read-only problems. A bare `PlanContext` handed to `ApiRequest { ctx: .. }` (`commands/tests.rs`, `commands/contract_tests.rs`, `guidance/tests.rs`) needs `Arc::new(ctx)` and `ctx: &ctx`.
6. `guidance/tests/install.rs`: the module doc and the helper `chat_installed` change. Build the provider with `crate::plan_server::guidance::provider(&ctx)`, then call `install_with(&ctx, Arc::new(IdleHost), provider, move |config| { .. })` with the same overrides. Rewrite `install_replaces_the_chat_provider_and_serves_the_same_one_to_the_brief_route` (rename it `provider_is_the_one_chat_and_the_brief_route_share`): assert with `Arc::as_ptr` data-pointer comparison that the provider `provider(&ctx)` returned, `ctx.services().guidance()` and `ctx.services().chat_state().guidance.get()` are one object; keep the brief-content and `brief_response` assertions that still apply, taking the pre-install brief checks out because there is no pre-install state any more. Name this rewrite in your report: the stage files it as an expected test-integrity event, together with the deleted pre-install assertions.

## Traps

- `guidance::provider` is the only writer of the `guidance` slot of `Services`; calling it twice leaves the first provider in the slot and returns the second, so production calls it once, from `chat::install`.
- Do not touch `chat/**`. A compile error there is C1a's.
- Do not change any assertion except to swap an accessor or setter in it, apart from the rewrite named in step 6.
- Other units' test files may not compile until they finish. A test that fails because a slot is empty has an install-order bug: report it.

## Done when

`rg -n 'xtensions|GuidanceSlot' src/plan_server/guidance src/plan_server/commands src/plan_server/concept src/plan_server/review` is empty; `cargo check --lib` passes once C1a has written `install_with`; your module tests compile and the ones that need no tmux pass.

## Proof

The test filters need the whole library to compile, which holds once every unit of the wave has returned; until then `cargo check --lib` is your proof and the main agent runs the filters after the wave.

```bash
cargo check --lib
cargo test --lib plan_server::guidance:: --no-run
cargo test --lib plan_server::concept::
cargo test --lib plan_server::review::
cargo test --lib plan_server::commands::
```
