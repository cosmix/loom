# Brief: converge

Stage `outer-wall-closures`, plan `PLAN-loom-priority-fixes`. You are `loom-software-engineer` (sonnet, effort high). Fixture-backed test convergence: Codex runs no fixture tests, so you run them. You start after every codex row (`web-grammar`, `web-opt-in`, `knowledge-access`, `knowledge-emitters`, `completion-rejection`, `knowledge-hint`, `doctrine`) returned. Read the stage prose `doc/plans/briefs/loom-priority-fixes/outer-wall-closures/stage.md` first (design, invariants, residuals, the "Planned edits of pinned tests" table).

## Files you own (write)

Test files, yours from the start:

- `loom/src/sandbox/config/tests.rs`
- `loom/src/plan/schema/tests/validation_tests.rs`
- `loom/src/plan/schema/validation/criterion_hazards/docs_root_tests.rs`
- `loom/src/orchestrator/terminal/launch/tests_launch_capsule.rs`
- `loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs`
- `loom/src/orchestrator/terminal/launch/tests_capsule.rs`
- `loom/src/orchestrator/signals/generate_missing_allow_write_tests.rs`

Ownership passes to you now (the codex rows have returned): `loom/src/sandbox/settings/tests.rs` (the `web-grammar` row only touched its three struct literals), and every file the codex rows wrote: `loom/src/models/stage/{sandbox_config,web_tools,mod,kinds}.rs`, `loom/src/orchestrator/terminal/launch/session_settings/contents.rs` and `contents/web_tools.rs`, `loom/src/plan/schema/validation/sandbox_rules.rs`, `loom/src/sandbox/{config,mod,merge_resolver,settings}.rs`, `loom/src/sandbox/settings/policy.rs`, `loom/src/orchestrator/terminal/launch/prepare.rs`, `loom/src/verify/completion/{knowledge,knowledge_scope,mod,static_gates}.rs`, `loom/src/commands/knowledge/{mod,grant_hint}.rs`, `skills/loom-plan-writer/SKILL.md`, `skills/loom-plan-writer/references/sandbox.md`, `README.md`. You edit those only to make a failing test or contract pass, or to fix a review finding; keep each change minimal and say in your report what you changed and why.

## Read-only

The frozen contracts: `loom/src/orchestrator/terminal/launch/outer_wall_contract_tests.rs`, `loom/src/plan/schema/validation/sandbox_rules/web_tools_contract_tests.rs`, `loom/tests/knowledge_grant_contracts.rs`, `loom/src/verify/completion/knowledge_contract_tests.rs`. Never edit them and never weaken an assertion to green a test. Their `mod` scaffold lines in parent modules stay. If a contract cannot pass because it contradicts the design, stop and report the contradiction with the contract id.

## Steps

1. `cargo check --manifest-path loom/Cargo.toml --all-targets`; fix compile errors in the codex rows' files first (they ran no tests and could not compile every target in a shared tree).
2. Run the contract targets and fix the production code until they pass: `cargo test --manifest-path loom/Cargo.toml --test knowledge_grant_contracts`; `cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::terminal::launch::outer_wall_contract_tests plan::schema::validation::sandbox_rules verify::completion::knowledge_contract_tests`.
3. Flip the pinned tests exactly as the prose table says (test file, test name, edit). Every edit keeps the test's intent for the sessions that still hold the grant; keep each test function under 50 lines. Facts to use:
   - `knowledge_access(stage_type, kind)`: `Write` for `Merge` (any stage type) and for `Stage` or `Knowledge` sessions of `Knowledge` and `KnowledgeDistill` stages; `ReadOnly` for everything else.
   - A `ReadOnly` merged config: no knowledge `allow_write`; `deny_write` holds exactly one knowledge entry, the directory without a glob (default root: `doc/loom/knowledge`; docs root `docs`: `docs/loom/knowledge`) unless an authored glob-free ancestor deny covers it. A `Write` config: `allow_write` holds `<root>/loom/knowledge/**` and no knowledge deny.
   - Settings emission: a knowledge deny is dropped only when the same config grants the directory; otherwise `denyWrite` carries the entry as written and `permissions.deny` carries `Edit(<dir>/**)`.
   - `tests_capsule.rs`: `default_sandbox()` is a `Standard` merge, so every kind's capsule gains `doc/loom/knowledge` in `denyWrite`, `Edit(doc/loom/knowledge/**)` in `permissions.deny`, and `WebFetch`, `WebSearch` in `permissions.deny` (`TOOL_DENIES` is the whitespace-separated list of tool names).
   - `generate_missing_allow_write_tests.rs` `summary_inherits_plan_and_respects_network_override`: `summary.deny_write` becomes `["protected/**", "doc/loom/knowledge"]` (the signal's sandbox summary lists the merged `Standard` deny).
   - `default_deny_read` no longer holds any entry containing `../`.
4. New tests (each focused, under 50 lines, in a file you own):
   - `web_tools.rs` (inline `#[cfg(test)] mod tests`, you may add it there): grammar and coverage unit tests: uppercase host, trailing dot, port, scheme, `*`, `*.`, `*.*.x`, a 63- and a 64-byte label, a 253- and a 254-byte host, `docs.rs` under `*.rs`, `rs` under `*.rs`, `*.docs.rs` under `docs.rs`, `*` as an allowed domain, the same host in `additional_domains`, duplicates removed by `web_fetch_hosts`, error text of both kinds.
   - `tests_capsule_routes.rs`: no capsule denies `SendMessage` or `ListAgents`; the launch wrapper script text carries `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1` (use the wrapper helpers the neighbouring launch tests use).
   - `validation_tests.rs`: a stage `deny_read: ["../secrets/**"]` fails validation naming the entry; a plan-level one too; the knowledge `deny_write` warning fires for a plan holding a `knowledge` or `knowledge-distill` stage and not for a `Standard`-only plan, at plan and stage level (move the existing three tests' fixtures to carry such a stage).
   - `sandbox/config/tests.rs`: `merge_config_for(.., StageType::Standard, SessionType::Merge, ..)` holds the grant and no knowledge deny; a `Standard` stage with docs root `docs` holds the deny `docs/loom/knowledge`; an authored glob-free ancestor deny (`doc`) leaves no extra directory entry; an authored `doc/**` ancestor still gets the directory entry.
   - `sandbox/settings/tests.rs`: the splits in the prose table, including the contradiction case and the `ReadOnly` scrub case (exactly one `Edit(doc/loom/knowledge/**)`).
5. Run, and fix until green: `cargo test --manifest-path loom/Cargo.toml --lib -- sandbox:: models::stage:: plan::schema:: orchestrator::terminal::launch:: orchestrator::signals:: verify::completion:: commands::knowledge:: plan_session::sandbox`; then `cargo test --manifest-path loom/Cargo.toml --test knowledge_grant_contracts --test plan_session_sandbox_contracts --test sandbox_route_contracts --test daemon_completion_contracts --test daemon_owned_commits_contracts`; then `cargo test --manifest-path loom/Cargo.toml --test integration -- capsule:: relay_commit_e2e::` (a probe that skips because the host cannot run the sandbox is not a failure; say so in the report). Any failing test in a file nobody owns (for example `loom/src/stage_cache/session_contract_tests.rs`, `loom/tests/sandbox_route_contracts.rs`) whose cause is this stage's change: fix the test minimally and name it in the report.
6. `cargo test --manifest-path loom/Cargo.toml --test maintainability`; `cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings`; `cargo fmt --manifest-path loom/Cargo.toml --all -- --check` (you may run `cargo fmt --all` once here: the codex rows are done); `RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps`. If a ledgered file shrank, run `LOOM_LEDGER_TIGHTEN=1 cargo test --manifest-path loom/Cargo.toml --test maintainability` and keep `loom/maintainability-baseline.txt` (it is a plan-level ratchet file, not in `files:`).
7. Re-read the diff of the codex rows against the stage INVARIANTS (prose) once: bypass key for every kind; no bare `WebFetch` deny next to an allow; no uncovered host emitted; `SESSION_TOOL_DENIES` untouched; one knowledge decision function; a merge session holds the grant; no deny nested beneath an emitted directory deny; the completion rule keys on stage type only. Fix any violation.

## Traps

- The Codex rows ran no tests: expect compile errors and wrong expectations in their code; fix the code, not the contract.
- `tests_capsule.rs` expands `{R}`, `{T}`, `{H}` templates: add the new entries to the right template lists (the knowledge deny is relative, not templated).
- Record surprises and decisions with `loom memory note` / `loom memory decision`; never Claude Code auto-memory. Do not edit `doc/loom/knowledge/**`.
- Format only your own files while iterating (`rustfmt --edition 2021 <file>`), `cargo fmt --all` only in step 6.

## Report

Files changed (tests, then production fixes with the reason), check results per command, tests you could not make pass and why, probes that skipped. Under 250 words.
