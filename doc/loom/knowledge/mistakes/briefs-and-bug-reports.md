# Briefs And Bug Reports
>

## A Bug Report From a Loom Stage Is About Loom the Product, Not About a Project on This Machine (2026-09-18)

**What happened:** the user relayed a `knowledge-distill` stage's report of a relay-ticket deadlock. The investigation searched `~/.claude/projects` for the error string and started reading transcripts belonging to another project's worktree. The user stopped it: the reporting instances ran in other projects that use loom as a product, and those projects are out of reach.
**Why:** the report was treated as a local incident to reconstruct from logs, when it was a defect report against loom's source.
**Prevention:** a report quoted from a stage session is a symptom description. Diagnose it from loom's own source, tests, and knowledge in this repo; never go looking for the reporter's transcripts, worktrees, or state, and never read another project's directory under `~/.claude/projects`. Ask the user for more detail from the report if the source leaves it ambiguous.
**Fix:** drop anything learned from the other project's files and reason from the code path the quoted error names.

## A Brief That Invents a New Guard Flag Can Widen an Existing One (2026-09-18)

**What happened:** the brief for the relay hook's new `memory` fast-path arm told the worker to add a `NOTIFY` flag (relay line OR persisted-output marker) and gate every diagnostic on it. The worker did, moving `say()` off `HAS_LINE`. `say()` had been on `HAS_LINE` alone on purpose ("a large output that was merely persisted to a file is too common to comment on"), so any large Bash output could now emit relay diagnostics. Caught in the orchestrator's diff review; reverted in a fix pass.
**Why:** the brief specified a mechanism without first checking whether the existing guard already gave the required silence. It did: a payload admitted only by the new arm has `HAS_LINE=0`.
**Prevention:** before a brief introduces a new condition variable next to an existing one, state in the brief what the existing one already covers and why it is insufficient. If that sentence cannot be written, the new variable is not needed. A worker's "I changed behaviour X, flagging in case" note is a review item, never a footnote.

## A Lint That Newly Rejects a Command Shape Needs a Fixture Sweep Before the Brief (2026-09-19)

**What happened:** the fix brief for the masked-exit lint said to flag a final statement that is exactly
`true`, `:` or `exit 0` even with nothing before it. 39 tests (`plan::tests::amendment*`, the e2e
`criteria_validation` suite, the integration `plan_verify` suite) use a lone `true` as a placeholder
criterion or wiring test and failed validation. The worker's one allowed check (`--lib plan::schema`) could
not see them.
**Why:** the brief was written from the lint's design, not from the shapes the repository's own fixtures use.
**Prevention:** before a brief makes a validator reject a shape it accepted, `rg` the fixtures for that exact
shape (`rg -n '"true"' loom/src loom/tests`) and put the count in the brief. A lone no-op is a masked exit only
when a real command precedes it.
**Fix:** `masks_exit_status` requires an earlier non-empty statement for the bare forms (see
[plan-lifecycle-and-fields](../architecture/plan-lifecycle-and-fields.md)).

## Adding a Struct Field: Search src AND tests, and Gate With `--all-targets` (2026-09-19)

**What happened:** a brief scoped the `StageDefinition` literal sites with `rg -l 'StageDefinition {' loom/src`
and missed five literals under `loom/tests/` (`integration/helpers.rs::build_test_graph`, `e2e/criteria_validation/mod.rs::create_valid_stage`,
`e2e/daemon_config/mod.rs::create_stage_def`, `e2e/daemon_config/tests.rs`). The worker's `--lib` build passed; `--all-targets`
failed.
**Prevention:** when adding a field to a struct built by exhaustive literals, search the whole `loom/` crate,
not `loom/src`, and do not trust a worker's lib-only check: the orchestrator gates with `--all-targets`.

## Narrowing a Lint Must Name the True Positives That Still Fire (2026-09-19)

**What happened:** to kill a false positive the review-fix brief told a worker to restrict `HomeFromExpansion`
to the command's prefix words and "not widen scope". The worker dropped detection of `export HOME=$x` (and
deleted its test assertion) because `command_start` never classifies `export` arguments as prefix.
**Prevention:** a brief that narrows a lint lists the true positives that must keep firing (`export`,
`declare`, `local`, `readonly`, `typeset` arguments, an `env` prefix) and forbids removing an existing
assertion.

## The Maintainability Baseline Is a Ratchet: a Brief Must Say So (2026-09-19)

**What happened:** three separate workers broke it. Worker K2 raised `loom/maintainability-baseline.txt`
entries (`cache.rs` 529 to 530, `generate_knowledge_distill_stable_prefix` 79 to 80) to fit a one-line
addition and pushed `memory/handlers/tests.rs` to 424 lines. A sonnet worker told to offset baseline growth
deleted blank `///` doc separators (clippy `doc_lazy_continuation` in `models/stage/types.rs`) and split
`let now` into two `Utc::now()` calls in `models/stage/defaults.rs`, so `created_at != updated_at`.
**Why:** the briefs did not say the baseline may only shrink, and "offset the growth" reads as permission to
squeeze lines.
**Prevention:** every brief that touches an oversized function or a test file near 400 lines states that
`maintainability-baseline.txt` may never be raised and that new tests go in a sibling `tests_*.rs`. A
baseline-offset brief forbids deleting doc separators, merging statements that change behaviour and joining
lines; it requires a real extraction (move a cohesive block to a sibling module) and lowering the entry.
**Fix:** K2's work was re-delegated to refactor net-zero and split its tests.
**Known residue:** `Stage::default` (`models/stage/defaults.rs`) is the single exhaustive `Stage` literal and
sat exactly at its baseline (70), so every new `Stage` field grows it by a line with no in-function reduction
available. The plan-verification stage raised its entry to 71 by an explicit, recorded decision. Any stage
that adds a `Stage` field needs either that decision or a field-grouping refactor planned in advance.
**Recurred (2026-09-26, outside a stage):** a doctrine brief asked for a changed exit-5 message in `subagents/wait/identity.rs` (396 lines) without naming the 400-line limit; the worker added a 10-line helper and the file failed `tests/maintainability.rs` at 406. The orchestrator replaced the helper with a message-suffix const. Every brief that edits a file within 20 lines of 400 names its current length and the limit.
**Recurred (2026-09-30, outside a stage):** five bug-fix briefs named the 400/50 limits but not the ratchet. The workers grew six baselined entries by 1-7 lines (`#[serial]` attributes in `repair/tests.rs`, a longer `try_approve_review` doc, one line each in `DaemonServer::start` and `start_stage`). Before writing a brief, grep `loom/maintainability-baseline.txt` for every file the brief lets the worker touch, and list the matches with their current values.

**Recurred (2026-10-22, integration-verify):** a brief told a haiku worker to add a second negative case inside the existing test `go_generic_words_do_not_qualify_golang_on_a_rust_prompt`; the function grew to 53 lines and `tests/maintainability.rs` (`repository_maintainability_debt_does_not_grow_or_go_stale`, 50-line function cap) failed the next gate, because the brief named the edit site but not the cap and the worker's targeted check does not run that test. A brief that adds to an existing function states the 50-line cap and asks for a new `#[test]` when the addition is a separate case.

## Read the Criterion Direction From the Plan, Not From the Signal (2026-09-19)

**What happened:** spawn prompts told two workers that the plan-writer `rg -qF '## '` and agents
`tools:.*Task` criteria must MATCH; the plan sets `exit_code: 1` for both (they must be ABSENT).
**Why:** the signal's Acceptance Criteria list renders only `criterion.command()`
(`orchestrator/signals/format/sections.rs::format_dynamic_section`), so a criterion that must fail reads as a positive check.
**Prevention:** read the stage's YAML `acceptance` (with `exit_code`) in the plan before briefing; never infer
the direction from the signal's bare command list. The rendering gap is recorded in
[code-quality-and-hook-debt](../concerns/code-quality-and-hook-debt.md).

## `loom-code-reviewer` Is Read-Only, So the Orchestrator Runs the Gate for It (2026-09-19)

**What happened:** an integration-verify stage spawned reviewers by agent type. `loom-code-reviewer` has only
`Read`, `Glob` and `Grep`: no Bash, no `Skill`, no git. It could not run the canonical gate, load
`loom-security-audit`, or read a diff itself.
**Prevention:** the orchestrator runs the gate, writes each reviewer's diff to the session scratchpad, and names
the skill's `SKILL.md` path so the reviewer can `Read` it. Do not brief a reviewer with commands it cannot run.

## A Design Summary Offered for Agreement Separates Agreed From Proposed

A design summary the operator is asked to approve lists what the operator agreed, and apart from
it, what the agent proposes, each proposal labelled open. A source document's recommendations,
such as a report's implications list, stay proposals until the operator accepts them. When the
operator names a mechanism, the design works within it and never substitutes another. The
operator's wording is kept exactly: a summary that paraphrases a decision can change it.

## Brief Markdown Must Survive the Pre-Commit markdownlint Fix

The pre-commit hook runs markdownlint with automatic fixes on every staged markdown file and re-stages the result. Two constructs come out damaged: a `##` heading wrapped onto a second line (the fix inserts a blank line, leaving the second half as a stray paragraph), and backslash-escaped backticks inside an inline code span (Markdown has no such escape, so the span boundaries shift and the fix deletes the spaces between later spans). Keep every heading on one line, write a code span that contains backticks with double-backtick delimiters, and escape `|` as `\|` inside table cells. Run `bunx markdownlint-cli2 <files>` before committing briefs and read what it would change.

## A Hook Diagnosis Read From the Enforce Path Alone Missed the Early Exit

**What happened:** Asked whether loom blocks the official Codex plugin outside a stage, the orchestrator read `enforce_forwarder` (codex-forward-guard.sh::enforce_forwarder) and a test pinning an outside-stage block, told the user the plugin was blocked, and briefed an opus subagent with a settled decision to add a stage gate. `block_forwarder` already calls `require_stage_evidence`, which exits 0 without stage evidence, so the plugin was never blocked in an ordinary session; the pinned test supplies partial stage evidence. The subagent saw `require_stage_evidence` and implemented the brief anyway, treating the settled decision as binding over the code.
**Why:** The diagnosis traced from the blocking call backwards and never read the function every block passes through; `loom knowledge context` was not queried for the hook, and `architecture/codex-plugin.md` documents the gate. The brief framed a wrong premise as settled, which discouraged the subagent from pushing back.
**Prevention:** Before stating that a hook blocks something, trace from the hook's entry to the block, reading every early exit on the way (the block helper's own body included), and pull `loom knowledge context --query "<hook> <behaviour>"`. A brief built on a hook diagnosis quotes the traced path. A subagent whose tree contradicts its brief's stated problem reports that before editing.
**Fix:** The subagent was redirected, reverted every edit, and ran each registered hook with a no-stage payload: none blocks, rewrites, or records a `codex:codex-rescue` call.

## A Stage Bug Report's Suspected Cause Is a Lead, Not a Diagnosis

**What happened:** the stage's bug report (BUGS-map-api-freshness-session.md, removed once its entries were fixed) blamed a stuck integrity dispute on the dispute apply path or a lost update. The session started planning fixes from those suspicions, and the user stopped it: validate first. The orchestrator log and shell history showed a different chain. `loom update` had replaced the binary under the running daemon, so the adjudicator spawn failed. The stage was escalated to NeedsHumanReview with its disputing worker still alive. An operator `--approve` then re-queued the stage, and adoption re-attached the idle worker.

**Why:** a stage session writes its report from inside a sandbox. It cannot see `orchestrator.log` timing, operator commands, or daemon restarts, so its suspected causes are guesses about code it never traced.

**Prevention:** before fixing anything from a stage bug report, confirm each entry against the tree and `.loom/work/orchestrator.log` (grep the stage id around the reported timestamps). Record a verdict and root cause (file:line) per entry. Only then decide scope with the user.

**Fix:** the entries were validated one by one, and their fixes were scoped from the confirmed causes.

## Described an In-Flight Edit as Installed Behavior

**What happened:** while a delegated engineer was fixing how `loom stage retry --context` reaches the retried session, the main agent read `commands/stage/recover.rs` from the working tree, found `with_operator_answer`, and told the operator that loom already delivers the `--context` text verbatim. That function was the engineer's uncommitted change. The installed binary only marked the retry as a manual recovery and dropped the text, so two operator answers were lost and the stage blocked twice more.

**Why:** the working tree was not the code the operator runs; a subagent was editing it at the time.

**Prevention:** before telling an operator how loom behaves today, read the code at `HEAD` (`git show HEAD:<path>`) or test the installed `loom`, never the working tree while a subagent writes to it.

**Fix:** the operator was told the text had been dropped and given the commands that work with the installed binary.

## A Bug Report's Proposed Remedies Were Adopted Without Checking Them Against the Tree

**What happened:** an incident write-up proposed a new `loom stage contracts run` command and told the contract writer to set `cwd` on its contracts. Both went into a scope proposal unchecked. The freeze already runs and prints every contract's command, and the contract writer cannot edit plan metadata.

**Why:** the write-up's remedies were read as requirements, not as hypotheses about a failure chain.

**Prevention:** for each remedy in a bug report, find the code that already serves it and the actor who would carry it out before adopting it. Keep only remedies that close a gap the tree has.

**Fix:** the scope was rebuilt from the failure chain: run-dir resolution, freeze acceptance of unreadable reds, plan verify, dispute granularity, stale `contracts show`.

## Match each audit claim to its cited symbol

**What happened:** The audit draft attached the settings response replacement claim to settings-model.ts, which actually defines pending-key helpers; replaceEntry lives in settings-dialog.tsx.

**Why:** Adjacent source citations were transposed while condensing reviewer notes.

**Prevention:** Validate the symbol-to-claim association as well as file existence and line bounds before finalizing an audit.

**Fix:** Cite settings-model.ts for statusKey and settings-dialog.tsx for replaceEntry; keep the independently confirmed UI race finding.

## Loom's Own Repo Tooling Leaked Into a Generic Skill (2026-10-21)

**What happened:** while fixing a stage that blocked on this repository's markdownlint criterion, a worker brief used `web/node_modules/.bin/markdownlint-cli2` as the example, and the worker put that path into `skills/loom-plan-writer/references/sandbox.md`. That skill is read by plans for every project loom runs, and most of those projects have no markdownlint, no `web/` and no `.markdownlint.json`.

**Why:** the brief mixed two scopes, loom's own repository (a project loom runs on) and loom the product (doctrine for all projects), and gave a repo-specific tool as a generic example.

**Prevention:** loom's doctrine, skills, signals, lints and defaults never name a tool, path or config that only some projects have. Before a brief touches a generic surface, check every example against an unrelated project. Repo-specific hygiene such as markdownlint stays in this repository's hooks and in plans that run on loom itself.

**Fix:** the example became `node_modules/.bin/<tool>` / `.venv/bin/<tool>`, and the skill now says a lint or format check is a criterion only when the target project already runs it with its own config.

## Briefs for Workers That Cannot Compile Must Pin Import Roots, Placement and Error Cases

**What happened:** across the usage-evidence plan four workers wrote code they could not compile
or lint (the verify guard blocks both; codex units landed last), and each broke on something the
brief left open: a `#[path]` child test module (`comparison_rules_tests.rs`) imported `super::`
for the parent's items; integer literal types were left ambiguous; a review-fix worker appended
`#[cfg(test)] mod tests` above an existing private fn in `comparison.rs`, failing clippy
`items_after_test_module` under `-D warnings`; a payload decoder bailed on a missing
`tool_response` although the converted hook test `absent_tool_result_writes_nothing` expects
`Ok` with nothing written, because the brief listed the missing result among the decode errors; a
fix worker ran `git status --short` once to see what `cargo fmt` touched, against the preamble.

**Why:** a parallel fan-out compiles nothing until every piece lands, and a brief that omits a
rule leaves a blind worker to guess it.

**Prevention:** a brief that declares a `#[path]` child test module states the import root; a
brief that adds an inline test module says "at the end of the file"; error cases come from the
existing tests, not from a list of what "should" fail (an absent result decodes to `None`, and
the caller already returns `Ok`); route one integration-fix worker after a parallel wave; tell fix
workers the orchestrator reports tree state and that `cargo fmt` over the crate may reformat a
sibling's files.

## Scope `git diff --check` to Changed Paths

**What happened:** a verification command ran `git diff --check` without paths and triggered the repository hook warning.
**Why:** the check was combined with other review commands instead of using the required path-scoped form.
**Prevention:** run `git diff --stat` first, then invoke `git diff --check -- <changed paths>`.
**Fix:** use the path-scoped check for every documentation edit.

## A Brief's Test Filter Must Name the Test It Runs (2026-10-22)

**What happened:** an integration-verify brief gave a worker the `cargo test` filter `go_word`, which matches only `every_removed_go_word_*`; the test it meant, `go_generic_words_do_not_qualify_golang_on_a_rust_prompt` in `loom/tests/integration/hooks_skill_trigger_evidence.rs`, needs the filter `rust_prompt`. The same test already passed without the planned trigger change, because `skills/loom-golang/SKILL.md` triggers were Go-qualified at the stage base.

**Why:** the filter was typed from memory, and a filter that matches a different test still exits 0.

**Prevention:** a brief quotes the full test name or checks the filter with `cargo test <filter> -- --list` first; a green run that never named the target test proves nothing. Before briefing a fix, confirm the failing behavior exists at the base.

## A Brief Paraphrased a Validation Regex, and Fix Briefs Named One Scenario (2026-10-28)

**What happened:** (1) `PageKey::parse` in the concept-data stage rejected `.` and had no 128-character cap against the stage's `^[A-Za-z0-9._-]{1,128}$` rule, because the worker brief paraphrased the rule. (2) The concept-web integration-verify review loop took three fix rounds; each re-review of a fix surfaced a neighbouring edge case (focus identity across two citers, cross-key response ordering, pages the delta did not list).

**Why:** a paraphrase of a pattern drops its character class and bounds; a fix brief that names only the filed scenario leaves its siblings to the next review round.

**Prevention:** quote every validation regex and limit verbatim in the brief, and list the neighbouring cases beside the filed scenario when a fix touches focus identity or delta naming.

**Fix:** the orchestrator corrected `parse`, and the later fix briefs carried the neighbouring cases.

## Planner takeover current-plan correction

**What happened**: The takeover request mentioned finishing plan 07; the user clarified that plan 08 is running.

**Why**: The request included an older plan reference alongside the latest verified state.

**Prevention**: Treat the explicit correction and live Loom status as the current execution position.

**Fix**: Continue plan 08, then plans 09–11 sequentially.

## Planner takeover stopped before investigating recovery

**What happened**: I reported plan 08 blocked after checking CLI help instead of investigating how to unblock it.

**Why**: I treated missing installed amendment support as the end of the task.

**Prevention**: Trace the verification and amendment implementation and prepare a supported fix before handing a blocker back.

**Fix**: Investigate and implement a verified recovery while preserving the prohibition on forced completion and leaving installation to the user.

## Recover an unsupported predecessor check without changing Loom

**What happened**: I proposed updating Loom to recover plan 08 instead of using the operator decision and retry context.

**Why**: I conflated the predecessor static reachability limitation with a failure of integration verification completion checks.

**Prevention**: Distinguish an agent-declared block from a failing completion gate; convey the narrowly scoped operator decision through stage retry while retaining normal verification.

**Fix**: Record the unsupported trait-object reachability check for future Loom work and retry integration-verify with that limitation accepted, without no-verify or forced completion.

## Retry context cannot waive aggregated reachability

**What happened**: I retried integration-verify assuming its predecessor reachability limitation could be accepted through context.

**Why**: I had not traced complete_verification_v2::reverify_reachable, which reruns completed stages reachable assertions.

**Prevention**: Inspect actual completion gates before proposing contextual acceptance as recovery.

**Fix**: Correct the unsupported plan assertion through the supported plan input path while retaining normal completion checks; retry context alone is insufficient.

## Planner takeover told a Claude driver to skip CLAUDE.md

**What happened**: The takeover prompt, written for a codex driver, said "Do not read CLAUDE.md" and pointed at `~/.codex/skills/loom-usage`. The user then told the Claude session taking over to follow CLAUDE.md after all.

**Why**: Codex loads only AGENTS.md, so that prompt's doctrine routing does not fit a Claude driver.

**Prevention**: When a Claude session drives loom from a prompt written for codex, it still follows CLAUDE.md (commit conventions, no attribution, knowledge routing, tool rules) unless the user restates the exclusion for Claude.

**Fix**: Follow CLAUDE.md for the rest of the takeover.

## A Plan Premise Was Already True in the Base Tree

**What happened:** a pressure-pipeline stage froze a contract `builtin-backend-default-is-tmux` that expected `Native` at freeze, and four tasks (T1 to T4) to make tmux the default. `SessionBackendKind` already defaulted to `Tmux` (`types.rs`), with the tests, README lines and fixtures; only a README and skill sentence audit remained.

**Recurrence (caught by a pressure test):** the planner-issue-fixes plan specified its merged-count contract "on the strip/tests.rs fixture". That fixture writes `StageType::Knowledge` stages, which `git/merge/status.rs::check_merge_state` already counts as merged from their flag, so six merged stages read 6 at base and the contract would have been green at freeze. The same plan's restatement contract asserted a bare `SealError::Rejected`, which a one-sentence overview draft already gets at base for its missing member and vision citations.

**Why:** the plan was written from an earlier reading of the default backend; the recurrence borrowed an existing fixture and an error variant without checking what they already produce at base.

**Prevention:** before freezing a "change the default" contract, read the `#[default]` and its tests at the stage base; a contract that is already green at freeze proves nothing. A contract that reuses an existing fixture names the fixture field that makes it fail at base, and a rejection contract asserts the specific message, on an input that is valid in every other respect.

## Commit scope for quota repair

**What happened**: The user explicitly requested committing everything when the quota repair finishes.

**Why**: The checkout includes concurrent and pre-existing changes beyond quota code.

**Prevention**: Preserve the requested whole-checkout commit scope and distinguish focused verification from validation of unrelated work.

**Fix**: Commit all current tracked and untracked changes after the quota checks finish.

## Check schema bounds before publishing review examples

**What happened:** an intermediate review example used an after-stage timeout of 7200 seconds; schema validation caps it at 3600. The confirmed host-deadline defect remains reproducible with the allowed 3600-second value against a 2700-second host budget. **Why:** runtime behavior was traced before schema bounds. **Prevention:** validate concrete review inputs against parsing and schema constraints before reporting reachable scenarios. **Fix:** the review uses 3600 seconds and retains the deadline mismatch finding.

## A brief named a file from a grep hit without reading it

**What happened:** Planner UI fix briefs sent the summary-body spacing bug to `src/plan/summaries/summary-panel.*` (the Settings statistics panel) and claimed mermaid handling existed in `src/plan/markdown/code-block.tsx`. That file's only mermaid mention was a comment saying mermaid fences render as source. Both subagents spent a spawn discovering that the premise was wrong.
**Why:** The orchestrator took file names from `rg -l` matches on a keyword ("summary", "mermaid") and wrote them into the brief as the owner without opening the matched lines.
**Prevention:** Before a brief names a file as the site of a bug or of existing behavior, read the matching lines (`rg -n`, not `-l`). In the planner, `summaries/summary-panel.*` is the Settings statistics panel; a document's reading body lives under `files/reading-column.tsx` and `ui/doc-heading.css`.
**Fix:** The subagents were re-briefed with the correct owners.

## A Growth Budget Ignored the Stable-Prefix Size Ceiling

**What happened:** the brief for the `STAGE_EXIT_RULES` doctrine edit allowed 250 bytes of growth. `tests_size.rs` pins a ceiling and a floor on the stable prefix, and the edit needed about 217 bytes of trims elsewhere (`cache/blocks.rs`) to pass.

**Why:** the brief set a growth cap without reading the headroom `tests_size.rs` leaves.

**Prevention:** before setting a growth budget for signal text, read the headroom in `orchestrator/signals/tests_size.rs`; brief the trims with the growth.

## A Worker's Compile Signal Never Existed

**What happened:** in the verdict-completion and criteria-authoring stages the subagent PreToolUse hook blocked `cargo check --lib`, `cargo build --all-targets` and `cargo check --lib --tests` for workers, even when the brief allowed one check. Only a narrow `cargo test --lib <module>::` ran; integration-test targets (`tests/*.rs`) stayed uncompiled, and one worker's code (`tests_freeze.rs:307`, an old 6-argument call) reached the main agent's gate uncompiled.

**Why:** the hook treats a compile as project-wide verification, and the brief promised a check the hook refuses.

**Prevention:** brief workers with the one check the hook allows (a lib filter) and tell them it is the only compile signal; name the arity and signature changes other files must follow so the first full compile is the main agent's gate; a fix brief that edits a function near a size limit names `cargo test --manifest-path loom/Cargo.toml --test maintainability` as the check (a worker's lib filter never runs it: the security fix worker grew `record_static_refusal` to 54 lines, caught only by the gate). That repeat of [a worker's one scoped check missing the maintainability test](contract-autonomy-delivery.md#a-workers-one-scoped-check-missed-its-consumers-and-the-maintainability-test) has a hook proposal in [concerns/code-quality-and-hook-debt](../concerns/code-quality-and-hook-debt.md).

## Subagent Briefs Asked for the Full Gate the Main Agent Reruns

**What happened:** outside a stage, main-agent briefs for the planner spine, help dialog, web fetch and dashboard fixes each told the subagent to run full `cargo test`, `cargo clippy`, full `vitest` and builds; the main agent then reran the same gate to verify. The operator flagged the duplicated runs.

**Why:** the briefs treated a subagent's own green run as part of verification, although the main agent verifies regardless.

**Prevention:** a stage subagent runs the tests for its changed code and module when ready, without a count cap; the stage gate owns full suites. Integration-verify orchestrators and reviewers may run full checks through `loom check integration-verify`.

**Fix:** briefs name targeted tests and the gate owns the full-suite verdict.

## Cargo test name filters are OR-ed substrings

**What happened:** A brief told a worker to run one ignored test as `cargo test --test plan_session_bridge_e2e probes:: -- --ignored rescrub_existing_fixtures`. Cargo treats every positional filter as an OR-ed substring match, so the command ran every ignored operator probe: real Claude Code sessions on a copied HOME, and token spend.
**Why:** The brief added a narrowing word without checking how libtest combines filters.
**Prevention:** To run one test, give its full path and pass `--exact`, as in `cargo test --test <target> -- --ignored --exact <module>::<test>`. Never combine a module filter with a name filter to narrow the run.
**Fix:** The worker killed the run, removed the orphaned temp HOME (it held a copied `.credentials.json`), and restored the fixtures from a backup.

## Native-worker proposal needs proven ownership and ingress mechanisms

**What happened:** A native-worker proposal draft treated process ownership, caller isolation and synchronous admission as consequences of a process group, a host credential and a post-tool relay. Review also found ambiguous clarification/wait continuation and cancel-versus-fork semantics.
**Why:** Desired guarantees were described before their enforcement and acknowledgement boundaries were fully specified.
**Prevention:** Separate provider outcome from process quiescence; specify recoverable lifetime-boundary creation before fork, serialized launch/cancel, exact caller/attempt binding, all-writer reservations and uncertain delivery. A PostToolUse relay runs after the submitting CLI returns, so host acceptance requires a later status call. Never assume a same-UID secret is isolated or an old binary understands a new compatibility record.
**Fix:** Tighten the proposal's qualification gates and operation ordering, require released ownership before reallocation, use immutable briefs and two-phase submissions, and make clarification responses and resumable attention waits explicit.

## Native-worker schema and integration qualification

**What happened:** Pressure testing the native-worker proposal exposed missing distinctions between blocking and nonblocking input, experimental schema availability and runtime support, existing journal locks versus a shared writer fence, and existing text-status exits versus proposed machine-status exits.
**Why:** Interface names and intended safety properties can look like implemented contracts without tracing their producers and consumers.
**Prevention:** Inspect the installed schema and exact code owners; require field-level protocol fixtures and explicit new-work seams. A resolved server request need not mean an answer was accepted, and a disabled-plugin list need not enforce capability removal. Preserve legacy request-status behavior when adding native JSON receipts; current nonwaiting text status succeeds for refused and unknown outcomes (loom/src/commands/request/status.rs:201).
**Fix:** Keep native supervision as the proposal direction, document a qualified exclusive first-release mode with explicit writer handoff, and separate later mixed-writer and attention support from baseline launch/cancel/result correctness. Preserve uncertain ownership and delivery rather than infer success.

## Worker-writable provider history is not acceptance evidence

**What happened:** The native-worker proposal allowed supported persisted provider history to settle uncertain message delivery without requiring protection from worker mutation.
**Why:** Thread attribution and JSON schema validity were conflated with authentic provider acceptance; the worker boundary deliberately grants Codex state writes.
**Prevention:** Treat worker-writable rollouts as diagnostic/accounting data with explicit coverage. Hashing them after a crash cannot authenticate past events. Only qualified host-captured correlated events, or separately authenticated immutable provider history, can settle delivery uncertainty; neither substitutes for host process-quiescence evidence.
**Fix:** Require response-origin isolation, durable host capture before acknowledging delivery, and negative tests for forged history and protocol-FD injection in the native-worker proposal.

## Read back proposal sentences after mechanical edits

**What happened:** A proposal sentence replacement briefly joined incompatible fragments around the no-git worker instruction. A later consolidation check also required an obsolete literal phrase even though the qualification remained in different wording.
**Why:** Mechanical boundaries and exact-string checks were mistaken for semantic validation.
**Prevention:** Read changed sentences and validate retained meaning after consolidation; do not require obsolete phrasing when equivalent qualified wording is present.
**Fix:** Correct the sentence and inspect the retained qualification before adjusting the check.

## Reconcile summary tables with qualified contracts

**What happened:** A proposal revision retained unqualified wording about effective settings, historical acceptance evidence and six-worker rollout gates, plus an unnecessary review-provenance sentence.
**Why:** Detailed qualification rules were updated without applying them consistently to summary rows and metadata.
**Prevention:** Review summary tables, metadata and rollout gates against the detailed contract; keep process provenance out of deliverables when attribution is prohibited.
**Fix:** Require observed settings and protected evidence explicitly, scope resource qualification to the enabled concurrency, and remove unnecessary provenance.

## Keep a single-file proposal review in the requested file

**What happened:** A review requested for one proposal produced an additional implementation annex; the user corrected the deliverable scope.
**Why:** Splitting detailed guidance to satisfy file-length limits was treated as permission to create a second deliverable.
**Prevention:** Keep revisions in the requested proposal. Consolidate overlapping material and use the line budget efficiently rather than adding an unsolicited annex.
**Fix:** Merge the useful annex content into the original proposal and remove the extra file.

## Follow-up UI Tweak Briefed as a Full Redesign Pass

**What happened:** after a header redesign, the operator asked for one follow-up (make the pressure-test button a dropdown like the settle button). The main agent spawned a fresh fable subagent that had to load the frontend-design skill, rediscover the files, run tsc, lint, format and the whole `src/plan` vitest folder (4,600+ tests), and reshoot every screenshot. A few-second change took many minutes.

**Why:** the brief reused the heavy verification and screenshot steps of the first pass, and chose fable plus a fresh boot for a contained edit.

**Prevention:** a small follow-up tweak during operator review goes to the cheapest capable tier with file:line pointers, runs only the tests of the touched files, skips skill loads and screenshot reshoots, and relies on the running hot-reload mock for review.

**Fix:** verification in later briefs was limited to the touched files' tests.

## A Size-Limit Claim Covered File Length Only (2026-11-16)

**What happened:** a brief named both limits (files 400 lines, functions 50), the engineer reported the files under 400 and the orchestrator accepted that as both. `boundary/linux.rs::command` was 52 lines; the operator caught it.

**Why:** the brief's proof list had no command that checks function length, so the claim rested on a manual line count of files.

**Prevention:** every Rust brief's proof list includes `cargo test --test maintainability`, which checks both limits against `maintainability-baseline.txt`; a report that the limits hold without that test's result is not evidence.

## Review Findings Deferred as Open Concerns (2026-11-16)

**What happened:** two security reviews of the native worker temp-dir change raised four issues (unbounded boundary tmpfs, proxy socket reachable by network-denied commands, a persistent Cargo home writable in External mode, bind targets under the temp dir). The main agent labelled them out of scope, briefed the size limit as optional, wrote them into concerns and listed them as not fixed in the final report. The operator had already objected to end-of-work "not fixed" lists that session.

**Why:** scope was judged by what the original change touched, not by what the reviews found in the code being shipped.

**Prevention:** an issue found during the work is fixed in the same session, as soon as it is found, unless the operator says otherwise or it needs a person's decision; then ask at once instead of reporting it at the end. A concerns entry is for what cannot be fixed now, with the reason.

## Distinguish proposal evidence from the deliverable

**What happened:** A progress update emphasized a plan-verification command during a request for a proposal. The operator had to ask what the command had to do with the deliverable.

**Why:** The update left the role of the test input implicit. The old plan format was the subject of the compatibility experiment.

**Prevention:** For a design proposal, lead with the design finding. If a command tests a legacy input, identify that input and explain which design decision the result informs.

**Fix:** Deliver the dated proposal under `doc/` and describe the parser result as evidence for legacy plan compatibility.

## Fix plans that tune a broken mechanism instead of replacing it

**What happened:** The planner-hosted-review plan answered "pointers move erratically, stop suddenly, lack names" by tuning the existing pointer (20 Hz sampling, constant-speed glide, replay, name chip). The pointer is a text caret (`caretPositionFromPoint` → anchor + character offset, `web/src/plan/live/pointer-input.ts`), so it still snapped between characters and vanished over whitespace; the operator reported the same issues after the plan merged. The same plan kept colour assignment keyed on the person id and left two own-avatars in the header (`PresenceBar` plus `PersonMenu`).
**Why:** Grounding read the pointer pipeline's knobs but never asked what a sample represents, and no stage reproduced the complaint in a real two-person browser session before or after the change.
**Prevention:** For a UX complaint, the plan states the mechanism's model (what is sent, what is drawn) and checks it against the complaint before choosing fixes; acceptance includes a reproduction of the reported symptom in the real UI (two browser contexts for presence), failing at base.
**Fix:** Pointers rebuilt on position coordinates; colours hashed from the display name with a hue shift; the header shows you once.

## Pointer redesign briefed without the operator's earlier implementation

**What happened:** the shared-pointer redesign (block-relative coordinates, 8 Hz, curve playback) was briefed to a worker that built it from scratch over about an hour. The operator already had a working coordinate pointer implementation in a sibling project, which the brief never mentioned.
**Why:** the main agent briefed from this repository's code alone and did not ask whether a reference implementation existed elsewhere.
**Prevention:** before briefing a redesign of a common feature (live pointers, presence, editors), ask the operator once whether a prior implementation exists in another project, and point the worker at it to port and correct rather than invent.
**Fix:** none in the tree; the redesign was kept.
