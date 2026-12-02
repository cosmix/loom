# plan-server / C2: files, search, summaries, trace and web-fetch consumers (codex unit)

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory. No git, no `.loom/`; run no test that needs tmux, a git repository fixture or the network. Wave 2, beside C1a, C1b, C3a and C3b, whose files are disjoint from yours.

## Goal

Every `ctx.extensions()` call in your files becomes a `ctx.services()` call, and the one-method trait `RebuildingSink` is replaced by a closure. No file of yours mentions `extensions()` when the wave ends.

## Files owned

`src/plan_server/files/**`, `src/plan_server/search/**`, `src/plan_server/summaries/**`, `src/plan_server/trace/**`, `src/plan_server/web_fetch/**`, `src/plan_server/uploads/**` (no `extensions()` call there; touch it only if the compiler asks).

## Read only

`src/plan_server/services.rs` (S1 wrote it; the API below is on disk), `src/plan_server/extensions.rs`, `src/plan_server/services_contract_tests.rs` (frozen). S1 already made `trace::settle_queue` a `pub(super) mod` and `SettleQueue` `pub(in crate::plan_server)`; keep that.

The API (`ctx.services()` returns `&Services`). `Slot<T: ?Sized>` has `new`, `set`, `get`, `get_or_init` and `#[cfg(test)] replace`. Built-in, never fail, return `&Arc<T>`: `validation` (`ValidationCache`), `chat_state`, `leases`, `board`, `catalogue`, `run_jobs`, `dashboard`, `pressure_running`. Slots, return `Option<Arc<T>>`: `text_store`, `search`, `concept`, `review`, `bridge`, `rebuilds`, `pressure_runs`, `settle_queue`, `guidance`, `web_fetch`. Setters `set_<slot>(Arc<T>)` (a second call warns and changes nothing), `set_poller_stop(Arc<AtomicBool>)`, `web_fetch_or_init(init) -> Arc<WebFetchSettings>`. Test helpers: `#[cfg(test)] replace_rebuilds`, `PlanContext::for_test(&Path) -> Arc<PlanContext>`.

## Names shared with other units of the wave (settled)

- C1a keeps `chat::install(ctx: &Arc<PlanContext>)` unchanged; `summaries/spawner.rs` tests call it. C1a and C1b build the chat bridge and set `concept()`; you only read them.
- `web_fetch::settings(ctx)` and `web_fetch::policy(ctx)` keep their signatures: C1a's `chat/fetch_cmd.rs` and `bridge_config` call them.
- You own `Rebuilds` and `Attribution`. C1b's `concept/routes.rs` and C3a's `pressure/driver.rs` call `Rebuilds` methods whose signatures you leave as they are (`Rebuilds::with_spawner`, `suspend`, and the existing accessors).

## Start from

`install` in `files/mod.rs`, `search/mod.rs`, `summaries/mod.rs`, `trace/settle_queue.rs`; `settings` in `web_fetch/mod.rs`; `RebuildingSink` in `summaries/attribution.rs`; `Rebuilds::with_spawner` in `summaries/rebuilds.rs`.

## Steps

1. `files/mod.rs` `install`: `ctx.services().set_text_store(Arc::clone(&texts))`; the cache is `Arc::clone(ctx.services().validation())` (delete `ValidationCache::default()` and its insert); `tree_route` reads `req.ctx.services().validation()` (no `None` arm). `files/doc.rs`: `text_store(ctx)` reads `ctx.services().text_store()` (keep the 500); `cached_validation` reads `ctx.services().validation()` (no `?`; the `Option` result stays for a locked plan; fix its doc line). `files/save.rs` ~102 reads `ctx.services().text_store()`. Fix the two doc comments that say "in `ctx.extensions()`" (`files/texts.rs` ~108, `files/validate.rs` ~192).
2. `search/mod.rs` `install`: reads `text_store()`, ends with `ctx.services().set_search(Arc::clone(&index))`; the route reads `req.ctx.services().search()`.
3. `web_fetch/mod.rs`: `settings(ctx)` becomes `ctx.services().web_fetch_or_init(|| Arc::new(WebFetchSettings::load(ctx.runtime().clone())))`; keep its signature, `chat/fetch_cmd.rs` and `bridge_config` call it. Add nothing else.
4. `trace/settle_queue.rs`: `ctx.services().set_settle_queue(Arc::clone(&queue))`; `push` matches on `ctx.services().settle_queue()` and keeps its `NotCommitted` reason.
5. `summaries/mod.rs`: `set_rebuilds(Arc::clone(&rebuilds))` comes first in `install`, and a `false` result returns at once, before `follow_bridge`, `after_recovery`, `follow_engine`, `spawn_tick`, the poller and `register_shutdown`; `concept()` and `bridge()` from services. `start_quota_poller` creates the flag, calls `ctx.services().set_poller_stop(Arc::clone(&stop))` BEFORE `spawn`, and calls `spawn` only when that set returned `true` (today it spawns first and stores the flag after, so a refused store would leave a running poller with no stop guard); its return type becomes `Option<Arc<AtomicBool>>`, `None` when refused, and `register_shutdown` takes the option. Add a test beside the existing `start_quota_poller` test: with `set_poller_stop` already called on the context, `start_quota_poller` returns `None` and the injected `spawn` closure is never called. Delete the `PollerStop` struct and its `Drop`. `summaries/routes.rs`, `spawner.rs` (`parts`), `codex_spawner.rs` (~166) and `rebuilds.rs` (`Env::bridge`, which reads `self.ctx.upgrade()?.services().bridge()`) read the slots.
6. Replace `RebuildingSink` (`summaries/attribution.rs` ~30): delete the trait and `impl RebuildingSink for Bridge`. The field is `sink: Option<Arc<dyn Fn(Option<(&str, &str)>, Vec<String>) + Send + Sync>>`; `with_sink(self, sink: impl Fn(Option<(&str, &str)>, Vec<String>) + Send + Sync + 'static) -> Self` stores `Arc::new(sink)`; the call site (~316) calls `sink(Some((session, turn.as_str())), rebuilt.clone())`. Drop the `Bridge` import if unused. `rebuilds.rs` ~174: `if let Some(bridge) = ctx.services().bridge() { attribution = attribution.with_sink(move |turn, ids| bridge.set_rebuilding(turn, ids)); }`. In `attribution/tests.rs` the `Recorded` struct and its impl are replaced by an `Arc<Mutex<Vec<Naming>>>` that the closure given to `with_sink` pushes into (same conversion of `turn` to owned strings); the two assertions on the recorded list stay as they are.
7. Tests, same files. Each `extensions().get::<T>()` becomes its accessor (built-ins lose `.unwrap()`); each insert becomes its setter. `summaries/routes/tests.rs` ~70 uses `replace_rebuilds`: its context came out of `start`, which ran `install_all`; where no install ran, use `set_rebuilds`. `files/tests/doc.rs`: `context(dir)` calls `set_text_store`; the test that builds `ValidationCache::new(cache)` (~175) instead calls a new `#[cfg(test)] pub(crate) fn extend(&self, entries: HashMap<PathBuf, CachedValidation>)` that you add to `ValidationCache` in `files/validate.rs`, on `ctx.services().validation()`; the test at ~203 takes `Arc::clone(ctx.services().validation())` and drops its insert. `search/mod.rs` `route_tests` (~74): `start_with_routes` already ran `install_all`, so delete the lines that load a second `TextStore`, insert it and call `install(&server.ctx)` (a second `set_search` is refused), and any import left unused; `search/tests.rs` ~166 asserts `ctx.services().search().is_none()`.
8. A test context with the standard setup (`ReadOnly::from_problems(vec![])`, `OwnWrites::default()`, loopback `BindInfo`) becomes `PlanContext::for_test(root)`; keep `PlanContext::new` where the test pins the token or bind, uses `with_runtime`, or passes read-only problems. `files/tests/doc.rs` `context` returns a bare `PlanContext`; leave it unless a caller needs the `Arc`.

## Traps

- `files::install` must set the text store before `search::install` reads it; `routes.rs` keeps that order.
- `summaries::install` reads `concept()` and `bridge()` at install time, after chat and concept installs (C1a, C1b); a `None` still logs `summaries: no rebuilds: ...` as before.
- The poller thread is detached on purpose (see the comment above `start_quota_poller`); only the stop guard moves into `Services`. Do not own it through `own_worker`.
- `web_fetch_or_init` runs `init` under the slot's lock: `init` must not call `ctx.services()` for `web_fetch`.
- Do not change any assertion except to swap an accessor or setter in it. The deleted lines in `search/mod.rs` `route_tests` set up a second text store; no assertion goes with them. Name the `Recorded` replacement in `attribution/tests.rs` in your report.
- Other units' test files may not compile until they finish; errors outside your territory are theirs.

## Done when

No `xtensions`, `PollerStop` or `RebuildingSink` text remains in your territory (doc comments included: `files/doc.rs` ~300 and `summaries/mod.rs` ~37 say "extensions"); `cargo check --lib` passes.

## Proof

```bash
cargo check --lib
cargo test --lib plan_server::files:: --no-run
cargo test --lib plan_server::summaries::attribution
cargo test --lib plan_server::search::
cargo test --lib plan_server::trace::
cargo test --lib plan_server::web_fetch::
```
