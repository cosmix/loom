# plan-server / S1: typed services, the context, the request type, the final deletion

Tier: sonnet. Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory unless they start with `doc/`; run cargo from there. You run twice: wave 1 (foundation, before five codex units edit the consumers) and wave 3 (a fresh spawn: deletion). Your prompt says which wave.

## Goal

The planning server reaches its shared services through `PlanContext::services()`, a struct of typed fields, in place of the `TypeId` map in `src/plan_server/extensions.rs`. A service is set once per context; a second set is refused. After wave 3 `extensions.rs` and every `extensions()` call are gone.

## Files owned

- Wave 1: create `src/plan_server/services.rs` and the files of `src/plan_server/services/` that step 1 names; edit `src/plan_server/context.rs`, `request.rs`, `mod.rs`, `routes.rs`; visibility-only edits in the files listed in step 9.
- Wave 3: delete `src/plan_server/extensions.rs`; edit `context.rs`, `mod.rs`, `request.rs`, `routes.rs`, `src/plan_server/gate_tests.rs`, `src/plan_server/tests/**` (`baseline.rs`, `loading.rs`, `shutdown_pending.rs` hold `extensions()` calls), and the five integration tests `tests/plan_chat_operator.rs`, `tests/plan_chat_operator/support.rs`, `tests/plan_handoff_operator.rs`, `tests/planning_guidance_operator.rs`, `tests/file_mode_contracts.rs` (each calls `ctx.extensions().get::<T>()`; use the accessor).
- In `tests/plan_server_contracts.rs`, a comment only: the doc comment above `brief_route_has_its_provider_after_the_real_install_order`. New text: "`chat::install` builds the guidance provider and sets it in the context's services before the brief route can answer: an unknown id answering 404 `unknown_session` proves the provider is there, where a missing one answers 500 `internal`." Touch nothing else in that file.

## Read only

`src/plan_server/services_contract_tests.rs` (frozen; it calls `Slot<u32>` and `PlanContext::for_test`). `src/plan_server/extensions.rs` until wave 3. The consumers owned by the five codex units of wave 2: `chat/` (C1a); `guidance/`, `commands/`, `concept/`, `review/` (C1b); `files/`, `search/`, `summaries/`, `trace/`, `web_fetch/`, `uploads/` (C2); `run/`, `pressure/` (C3a); `ws/`, `router.rs`, `worker_owner.rs`, `src/web_server/`, `src/commands/status/web/` (C3b). Do not edit them except step 9 of wave 1.

## Start from

`PlanContext` and `unloaded`/`new` in `context.rs`; `ApiRequest` in `request.rs`; `install_all` in `routes.rs`.

## Steps (wave 1; the tree must still build with `Extensions` alive)

1. `services.rs`: `pub struct Slot<T: ?Sized>(RwLock<Option<Arc<T>>>)` with `new()`, a hand-written `impl<T: ?Sized> Default for Slot<T> { fn default() -> Self { Self::new() } }` (never `#[derive(Default)]`: it would require `T: Default`, which the `dyn GuidanceProvider` slot of `ChatState` cannot satisfy), `set(&self, Arc<T>) -> bool` (under the write lock; `false` and no change when a value is set), `get(&self) -> Option<Arc<T>>`, `get_or_init(&self, init: impl FnOnce() -> Arc<T>) -> Arc<T>` (init runs under the write lock and must not touch the same slot) and `#[cfg(test)] pub(crate) fn replace(&self, Arc<T>)`. Lock poisoning is ignored with `unwrap_or_else(PoisonError::into_inner)`. The `Slot` name collides with nothing at this path (`web_server::limits::Slot` and the private `commands::owner::Slot` live elsewhere; never import them here). Keep `Slot` in `services.rs`: the contract imports `crate::plan_server::services::Slot`. `services.rs` must stay under 400 lines, inline `#[cfg(test)]` code included: put the test helpers of step 6 in `src/plan_server/services/test_support.rs` (declared `#[cfg(test)] mod test_support;` in `services.rs`, holding an `impl Services` block; the private fields of `Services` are visible to it). If `services.rs` is still over 380 lines (`wc -l`), move the setters of step 5 to `src/plan_server/services/setters.rs` the same way (`mod setters;`, a second `impl Services` block). Run `wc -l` on every file you wrote before reporting.
2. `pub(crate) struct StopOnDrop(Arc<AtomicBool>)`; its `Drop` stores `true` (`SeqCst`).
3. `pub struct Services` with `pub(crate) fn new() -> Self`. Field order is binding, because Rust drops fields in declaration order: `driver_stop`, `poller_stop` (both `Slot<StopOnDrop>`) first; then `rebuilds`, `bridge`, `pressure_runs`, `settle_queue`, `search`, `concept`, `review`, `guidance`, `web_fetch`, `text_store` (all `Slot<_>`); then the built-ins (all `Arc<_>`, built in `new`): `run_jobs: RunJobs`, `dashboard: Dashboard`, `pressure_running: PressureRunning`, `leases: AuthoringLeases`, `catalogue: Catalogue` (`Catalogue::new()`), `board: Board`, `chat_state: ChatState`, `validation: ValidationCache` (all but `Catalogue` via `Default`); then `install_claimed: AtomicBool` (false); last, `#[cfg(test)] kept: Mutex<Vec<Arc<dyn Any + Send + Sync>>>`.
4. Built-in accessors return `&Arc<T>`, never fail: `run_jobs`, `dashboard`, `pressure_running`, `leases`, `catalogue`, `board`, `chat_state`, `validation`. Slot accessors return `Option<Arc<T>>`: `text_store` (`TextStore`), `search` (`SearchIndex`), `concept` (`ConceptState`), `review` (`ReviewState`), `bridge` (`crate::plan_session::bridge::Bridge`), `rebuilds` (`Rebuilds`), `pressure_runs` (`PressureRuns`), `settle_queue` (`SettleQueue`), `guidance` (`PlanGuidance`), `web_fetch` (`WebFetchSettings`). An accessor is never more visible than its type: `pub` for public types, `pub(crate)` for `pub(crate)` types (`RunJobs`, `Catalogue`, `ReviewState`, `PlanGuidance`), `pub(in crate::plan_server)` for `Dashboard`, `ChatState`, `Board`, `SettleQueue`.
5. Setters, `pub(crate)`, named `set_<accessor>` for every slot accessor (`set_text_store(&self, Arc<TextStore>)` and so on), plus `set_driver_stop(&self, Arc<AtomicBool>)` and `set_poller_stop(&self, Arc<AtomicBool>)` (they wrap the flag in `StopOnDrop`) and `web_fetch_or_init(&self, init: impl FnOnce() -> Arc<WebFetchSettings>) -> Arc<WebFetchSettings>`. Every setter, `set_driver_stop` and `set_poller_stop` included, returns `bool`, the result of `Slot::set`. A refused set also logs `tracing::warn!("<name> is already installed; the first one stays")`.
5a. `pub(crate) fn begin_install(&self) -> bool`: `!self.install_claimed.swap(true, SeqCst)`, so it returns `true` once per context and `false` after. It is the once-per-context gate of `routes::install_all` (step 8). The per-slot refusal of step 5 cannot stop a second install on its own: the installers start threads, subscriptions and shutdown hooks after their set, so a refused set would leave a second chat driver, recovery thread and quota poller running for services no accessor returns.
6. `#[cfg(test)]`: `replace_rebuilds(&self, Arc<Rebuilds>)`, `keep<T: Any + Send + Sync>(&self, Arc<T>)` and `kept<T: Any + Send + Sync>(&self) -> Option<Arc<T>>` (downcast scan of `kept`), all in `services/test_support.rs`.
7. `context.rs`: add field `services: Services` (built in `unloaded`) beside `extensions`, `pub fn services(&self) -> &Services`, and `#[cfg(test)] pub(crate) fn for_test(root: &Path) -> Arc<PlanContext>`. `for_test` wraps `PlanContext::new` (not `unloaded`: `new` also loads the project, so `project()` and `read_only()` do not panic) with `ReadOnly::from_problems(Vec::new())`, `BindInfo::new(SocketAddr::from(([127, 0, 0, 1], 0)), "t")`, `OwnWrites::default()`, and `.expect("test context")`. Also change `checklist_of` in `context.rs` (the `match self.extensions().get::<ConceptState>()`) to `match self.services().concept()`: C1b's unit moves the concept writer to `set_concept` in wave 2, so nothing writes the extension afterwards. Until that unit returns, `concept::install_with` still writes the extension and `checklist_of` reports no summary; that is expected.
8. `request.rs`: `ApiRequest.ctx` becomes `&'a Arc<PlanContext>`. `router.rs` already passes `&self.ctx` (an `Arc`), so it needs no edit. `mod.rs`: add `pub mod services;`; the contract session already added `#[cfg(test)] mod services_contract_tests;`, so keep that one line and add no second. `routes.rs`: `install_all` begins with `if !ctx.services().begin_install() { tracing::warn!("planning services are already installed for this context; the second install is skipped"); return; }`, before `install_hub_hooks` and every module install, so a second call starts no worker, subscription, shutdown hook or poller (production calls it once per context, from `start_with_routes` and `serve` in `mod.rs`; the gate makes that structural). Add an inline `#[cfg(test)]` test in `routes.rs` (or a `routes_tests.rs` beside it): `PlanContext::for_test` with `begin_install()` already called, then `install_all(&ctx)` leaves `ctx.services().bridge()`, `rebuilds()` and `text_store()` all `None` (the second call returned before any installer ran). Also in `routes.rs`: delete the `super::guidance::install(ctx);` line (C1b replaces that function with `guidance::provider(ctx: &PlanContext) -> Arc<PlanGuidance>`, which C1a calls inside `chat::install`).
9. Visibility-only edits (change the keyword, nothing else; the units keep them): `chat/mod.rs` `mod background;` to `pub(super) mod background;` and `struct ChatState` to `pub(super) struct ChatState`; `chat/background/mod.rs` `mod state;` to `pub(in crate::plan_server) mod state;`; `chat/background/state.rs` `Board` to `pub(in crate::plan_server)`; `commands/mod.rs` `mod owner;` to `pub(super) mod owner;`; `commands/owner.rs` `Catalogue::new` to `pub(in crate::plan_server)`; `review/mod.rs` `mod state;` to `pub(super) mod state;`; `trace/mod.rs` `mod settle_queue;` to `pub(super) mod settle_queue;` and `SettleQueue` to `pub(in crate::plan_server)`; `run/dashboard.rs` `struct Dashboard` to `pub(in crate::plan_server) struct Dashboard`.
10. Prove wave 1 with `cargo check --lib` only. Dead-code warnings for accessors and setters no consumer calls yet are expected until wave 2; `cargo test` fails to compile until the units fix their test files (those that build an `ApiRequest` from a bare `PlanContext`).

## Steps (wave 3)

1. Remove the `extensions` field and `extensions()` from `context.rs`, `pub mod extensions;` from `mod.rs`, delete `extensions.rs`.
2. `request.rs`: delete `reason_phrase`; `write_response` calls `crate::web_server::http::reason_phrase(status)` (C3b created it with every phrase of the old table plus 408, 431 and 500; `write_response_with_headers` keeps its `reason` parameter). The inline test `insufficient_storage_has_its_own_reason_phrase` keeps its assertion and imports the function from `crate::web_server::http` instead of `super`.
3. Repoint `gate_tests.rs` (delete `extensions_hold_one_value_per_type` and its import; fix the "typed extensions" words of its module doc on line 1), `src/plan_server/tests/**` and the five integration tests. Name the deleted test in your report: the stage files it as an expected test-integrity event. Any other assertion you touch changes only its accessor. `shutdown_pending.rs`: `Paused` and `BlockingDrop` go through `ctx.services().keep(..)` and `kept::<Paused>()`.
4. `rg -n 'xtensions|INSTALL' src/plan_server tests` shows no hit about the type map; remove any `#[cfg(test)]` helper no test calls.

## Traps

- Keep the field order of step 3. The two stop guards must drop before `bridge` and `rebuilds`: a context dropped without `stop_workers` must still set the chat driver's and the quota poller's stop flags before the bridge and rebuild service are released. `cleanup` in `worker_owner.rs` already joins module workers (`stop_workers`) before `drop(context)`; do not change that order.
- Never replace the per-field slots with one `OnceLock<Services>` set at the end of `install_all`: threads started during install (startup validation, chat driver, summaries tick, run strip) read services at once.
- `PlanContext::unloaded` stays free of disk reads; `loaded()` still panics before `load_project` (requests are held by `hold_until_loaded`).
- The old `INSTALL` mutexes serialized unrelated contexts in one process; nothing in `Services` may take a process-wide lock.
- `begin_install` is per context (a field of `Services`), never a `static`.

## Done when

Contracts `second-set-is-refused`, `fresh-context-has-plain-services` and `install-runs-once-per-context` pass (wave 3 proof); `install_all`'s first statement calls `begin_install`; `src/plan_server/extensions.rs` does not exist; `cargo build --all-targets` passes.

## Proof

```bash
cargo check --lib
cargo test --lib plan_server::services_contract_tests
cargo test --lib plan_server::gate_tests
cargo test --lib plan_server::tests::
```

The last three run in wave 3 only.
