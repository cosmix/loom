# w3-session — planning session, pressure, plan lints and inputs, lifecycle

Stage `docs-root-core` of `doc/plans/PLAN-docs-root.md`. Read the plan's **Decisions** and the
stage YAML's **PUBLIC SURFACE** (including **SEAMS**) first, by line range. w1 has landed
`crate::fs::docs_root` (`DocsRoot` with `plans()`, `knowledge()`, `knowledge_prefix()`,
`summaries()`, `product()`, `prefix()`, `name()`; `docs_root_for(repo_root)`). w1b has landed
the SEAMS signatures, including `plan_session::scope::{kickoff_target, SessionScope::team,
SessionScope::address, load}` with a trailing `&DocsRoot`, and the deletion of
`target_guard::knowledge_prefix()`. Never change a SEAMS signature; never re-derive the root.

## Files you own (write nothing else)

`loom/src/plan_session/**`, `loom/src/pressure/**`, `loom/src/plan/inputs.rs`,
`loom/src/plan/schema/structural_checks.rs`, `loom/src/plan/schema/validation.rs`,
`loom/src/plan/schema/validation/preflight_stage.rs`,
`loom/src/plan/schema/validation/criterion_hazards.rs`,
`loom/src/plan/schema/validation/sandbox_rules.rs`,
`loom/src/plan/schema/tests/validation_tests.rs` (call-site arguments only),
`loom/src/commands/init/plan_setup.rs`, `loom/src/plan_check/checks.rs`,
`loom/src/completions/**`, `loom/src/fs/plan_review/**`, `loom/src/fs/plan_lifecycle/**`.

## Task

Replace every production spelling of the docs root in your territory with the resolved root.
Re-run the locate sweep first:
`rg -n '"doc[/"]|doc/(plans|loom|product)|join\("doc"\)|"doc"' <your dirs>`, skipping test
files, inline `#[cfg(test)]` modules and doc comments. Known sites (a starting point):

- `plan_session/guard/mod.rs` (`DOC` and the guard message, which must name
  `<root>/loom/knowledge`).
- `plan_session/sandbox/filesystem.rs`.
- `plan_session/sandbox/permissions.rs`: the absolute `Edit(//root/<docs>/product/**)` and
  `<docs>/plans/**` rules, the runtime enumeration of `<docs>/*`, the asks for
  `<docs>/loom/**`, the archive and locked-brief denies. The tests in
  `plan_session/sandbox/assert.rs` assert `Write(//p/doc/**)` for a `doc` tree and must keep
  passing unchanged.
- `plan_session/scope.rs` (`plain_doc_path` must require the resolved root prefix),
  `plan_session/scope/arm.rs`, `plan_session/scope_snapshot.rs`,
  `plan_session/transcript/content.rs`, `plan_session/bridge/team.rs`,
  `plan_session/attachments/resolve.rs`.
- `plan_session/bridge/start.rs` validates the `/loom-plan:pressure <root>/plans/...` opening
  line. w2 builds that line in `planning/guidance/opening.rs`; both must use the resolved root.
- **Planner sessions get `LOOM_DOCS_ROOT`.** `plan_session/launch/script.rs::claude_env` keeps
  an env allowlist (`LOOM_STAGE_ID`, `LOOM_SESSION_ID`, `LOOM_WORK_DIR`, `LOOM_PLAN_STATE`,
  `LOOM_PLAN_SESSION`), so the hooks in a planner session would otherwise never see the root.
  Set `LOOM_DOCS_ROOT` there to the root resolved with `docs_root_for` from the project root
  the launcher holds (read how it finds it). The stage wiring checks
  `plan_session/launch/script.rs` for the literal `LOOM_DOCS_ROOT`. Add a unit test.
- `pressure/paths.rs` (`starts_with_doc_plans` and the fallback `<docs>/plans/<arg>`).
- `completions/dynamic/plans.rs`, `fs/plan_review/mod.rs`,
  `fs/plan_lifecycle/commit.rs` (the live literal near the plan-archive path; the other `doc/`
  mentions there are comments).
- `plan/schema/structural_checks.rs`: `extract_brief_paths(text)` matches `doc/plans/briefs/`
  links. Give it a trailing `root: &DocsRoot`; its caller `plan/inputs.rs` resolves the root
  from the plan's repo (read how it finds it). The inline tests in `structural_checks.rs` pass
  `&DocsRoot::default()`.

## Plan lints (`loom plan verify`, `loom init`)

They run with the plan's repo root, so resolve the root there and fall back to
`DocsRoot::default()` only when there is no repo root. A resolver error at a lint falls back
to the default and adds one warning naming the error.

- `plan/schema/validation.rs::validate_structural_preflight(stages, repo_root: Option<&Path>)`
  resolves once and passes `&DocsRoot` to `preflight_stage::push_stage_warnings(stage, root,
  warnings)`, which passes it to `criterion_hazards::push_hazard_warnings(stage, root,
  warnings)`.
- `criterion_hazards::scan(command, in_wiring_test)` keeps its signature, its results and
  the `Hazard::PlanPath` variant, because `plan/schema/tests/criterion_hazard_tests.rs`,
  `negated_search_tests.rs` and `v2_lints/sandbox_capability.rs` call it. Add a root-aware
  entry (for example `scan_in(command, in_wiring_test, root)`) that `scan` calls with the
  default and `push_hazard_warnings` calls with the resolved root: `scan_word` flags
  `<root>/plans/`. The warning text names `<root>/plans/`.
- `sandbox_rules::check_sandbox_recommendations(metadata)` gains `repo_root: Option<&Path>`.
  `warn_knowledge_deny_write` tests the resolved `<root>/loom/knowledge` prefix and names it.
  Callers: `plan_check/checks.rs` (passes its `repo_root`), `commands/init/plan_setup.rs`
  (`Some(repo_root)`), and the test calls in `plan/schema/tests/validation_tests.rs` (pass
  `None`; change nothing else there).

## Rules

- Behaviour for a checkout whose only tree is `doc/` must not change. Never edit an existing
  test's assertions.
- Add focused unit tests for:
  - the session write rules under a `docs` root;
  - `plain_doc_path` refusing `doc/x.md` under a `docs` root;
  - the criterion-hazard lint firing on `docs/plans/` for a `docs` repo;
  - `claude_env` carrying `LOOM_DOCS_ROOT`.
- Run `cargo test --manifest-path loom/Cargo.toml --lib plan_session::`, `--lib pressure::`,
  `--lib plan::`, `--lib plan_check::`, `--lib fs::plan_lifecycle`, `--lib fs::plan_review`,
  `--lib completions::`, `--lib commands::init`. Never the full suite.
- Files stay under 400 lines and functions under 50; split rather than grow a ledger row.
- Report:
  - files changed;
  - sites left as `doc` and why;
  - literals found outside your territory.

  Record surprises with `loom memory note`.
