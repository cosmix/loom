# Contract surface of stage `doctrine`

Read by the contract session before it writes any test, and by the workers of the stage, who make the frozen files pass and never edit them. Every path is relative to the repository root (the stage's working directory), so Rust files carry the `loom/` prefix. Test paths are full libtest paths.

- R1. A contract file `a/b/x_contract_tests.rs` is module `a::b::x_contract_tests`, declared by a plain `#[cfg(test)] mod x_contract_tests;` in the file that owns directory `a/b/`. The contract session adds that line. No `#[path]`, no module nested in a `#[path]` module.
- R2. A contract file imports only crate-visible items by their real path. A helper private to a `#[path]` test module is copied into the contract file, never imported. Where a contract needs a production item that is private today, this sheet names the visibility and path the implementer must give it.
- R3. An integration-test contract is its own file `tests/<name>.rs` (test path = bare function name).

Every contract must fail before the implementation exists; a compile failure counts. Captured runner output in a fixture is copied from the real tool or its source, never written from memory.

## Relay guard: `loom/src/hooks/guard/relay/relay_guard/help_exempt_contract_tests.rs`

Mod line `#[cfg(test)] mod help_exempt_contract_tests;` in `loom/src/hooks/guard/relay/relay_guard/mod.rs`. Tests under `hooks::guard::relay::relay_guard::help_exempt_contract_tests`.

- Calls: `super::check(ctx: &Context) -> Result<Verdict, Unparsed>` (`pub(crate)`, unchanged), `crate::hooks::guard::context::Context::for_test`, `crate::hooks::guard::verdict::{Block, Verdict}`. `kind::invocation` stays private to the module.
- Fixture: copy `payload(tool, command)` and `evaluate(command)` from `relay_guard/tests.rs` (private there): `check(&Context::for_test(&[], json!({"tool_name": "Bash", "tool_input": {"command": command}}))).unwrap()`.
- `a_piped_help_call_is_allowed` (`help-call-is-not-a-relay`): `loom check --help 2>&1 | head -30`, `loom check -h 2>&1 | head`, `loom stage commit --help | head -3` and `loom stage commit s1 --help > out` give `Verdict::Allow`. Fails on classifying every `loom check` and `loom stage commit` word as relaying (the current code).
- `a_flag_before_help_keeps_the_call_relaying` (`flag-before-help-still-relays`): `loom stage commit s1 -m -h > log` and `loom stage commit s1 -m x --help > log` give `Verdict::Block(block)` with `block.rule == "relay-stdout"`, and in the same test `loom stage commit s1 --help > log` gives `Verdict::Allow`. The Allow leg keeps the test red before the change. Fails on exempting a command whenever `-h` or `--help` appears anywhere, and on no exemption.
- `a_piped_static_check_is_allowed` (`static-check-is-not-a-relay`): `loom check s1 --static 2>&1 | head -30`, `loom check s1 --static > log` and `loom check s1 --static | rg gap` give `Verdict::Allow`; in the same test `loom check s1 --criterion 1 > log` and `loom check s1 > log` still give `Verdict::Block` with rule `relay-stdout`. `--static` runs locally and relays nothing. Fails on classifying every `loom check` as relaying, and on exempting every `loom check`.

## Codex fix lane: `loom/src/commands/subagents/native_cli_fix_lane_contract_tests.rs`

Mod line `#[cfg(test)] mod native_cli_fix_lane_contract_tests;` in `loom/src/commands/subagents/mod.rs`, beside `mod native_cli_tests;` (plain, R1). Tests under `commands::subagents::native_cli_fix_lane_contract_tests`.

- Calls: `super::native_start::{start_in, Site}` (`start_in(args: StartArgs, site: &Site, native_backend: bool, err: &mut dyn Write, sink: &mut dyn RelaySink) -> Result<i32>` is `pub(super)`; a sibling module of `commands::subagents` can call it), `super::native_args::StartArgs`, `crate::relay::emit::{RelayMode, RelaySink}`, `crate::relay::emit::test_support::{context_for, RelayFixture}` (`pub(crate)`), `crate::models::session::SessionType`, `crate::verify::review::store::{write_round, ReviewRound, RECORD_VERSION}`.
- Fixture: the contract file builds its own harness. Copy from `native_cli_tests.rs` (`Harness` and `VecSink` are private there, in a plain module that is not importable): `VecSink`, and from `Harness` only `new()` (`context_for(SessionType::Stage)`, a `Site { mode: RelayMode::Relay(fixture.context.clone()), cwd: fixture.cwd.clone() }`, `brief.md` written in `site.cwd`), `root()` (`fixture.context.work_dir`), `start_args(unit)` (`StartArgs { provider: "codex", unit, brief, model: "gpt-6.2-sol", effort: "high", after: Vec::new() }`) and a `start(unit) -> i32` calling `start_in(args, &site, true, &mut err, &mut sink)`. A ticket count is `fs::read_dir(&fixture.context.scratch_dir).count()`. The round: the literal of `src/commands/verify_timing_tests.rs::record_round` (version `RECORD_VERSION`, round 1, agent `reviewer-1`, empty findings, `malformed: None`) plus `scope`, written with `write_round(&root, "stage-a", &round)`; the stage id of the context is `stage-a`.
- `a_codex_start_after_a_full_round_is_refused` (`codex-start-refused-after-review`): a round with `scope: None`; `start("unit") == 3`; stderr names `review round`; the scratch directory holds no ticket. Fails on admitting codex jobs as fix workers.
- `a_codex_start_after_a_scoped_round_is_admitted` (`codex-start-admitted-after-scoped-round`): a round with `scope: Some(vec!["src/a.rs".into()])`; `start("unit") == 0` and one ticket. Then write an unscoped round 2 and `start("unit-2") == 3` with no second ticket. The second leg keeps the test red before the change; it fails on closing the lane for a scoped round and on never closing it.

## Oversized stage warning: `loom/src/plan/schema/tests/v2_oversized_stage_contract_tests.rs`

Mod line `mod v2_oversized_stage_contract_tests;` in `loom/src/plan/schema/tests/mod.rs`. Test `plan::schema::tests::v2_oversized_stage_contract_tests::a_standard_stage_with_17_contracts_warns` (`oversized-stage-warns`).

- Calls: `crate::plan::schema::validation::v2_lints::{run, LintContext, LintFinding}` (`run(ctx, notes) -> Vec<LintFinding>`, unchanged), `crate::plan::schema::{ContractSpec, LoomConfig, LoomMetadata, StageDefinition, StageType}`. `LintFinding { stage_id: Option<String>, message: String, error_in_v2: bool }`.
- Fixture: copy `contract`, `stage`, `plan` and `matching` from `src/plan/schema/tests/v2_contract_lint_tests.rs` (private there; `matching(metadata, repo_root, needle)` filters `run` output by message). Contract ids must be unique inside a stage: `format!("c{i}")`.
- Asserts: a `standard` stage `big` with 17 contracts gives exactly one finding for `needle = "contracts, more than"` with `stage_id == Some("big")`, `!error_in_v2` and a message containing `'big'` and `17 contracts`; the same stage with 16 contracts, and an `IntegrationVerify` stage with 17, give none. The message format is `Stage '<id>' has <n> contracts, more than 16: split it at a seam ...`. Fails on an off-by-one bound and on counting other stage types.

## Doctrine text: three files in `loom/src/orchestrator/signals/`

Each is declared by a plain `#[cfg(test)] mod <name>;` in `loom/src/orchestrator/signals/mod.rs` (R1). They import through `super::`: `super::test_prose::{ORCHESTRATION_SKILL, collapse_whitespace}` (`pub(super)`), `super::format::format_codex_implementers_section`, `super::cache::{generate_stable_prefix, generate_integration_verify_stable_prefix, generate_knowledge_distill_stable_prefix}`, `super::v2_section::append_v2_section(content: &mut String, stage: &Stage, work_dir: &Path)`, the way `exploration_doctrine_contract_tests.rs`, `exit_doctrine_contract_tests.rs` and `logic_review_contract_tests.rs` do.

- `effort_doctrine_contract_tests.rs`, `the_codex_section_states_effort_high` (`codex-effort-is-high`): `crate::codex::CODEX_IMPLEMENTER_EFFORT == "high"`. For `format_codex_implementers_section(&Implementers::new(vec![Implementer::Codex]), &lane)` with `lane` `CodexLane::Native` and then `CodexLane::Legacy`, after `collapse_whitespace`: the text contains `--effort high`, and with the one sentence ``Use `--effort xhigh` only for a unit the plan marks as algorithmically hard`` removed no `xhigh` remains. Fails on changing the template and leaving the constant (the start form interpolates the constant).
- `verdict_doctrine_contract_tests.rs`, `every_prefix_names_the_verdict_wait` (`signals-name-the-verdict-wait`): each of the three prefixes contains ``loom stage verdict <stage-id> --wait 540`` and ``again while it prints `pending` ``, and none contains `Filing ends your session` or `Else a new session starts`. A v2 standard `Stage { id: "doctrine", plan_version: 2, stage_type: StageType::Standard, ..Stage::default() }` rendered with `append_v2_section(&mut signal, &stage, tempdir.path())` contains `loom stage verdict doctrine --wait 540`. Fails on doctrine that still tells the agent to stop after filing.
- `session_start_doctrine_contract_tests.rs`, `session_start_names_knowledge_the_graph_and_delegation` (`session-start-names-knowledge-and-delegation`): `ORCHESTRATION_SKILL` cut at the `## Session start` heading up to the next `## ` heading, then `collapse_whitespace`, contains ``knowledge `INDEX.md` ``, `unless the project configures another docs root`, `loom knowledge context --query`, `loom map --outline|--find-all|--impact`, `` `Explore` subagent``, `` `model: haiku` ``, `sonnet`, `` `effort: high` `` and `never sweeps the codebase itself`; the text naming the knowledge `INDEX.md` precedes the text naming `.loom/work/signals/`. Fails on doctrine that lets an opus or fable orchestrator explore by itself.

## Shell mirror

`loom-hooks/_relay_kinds.sh` (`relay_kind_at`) does not change. It decides which kinds the PostToolUse helper accepts. A help call and a `--static` check write no ticket and print no relay line, so an extra allowed kind permits nothing: the hook exits at its fast path without a relay line. `loom-hooks/tests/loom-relay-kinds.sh` pins `memory` for `loom memory note --help` and `check` for `loom check s1`, and `loom/src/relay/kind_hook_parity_tests.rs` pins only the list of control kinds, which D11 leaves alone. The shell test `loom-hooks/tests/loom-relay-guard.sh` drives the Rust guard binary and needs no new line.

## Pre-commit hook checks that the stage's acceptance carries

`loom/.githooks/pre-commit` runs at `loom stage commit`, inside the session: it refuses a partial index (a staged path with unstaged edits);
runs `cargo fmt` in `loom/` over the whole crate and re-stages the staged files; runs `bunx markdownlint-cli2 --fix <staged .md>` for staged
Markdown outside `doc/plans/` and `loom/tests/fixtures/`; runs `LOOM_LEDGER_TIGHTEN=1 cargo test --quiet --test maintainability` in `loom/` and fails when a ledgered file or
function grew or a new one passes the limits (lowered rows are staged); and, when a staged Rust diff adds or edits a `///` or `//!` line, runs
`RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps`. Equivalent acceptance commands:
`cargo fmt --manifest-path loom/Cargo.toml --check`, `bunx markdownlint-cli2 <each edited .md outside doc/plans>`,
`cargo test --manifest-path loom/Cargo.toml --test maintainability`, and the rustdoc command above.
