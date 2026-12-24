# integration-verify: checks beyond the suite

Read `common.md` and the briefs of this directory first.

**Functional proof**, each on the merged tree, with the worktree's own binary where one is run:

1. Overview: a generated stage signal in a scratch project whose `config.toml` has a `[plan]` table contains `## Plan Overview` and the plan's own sentence.
2. Origins: `loom map --impact dispatch` on a graph of this tree lists `main` through a bound edge. If the session cannot build a graph, name the test that proves it instead.
3. Merge hold: the overlap block reads as manual in the status JSON, and the web schema parses that JSON.
4. Disputes: two owner stages failing print one combined command, and `loom stage dispute-criteria --help` shows `--criterion`.
5. API key: in a scratch home with no login, and an invented `ANTHROPIC_API_KEY` as the only credential, `loom run` passes its login check, the planner is not read-only for want of a login, and a generated stage wrapper, planner script and capsule hold no copy of the value. Never use a real key.
6. Bootstrap: `loom knowledge bootstrap --dry-run` either prints the capsule and no secret value, or refuses with the message of `bootstrap-confine.md` because this session's sandbox cannot supply one. Say which.

**Review**, on a still tree, three parallel `loom-code-reviewer` subagents, unscoped:

1. Security: `sign-in-core`, `sign-in-spawns`, `sign-in-sessions`, `sign-in-settings`, `operator-capsule`, `bootstrap-confine`, `submodule-deny`, `quota-login`. Every grant, every environment variable, no token in any output, no unconfined fallback. List every process that starts after `main` and say whether it can see the key; only `claude` may.
2. Correctness under concurrency and replay: `quota-locks`, `returned-input`, `merge-notice`, `owners-verdict`, `owners-admission`.
3. Architecture and wiring: `package-paths`, `module-binding`, `origin-check`, `scoped-review`, `swift-totals`; messages and examples hold for a project in any language.

One logic prober runs beside them on `quota-locks`, `returned-input` and `owners-verdict`, with the INVARIANTS lines of the plan.

**Expected integrity events:** the two tests that pinned a defect and were replaced (the retired-lock test in `quota/shared_tests.rs`, the malformed-scope test in `review_harvest_scope_tests.rs`), the helper edit in `returned_contract_tests.rs`, and the wrapper test that asserted the API key never reaches a session.
