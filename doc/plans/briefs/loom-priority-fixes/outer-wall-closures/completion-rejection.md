# Brief: completion-rejection

Stage `outer-wall-closures`, plan `PLAN-loom-priority-fixes` (Bug #5; rule 12 enforced at completion). You are a Codex worker (astra, algorithmically hard). A completion gate on two paths: a wrong rule here either lets a standard stage write knowledge or fails a knowledge stage. Start after row `web-grammar` returned.

## Rules you must follow (you cannot open CLAUDE.md or any skill)

- Do not run `git` in any form, do not run `loom`, do not touch `.loom/`. Finish inside 1500 seconds.
- Touch only the files under "Files you own". Production files stay under 400 lines, every function under 50 lines. No placeholder, stub or `todo!()`. Every `pub` item gets a `///` doc comment; no broken intra-doc link (docs build with `-D warnings`). Comment only non-obvious constraints. No emoji. Never mention an AI system in code or comments. Never write `doc/loom/knowledge` as a literal: the docs root is configurable and the directory comes from `knowledge_dir(repo)`.
- Run no test that builds git fixtures. Compile with the commands under "Check commands".

## Files you own (write)

- `loom/src/verify/completion/knowledge.rs` (its inline `#[cfg(test)]` module must keep compiling after the signature change: add the new argument to its calls; run nothing)
- `loom/src/verify/completion/knowledge_scope.rs` (new)
- `loom/src/verify/completion/mod.rs` (385 lines: change only the call site and add `mod knowledge_scope;`; keep every other line, including a `#[cfg(test)] mod knowledge_contract_tests;` scaffold line if the contract session added one)
- `loom/src/verify/completion/static_gates.rs`

## Read-only

Everything else. Frozen contract `loom/src/verify/completion/knowledge_contract_tests.rs` (never edit it; it drives `run_checks_with` and `run_gates`). `loom/src/host_verify/child_complete.rs`: its `run_completion_checks` calls `run_checks_with`, so the daemon-run child reaches the same check; its `check_session` branch at the top of `run_after_acceptance` serves knowledge stages only (line 160) and keeps its own validation. No edit there.

## Behaviour

Today `knowledge::check(worktree, target)` (called as `sink("knowledge", knowledge::check(root, &base_branch))` in `mod.rs::run_checks_with` and `sink("knowledge", knowledge::check(root, base))` in `static_gates.rs::run_gates`) only validates structure when the stage's diff touches the knowledge directory.

1. New signature `pub(super) fn check(worktree: &Path, target: &str, stage: &Stage) -> Result<()>`. Update both call sites (`checks.stage` in `mod.rs`, `stage` in `static_gates.rs`; the latter's local `stage` is already `checks.stage`) and the inline tests in `knowledge.rs`.
2. After computing `paths` and the knowledge directory, when `stage.stage_type` is `Standard` or `IntegrationVerify` and any path equals the directory or starts with `<dir>/`, return `Err(knowledge_scope::knowledge_scope_refusal(stage, target, &knowledge_paths))` before any structural validation. `Knowledge` and `KnowledgeDistill` stages keep today's path (structure validation). The decision keys on the stage type only: never on the stage's declared `files:` (a plan cannot opt a standard stage into knowledge writes) and never on the path spelling alone (a configured docs root such as `docs` must be covered).
3. `knowledge_scope.rs`: `pub(super) fn knowledge_scope_refusal(stage: &Stage, target: &str, paths: &[String]) -> anyhow::Error`. Spell the stage type with a `match` (`StageType` has no `Display`): `standard` or `integration-verify`. One plain-text error; list at most 8 paths, then `and N more`. Text (fill the placeholders; `<target>` is the `target` argument; `<paths>` the listed paths joined by `, `):

```text
stage '<id>' is a <standard|integration-verify> stage, and only knowledge and knowledge-distill stages write knowledge (project rule 12). Its branch changes knowledge file(s): <paths>. This session's sandbox cannot write that directory, so the change came from a worker outside the sandbox (a native Codex worker) or from before the rule. Have such a worker revert it (`git checkout <target> -- <path>`, or `git rm` for an added file) and commit, then run `loom stage complete <id>` again; if none can, run `loom stage block <id> "knowledge files changed outside the sandbox: <paths>"`. Record what you found as a memory instead: `loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>"`; knowledge-distill applies it. This check is not a criterion, so `loom stage dispute-criteria` does not apply. If the plan needs this stage to write knowledge, the stage is mis-typed: block it and a person amends the plan.
```

   The text must name the stage id and every listed path, and must not tell the session to run `git checkout` or `git rm` itself.
4. Wiring: `knowledge::check` stays reachable from `run_checks_with` and `run_gates`; `run_checks_with` stays reachable from `host_verify/child_complete.rs::run_completion_checks`. Confirm by reading the call sites (`rg -n 'run_checks_with|run_gates' loom/src`) that no completion path skips the check; `run_checks_with` skips it when `checks.worktree_root` is `None`: leave that and name the callers that pass `None` in your report.

## Patterns

- `verify/completion/knowledge.rs` `no_session_recovery` for message style (named recovery commands in one error). Do not copy its lack of stage context.

## Traps

- `knowledge.rs` is 232 lines with inline tests: new logic lives in `knowledge_scope.rs`.
- The check also runs for a merge resolver's committed merge: a resolver's diff against the target holds no knowledge change unless it regenerated `INDEX.md` with different bytes; add no `INDEX.md` exemption (the stage type is the rule).
- Doctrine surfaces that restate "every stage may write knowledge" belong to row `doctrine`; do not edit them.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --all-targets
rustfmt --edition 2021 loom/src/verify/completion/knowledge.rs loom/src/verify/completion/knowledge_scope.rs loom/src/verify/completion/mod.rs loom/src/verify/completion/static_gates.rs
```

An `--all-targets` error that names only `loom/tests/knowledge_grant_contracts.rs` is expected until rows `knowledge-access` and `knowledge-emitters` land; ignore it. Format only your own files; never `cargo fmt --all`.

## Report

Files changed; check results; the callers that pass `worktree_root: None`; surprises; anything unresolved. Under 200 words.
