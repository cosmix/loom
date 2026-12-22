# Typed Config Values: Process and Verification Gotchas

> Dev
> itself — verification-brief authorship, local dev-server checks, and plan-file formatting.

## A Verification Brief's Negative Expectation Must Trace to the Plan, Not an Assumption

**What happened:** An integration-verify functional-verifier brief demanded that a fixture with `update.check` set to the string `"true"` fail `configResponseSchema.parse`, and reported a failure when it did not. The plan worker brief specified `configValueSchema` as a kind-agnostic `z.union`, which accepts that fixture by design. The former source pointer to the removed worker brief is historical evidence, not an existing repository path.

**Why:** The verification brief assumed that a typed value must also be checked against the configuration key kind.

**Prevention:** Before writing a negative expectation, verify that the plan or worker brief requires that behavior. An assumption about what typed should mean does not establish the contract.

**Fix:** Align the negative expectation with the declared schema contract and remove the obsolete source pointer from this historical entry.

## A Backgrounded Dev Server Is Invisible to the Next Bash Call

**What happened:** `loom status --web &` started in one Bash tool call could not be reached from a
later Bash call in the same session — `ps`/`curl` in the follow-up call saw nothing, and `curl` got
connection refused.

**Why:** each Bash tool invocation gets its own sandboxed process namespace; a background process
started in one call does not survive into the next.

**Prevention:** start the server, wait for its port, `curl` it, and kill it — all inside ONE Bash
command.

## The Pre-Commit Markdownlint Fixer Rewrites Plan Prose That Wraps to Start With `+`

**What happened:** a plan-prose line that happened to wrap so its continuation began with `+` was
silently rewritten into a Markdown list item (with a blank line inserted) by the pre-commit
markdownlint fixer, leaving an unstaged edit to the plan file after every commit.

**Prevention:** never wrap prose so a line begins with `+`. After committing a plan file, check
`git status` for an unstaged fixer edit and revert it if the rewrite was not intended.

## Config tiers inherit per key; a section that wins whole is a defect

**What happened:** The settings dialog showed `native` on the project lane of `terminal.backend` while the user tier set `tmux` and the project config had no `[terminal]` section. The proposed fix made the section-absent case fall through to the user tier but kept a present-but-keyless `[terminal]`/`[context]` section deriving the built-in, preserving the documented section-level shadowing.
**Why:** `conventions/model-and-effort-config.md#key-level-vs-section-level-fallback` and the doc comments of `user_config/workspace.rs` (the resolver: `resolve`, `backs`) described section-level shadowing as deliberate; the proposal took that as a constraint instead of checking it against the precedence the operator expects.
**Prevention:** Every config key resolves per key, project -> user -> built-in: a tier that does not set a key resolves to, and displays, the next tier down, whether or not its section exists. A rule that derives built-ins for a key a present section omits is a defect to raise with the operator, not a design to preserve.
**Fix:** Operator decision 2026-09-13: `[terminal]` and `[context]` move to key-level fallthrough in the runtime resolvers (`fs/work_dir/config_sections.rs`) and in `/api/config` (`user_config/workspace.rs`, `commands/status/web/config_api/entries.rs`).

## `as const satisfies` Narrows an Optional Field Away and Fails tsc (2026-10-15)

**What happened:** web-insights typed `MIX` in `web/src/components/token-flow-panel.tsx::PALETTE` as `as const satisfies ReadonlyArray<{hint?: string}>`. Destructuring `hint` from the narrowed union failed `tsc` with TS2339.

**Why:** the worker skipped the typecheck under the subagent rule of one narrow check.

**Prevention:** a const array whose optional field sits on only some entries takes an explicit type annotation, not `as const satisfies`. Run the typecheck before reporting a TSX unit done.

**Fix:** `MIX` is annotated.

## `rustfmt` Reformats More Than the File It Was Given

**What happened:** Formatting `mod.rs` during parallel resolver work also visited child modules being edited by other workers. Earlier runs on module roots likewise reflowed their out-of-line tests.

**Why:** `rustfmt` follows out-of-line `mod` declarations by default, including in the correct Rust edition.

**Prevention:** For scoped formatting use `rustfmt --edition 2021 --config skip_children=true` on the assigned files; coordinate whole-tree formatting after concurrent edits settle.

**Fix:** Preserve the concurrent edits and review any incidental formatting in the affected descendants.

## Filtering `loom check` Output Hid the Relay Line

**What happened:** the orchestrator piped `loom check` through `rg -v` to trim its boilerplate. The filter removed the `LOOM_RELAY_V1` line, and the next status poll said `refused`: the request never reached the daemon.

**Why:** the relay hook recognises a request only from that stdout line.

**Prevention:** never filter or redirect a `loom` command's stdout (CLAUDE.md rule 14); read a long result from the command's own log.

## A Reviewer With Read, Glob and Grep Cannot Read the Scratch Directory

**What happened:** the worktree file guard blocks the Read tool on `$LOOM_SCRATCH_DIR` (`/run/user/<uid>/loom/scratch/<session>`), so a read-only reviewer could not read a diff saved there; all three integration-verify reviewers fell back to reading the files.

**Why:** the guard confines file tools to the worktree, and the scratch directory lies outside it. The orchestrator's own Read of a harness tool-result or temp file is blocked the same way.

**Prevention:** quote `file:line` ranges in reviewer briefs, or print a scratch log through Bash; do not save a diff for a file-tool-only agent to read.

## A Bare Formatter Run Touched Unrelated Files, and the Format Criterion Failed at Base (2026-11-08)

**What happened:** a stage ran bare `oxfmt` in `web/` and reformatted five files it never touched (`model-color.ts`, `model-color.test.ts`, `pressure-timeline.tsx`, `codex-status.test.tsx`, `markdown/fixtures/hostile.md`). The contract writer had already filed a freeze dispute because `cd web && node_modules/.bin/oxfmt --check` failed at the stage base on those same files. The reformat never reached the merge, so integration-verify met the same failure and needed a `chore(web)` formatting commit.

**Why:** the web tree was not formatted at the plan's base, and the signal said to run the formatter over the whole tree.

**Prevention:** pass explicit file paths to `oxfmt`, then check `git status`. A tree-wide format criterion that fails at base is the plan author's to fix before the plan runs; the stage disputes it rather than reformatting files it does not own.

## Replacing a Codex Model Id in `CODEX_MODELS` Broke Every Config That Named the Old Id

**What happened:** `CODEX_MODELS` moved astra from `gpt-6.2-astra` to `gpt-6.3-astra` by replacing the entry. A user config with `pressure.codex_model = "gpt-6.2-astra"` then failed to parse. `loom config` exited with `"gpt-6.2-astra" is not one of the expected values`, `loom subagents start --model gpt-6.2-astra` was refused, and every other command silently ran on built-in defaults, ignoring the whole user config.

**Why:** two defects met. Every entry point validated a codex model id by exact membership in `CODEX_MODELS`; the in-family fallback (`codex_model_candidates`) runs only for listed ids, after validation, and only in `loom pressure`, so it never saw the old id. And the user config was parsed all-or-nothing: one invalid key failed `parse_document`, which `UserConfig::load` turned into an empty config without a message. The bump changed 21 files that name the id and none that read a stored one.

**Prevention:** a value set that stored configs name is a compatibility surface. Before removing or replacing an entry in such a set, load a config that still names the old entry and confirm what the operator sees. A reader that falls back to defaults says so: a fallback nobody is told about hides the failure from the person who can fix it.

**Fix:** `resolve_codex_model` reads an older id of a listed family as the family's newest listed member at every entry point ([Superseded Codex Model Ids](../conventions/model-and-effort-config.md#superseded-codex-model-ids)), and the user tier drops only the invalid key and reports it ([An Invalid User Config Value Drops Only Its Key](../conventions/model-and-effort-config.md#an-invalid-user-config-value-drops-only-its-key)).

## Numeric key count in the dashboard payload

**What happened** Adding ceilings.max_parallel left the web API test expecting five numeric entries.

**Why** The test counts entries by type without naming the keys.

**Prevention** Check the typed_values tests as well as the JSON fixture when adding a config key.

**Fix** Count all six numeric entries in a_number_key_ships_a_json_number.
