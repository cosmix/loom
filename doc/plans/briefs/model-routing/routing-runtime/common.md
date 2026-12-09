# routing-runtime: shared context

Read this before your own brief. Every unit of the stage builds against the names and values
pinned here. Paths are relative to the repository root. Line numbers were read at the plan's base
commit; locate by symbol (`loom map --find-all <symbol>`, `rg -n`) when a line has moved.

## Rules for every unit

- Touch only the files your brief lists as owned. A compile error in a file you do not own is
  another unit's work in progress: leave it and name it in your report.
- No git commands that write, no `.loom/` paths. The stage's main agent commits.
- No backwards compatibility: a removed key or function gets no alias and no migration.
- Rust edition is 2021. Format only your own files: `rustfmt --edition 2021 <owned files>`. Never
  `cargo fmt --all`.
- File limit 400 lines (test files exempt), function limit 50. Leave a 10% margin: formatting
  can lengthen a file.
- Literal braces inside `format!` are doubled. A CLI placeholder in a rustdoc comment goes in
  backticks.
- Writing style for comments, docs and README text: short declarative sentences, no "not X, but
  Y" contrasts, none of: robust, seamless, crucial, leverage, first-class, honestly.
- Report at the end: files changed, the command you ran and its result, anything unresolved.

## New `[models]` keys

Seven keys join the thirteen that exist. Each is an `Option<String>` field named exactly as the
key, in both tiers: `ModelsSection` (`loom/src/user_config/models.rs`) and `ModelsConfig`
(`loom/src/fs/work_dir/config_sections/models_config.rs`, which is `deny_unknown_fields`, so a
field missing there makes a project `[models]` section unreadable).

| Key | Values | Built-in default |
| --- | --- | --- |
| `models.adjudication_model` | `CLAUDE_MODELS` | `opus` |
| `models.adjudication_effort` | `ALLOWED_REASONING_EFFORTS` | `high` |
| `models.adjudication_edit_model` | `CLAUDE_MODELS` | `sonnet` |
| `models.adjudication_edit_effort` | `ALLOWED_REASONING_EFFORTS` | `medium` |
| `models.merge_model` | `CLAUDE_MODELS` | `sonnet` |
| `models.merge_effort` | `ALLOWED_REASONING_EFFORTS` | `medium` |
| `models.standard_code_reviewer_model` | `CLAUDE_MODELS` | the resolved `models.code_reviewer_model` |

`[adjudication] model` in `.loom/work/config.toml` is no longer read by anything.

## Changed built-in defaults

| Key | Old | New | Where the value lives |
| --- | --- | --- | --- |
| `models.standard_effort` | high | medium | `loom/src/models/stage/defaults.rs` |
| `models.knowledge_model` | opus | sonnet | same |
| `models.knowledge_distill_effort` | high | medium | same |
| `models.integration_verify_model` | opus | sonnet | same |
| `models.integration_verify_effort` | xhigh | high | same |
| `models.code_reviewer_effort` | high | medium | `DEFAULT_CODE_REVIEWER_EFFORT`, `loom/src/claude.rs` |
| `models.contract_writer_model` | opus | sonnet | `DEFAULT_CONTRACT_WRITER_MODEL`, `loom/src/claude.rs` |
| `models.contract_writer_effort` | high | medium | `DEFAULT_CONTRACT_WRITER_EFFORT`, `loom/src/claude.rs` |
| `pressure.claude_effort` | xhigh | high | `loom/src/claude.rs` (the pressure Claude effort constant) |
| `pressure.codex_effort` | xhigh | high | `DEFAULT_PRESSURE_CODEX_EFFORT`, `loom/src/codex.rs` |
| `plan.plan_authoring_effort` | high | medium | `loom/src/user_config/plan_authoring.rs` |
| `plan.overview_model` | sonnet | haiku | `DEFAULT_PLAN_OVERVIEW_MODEL`, `loom/src/user_config/plan.rs` |

Unchanged: every other default, including `models.standard_model` sonnet, `models.knowledge_effort`
medium, `models.knowledge_distill_model` sonnet, `models.code_reviewer_model` opus,
`models.code_reviewer_followup_model` sonnet, `pressure.claude_model` opus, `pressure.codex_model`
gpt-6.2-sol, `pressure.address_effort` high, `plan.overview_effort` high,
`CODEX_IMPLEMENTER_EFFORT` high.

## Pinned interface

```rust
// loom/src/models/dispute.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdjudicationSlot {
    General,
    AssertionEdit,
}

impl DisputeKind {
    /// `AssertionEdit` only for `Integrity` whose `evidence` is non-empty and whose every event
    /// has `kind == EventKind::AssertionEdit`. Everything else, an `Integrity` with empty
    /// evidence included, is `General`. Written with `matches!` or a wildcard arm, so a variant
    /// another plan adds (autonomous-recovery adds `Gate`) judges on `General`.
    pub fn adjudication_slot(&self) -> AdjudicationSlot;
}

// loom/src/fs/work_dir/config_sections/routing.rs (new), re-exported by name from
// loom/src/fs/work_dir/config_sections.rs next to resolve_contract_writer_model_effort.
// The frozen routing_contract_tests.rs is a child of config_sections and also calls the
// existing resolve_from and resolve_contract_writer_from and the #[cfg(test)]
// ModelsConfig::from_section_toml: K1 makes those pub(crate) and re-exports the two
// functions under #[cfg(test)].
pub fn resolve_merge_from(project: &ModelsConfig, user: &UserConfig, attempt: u32) -> (String, String);
pub fn resolve_merge_model_effort(work_dir: &Path, attempt: u32) -> (String, String);
pub fn resolve_adjudication_from(project: &ModelsConfig, user: &UserConfig, slot: AdjudicationSlot) -> (String, String);
pub fn resolve_adjudication_model_effort(work_dir: &Path, slot: AdjudicationSlot) -> (String, String);
pub fn resolve_first_round_reviewer_from(project: &ModelsConfig, user: &UserConfig, stage_type: Option<StageType>) -> (String, String);
pub fn resolve_first_round_reviewer_model_effort(work_dir: Option<&Path>, stage_type: Option<StageType>) -> anyhow::Result<(String, String)>;

// loom/src/models/session (types.rs, methods.rs)
// Both new fields: serde default, skipped when None. Session::new_adjudication(stage_id) keeps
// its signature. spawn_for sets the slot from the typed request it holds
// (job.request.kind.adjudication_slot()); prepare_session_launch_with sets launch_model to the
// model it launches an Adjudication session on; record_outcome reads launch_model back.
pub adjudication_slot: Option<AdjudicationSlot>,
pub launch_model: Option<String>,
pub fn with_adjudication_slot(self, slot: AdjudicationSlot) -> Self;

// loom/src/orchestrator/core/merge_handler/resolver_attempts.rs, re-exported pub(crate) from
// loom/src/orchestrator/core/mod.rs beside merge_resolver_attempts. ReservedAttempt and
// ReservedAttempt::keep become pub(crate).
pub(crate) fn reserve_merge_resolver_attempt(work_dir: &Path, stage_id: &str) -> anyhow::Result<ReservedAttempt>;

// loom/src/git/merge/index_conflict.rs (new), re-exported from loom/src/git/merge/mod.rs
// The knowledge root comes from the two merged revisions (exactly one <r>/loom/knowledge tree
// in each, the same <r> in both), never from docs_root_for or the checkout; topic bytes come
// from raw blobs (git cat-file), never checkout-index.
pub fn merge_tree_resolving_index(repo: &Path, target: &str, branch: &str) -> anyhow::Result<TreeMerge>;
```

Resolution rules (each key falls through on its own: project, then user, then built-in; the
project tier reads through `allowed_value`, as the existing accessors do):

- **Merge.** `attempt <= 1` returns the configured `merge_model` / `merge_effort`. `attempt >= 2`
  returns the higher of the configured model and `opus` in `CLAUDE_MODELS` order (haiku,
  sonnet, opus, fable; a configured `fable` stays `fable`) at the higher of the configured
  effort and `high` in `ALLOWED_REASONING_EFFORTS` order (low, medium, high, xhigh, max; a
  configured `xhigh` stays `xhigh`). `attempt` is `merge_resolver_attempts(work_dir, &stage.id)`,
  which reads `<work_dir>/merge-resolver-attempts/<stage id>.count`: the daemon reserves the
  attempt before the spawn (`resolver_spawn.rs:68-79`), so its first resolver reads 1; the
  daemonless launch (`spawn_merge_resolver`, `commands/stage/merge_resolver.rs`, reached from
  stage completion and `loom stage merge`) reserves through `reserve_merge_resolver_attempt`
  the same way, so a direct retry or a daemon takeover after a direct attempt reads 2. A
  failed launch drops its reservation and the count goes back. An unreadable counter reads 6
  and escalates.
- **Adjudication.** `General` returns `adjudication_model` / `adjudication_effort`;
  `AssertionEdit` returns `adjudication_edit_model` / `adjudication_edit_effort`. Each slot
  reads only its own pair: an unset `adjudication_edit_model` falls through to its own user
  tier and built-in, never to `adjudication_model`.
- **First-round reviewer.** For `Some(StageType::Standard)`: the model is
  `standard_code_reviewer_model` when the project tier or the user tier sets it (project first),
  else the model `resolve_code_reviewer_from` returns. For every other stage type and for `None`:
  what `resolve_code_reviewer_from` returns. The effort is always `code_reviewer_effort`. The
  follow-up reviewer path is unchanged. `loom config --list`, `--print` and the dashboard
  report the same value: `Workspace::value_of` / `shadows` (`user_config/workspace.rs:116`,
  `:125`, unit K1) return the inherited `models.code_reviewer_model` value and source for an
  unset `models.standard_code_reviewer_model`, and `has_key` stays false.
- The `work_dir` variants load both tiers the way their siblings do:
  `resolve_merge_model_effort` and `resolve_adjudication_model_effort` are lenient like
  `resolve_contract_writer_model_effort`; `resolve_first_round_reviewer_model_effort` is strict
  like `resolve_code_reviewer_model_effort` (a config parse error is an `Err`).

## Source-graph reachability

The stage's `reachable` checks walk only resolved source-graph edges. A callee imported with
`use` and called by bare name resolves, through a `pub use` re-export too; a call written as a
full path (`crate::fs::work_dir::config_sections::resolve_x(..)`) or as `super::f(..)` does not.
Every new call to a resolver or to `merge_tree_resolving_index` is a bare-name call through a
`use` import.

## Test code

`loom/tests/test_git_guard_contracts.rs` fails the suite when test code defines a local git
runner (`fn git`, `git_ok`, `git_out` and the like) or sets `user.email`. Temporary
repositories come from `crate::git::merge::test_support`.

## Frozen files

The contract session freezes these before implementation starts. Read them, never edit them:
`loom/src/fs/work_dir/config_sections/routing_contract_tests.rs`,
`loom/src/git/merge/index_conflict_contract_tests.rs`,
`loom/src/orchestrator/terminal/launch/prepare/launch_slots_contract_tests.rs`. The `mod`
lines that declare them are yours to extend.
