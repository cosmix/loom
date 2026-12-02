# Plan: Code Quality Remediation

Implements: none

## Overview

`doc/agy-2026-12-02-code-quality.md` lists fifteen findings (CQ-01 to CQ-15). Each was checked against the tree at `a35d92ca9`; this plan fixes every finding that held, drops the parts that did not, and fixes the defects the check turned up beside them. Eleven implementation stages remove dead and compatibility code, restore the module layering, replace the `TypeId` service locator and the single-implementation traits, give the two OS confinement launchers one owner, port the Bash guards to one Rust lexer, give tokens, ids, language data and safe file IO one owner each, retire the production rows of the size ledger, trim the test suite, and tidy the web client. Integration verification and knowledge distillation close the plan.

YAML is authoritative where prose and YAML differ.

## Goals

- Every valid audit finding has a stage that fixes it and a contract or criterion that fails on the unfixed tree.
- No behaviour change except those named in Decisions and in the defect table.
- No compatibility layer is added: a moved item has one path, and the old path is deleted in the same stage.
- Non-goals: a Cargo workspace (Decision 2), nesting `Stage` (see Findings not adopted), new product features.

## Audit verdicts

| Finding | Verdict | What the plan does | Stage |
| --- | --- | --- | --- |
| CQ-01 single crate | Valid as a cost: one test crate, about 10 GB peak. The proposed split is not adopted (Decision 2). | Removes the upward imports that hold the cycle together and pins them out with a contract | layering |
| CQ-02 size gate | Valid. The gate counts test files, which produced 1,884 test files; 30 production files are split into a private single-caller child. | Test files lose the file-length cap; 17 fragments under 60 lines are merged; the 400 and 50 limits stay for production code | removals, file-shape |
| CQ-03 `TypeId` locator | Valid: 28 inserts and 56 gets over about 23 types, each empty slot failing in its own way | Typed `Services` on `PlanContext`; `GuidanceSlot` and both `Weak` slots deleted | plan-server |
| CQ-04 traits with one implementation | Valid for `Persistence`, `EventHandler`, `StageExecutor`, `Recovery`, `SessionBackend` and `RebuildingSink`. The other eleven back stateful test fakes and stay. | Inherent methods; `TmuxBackend` carries the tmux probe; a closure replaces `RebuildingSink` | orchestrator-core, plan-server |
| CQ-05 tombstones | Valid: 17 re-export or forwarding files, one never compiled. The daemon adapters convert a response type, so they are inlined, not deleted blind. | Shims deleted, importers repointed | removals, layering |
| CQ-06 legacy code | Valid. `CodexBackend::Legacy` stays (Decision 4). | `.work` layout, migrations, fallbacks and aliases deleted | removals |
| CQ-07 wide structs | Partly. `Stage` nesting and the `WebAttention` claim are not adopted. | One field list for `Stage` and `StageDefinition`; `ProviderDiagnostics` generated; `Flow` grouped; the orchestrator's two suppression sets moved into one type | shared-types, orchestrator-core |
| CQ-08 layering | Valid (`commands` is 18.6% of production lines, not 34%) | Thirteen upward imports of `commands` removed; stage persistence moves to `fs`; `models`, `fs` and `git` stop importing `verify` | layering |
| CQ-09 process state as a parameter | Valid, and `cli/dispatch.rs` holds a second writer of the same variable | Cache policy passed as a value, through the relay and the host job record; typed completion error; the paste Enter is a deadline on the bridge driver's tick instead of a detached sleeping thread | orchestrator-core |
| CQ-10 ledgered monoliths | Valid | Every production file row and every production function row of the size ledger retired | file-shape |
| CQ-11 duplicated stacks | Partly: two OS launchers and two settings emitters. One HTTP accept loop exists already; the tmux runtime is shared except the pressure driver. | `os_confine` owns Seatbelt, bubblewrap, roots, environment and scratch; settings emitters share their helpers; HTTP helpers get one owner | confinement, plan-server |
| CQ-12 duplicated small types | Valid for tokens, ids, language data and safe IO; one of the four frontmatter scanners is real | One owner each | shared-types, registry-safe-io |
| CQ-13 Bash hook engine | Valid, with reproduced bypasses | One Rust lexer and the nine guards that decide whether a Bash command runs, behind `loom hook run <name>` (Decision 3). The shell tokenizer remains for scripts that act after a command ran. | hook-engine |
| CQ-14 web sprawl | Partly: socket fakes, three socket clients, the bundle check and chat fragments. Duplicate primitives and schema code generation are not adopted. | Shared fakes, `socket-core`, a module manifest for the bundle check, merged chat fragments | web |
| CQ-15 test bloat | Partly: prose pins, byte-equal helper copies, 314 hook spawns in one test, Perl probes. The fixtures are test-only, five files spawn Python, not eighty, and most stage and repository fixtures are near-copies on a shared builder. | One executable-writer, one copy of each byte-equal fixture, one prose source, numeric constants with one owner | test-suite |

## Defects found during the check

| Defect | Evidence | Stage |
| --- | --- | --- |
| Shell tokenizer closes `$'..\''` at the escaped quote, so the rest of the line is read as quoted text and `git commit`, `git -C`, `git add -A` and `cargo test` pass the guards | `loom-hooks/_parser.sh:280-308`; the same rule in `loom/src/plan/schema/validation/shell_lex.rs` | hook-engine |
| Heredoc detector ignores quoting and matches a marker prefix, so `'<<EOF'` or `<<END-1` swallows following lines | `loom-hooks/_parser.sh:22-45` | hook-engine |
| `-m` stripping runs across quote boundaries; a backslash-newline hides the command word; `loom-relay-guard.sh` exits 0 when tokenizing fails | `loom-hooks/_parser.sh:55-61`, `loom-hooks/loom-relay-guard.sh:81` | hook-engine |
| Eleven Bash-matched shell hooks cost about 600 ms of CPU per Bash call | measured by the hook survey | hook-engine |
| `loom check --no-cache` and `loom stage complete --no-cache` write `LOOM_ACCEPTANCE_CACHE=0` into the process, which bypasses the cache where the help text promises a refresh; the contract and impact-test runs get the flag only through that write, and not at all in the host job. A session's `LOOM_ACCEPTANCE_CACHE=0` crosses the relay as the same `no_cache` boolean the flag sets, which the host job reads as `Refresh`, so a bypass asked in a session stores passes, and job reuse and coalescing compare that boolean | `loom/src/cli/dispatch.rs:189`, `loom/src/commands/stage/complete_cache.rs:10`, `loom/src/commands/verify_relay.rs:145`, `loom/src/commands/stage/complete.rs:124`, `loom/src/host_verify/child_policy.rs:15`, `loom/src/host_verify/submit.rs:234,374` | orchestrator-core |
| `merge_retry_attempted` and `spawn_skip_logged` are never cleared; two skip reasons share one key, so the second is never logged | `loom/src/orchestrator/core/recovery_sync.rs:36`, `stage_launch_policy.rs:45`, `spawn_setup.rs:48` | orchestrator-core |
| Each tick marks every completed stage completed again, and each call rescans all nodes; the sync ends with one full refresh, so the per-stage call is skipped for a node that is already completed; the skipped call has no observable effect beyond the scan, so no test can tell, and a review round checks the change | `loom/src/orchestrator/core/recovery_sync.rs:98-100` | orchestrator-core |
| Each tick resolves the target branch through git up to a dozen times and parses every stage file once only to test that it loads | `recovery_sync.rs:11`, `target_hold.rs:72`, `recovery_queued_sync.rs:28`, `stage_launch_policy.rs:14`, `spool_drain.rs:72` | orchestrator-core |
| `OrchestratorConfig::max_skill_recommendations` has no reader; its doc says 5, its default is 8 | `loom/src/orchestrator/core/orchestrator.rs:44,82` | removals |
| The pressure driver starts tmux with a raw `Command`, inheriting the daemon environment and missing `TERM=dumb` | `loom/src/plan_server/pressure/driver/step.rs:274` | orchestrator-core |
| The shared accept loop polls a non-blocking listener every 50 ms | `loom/src/web_server/serve.rs:127-140` | plan-server |
| Two process-wide `INSTALL` mutexes guard per-context service installation | `loom/src/plan_server/run/dashboard.rs:23`, `run/child.rs:196` | plan-server |
| Subagent metrics sum three flat usage fields and read no cache-creation tokens from a transcript that reports only the split form | `loom/src/commands/subagents/metrics.rs:57-67` | shared-types |
| Codex cache-write tokens are counted as fresh input in the usage report and as cache tokens in the tracker | `loom/src/commands/usage/codex_tokens.rs`, `loom/src/tokens/codex_line.rs:94` | shared-types |
| A stage id starting with `-` or `_` passes plan validation and is refused later by the lease and codex authorization code | `loom/src/validation`, `loom/src/agent_state/safe_id.rs:7` | shared-types |
| Stage completion scanner reads frontmatter by hand: a byte-order mark, an indented key, an unterminated block or a body `---` gives a wrong answer | `loom/src/completions/dynamic/stages.rs:73-103` | shared-types |
| `--verdict-file` (in `record_verdict` and in the relay's `relay_verdict`) and `--failure-output` read an agent-chosen path with no size bound and no symlink refusal | `loom/src/orchestrator/adjudication/record.rs:79`, `loom/src/commands/stage/adjudicate.rs:107`, `loom/src/commands/stage/dispute_criteria.rs:73` | registry-safe-io |
| Kotlin, Scala, Swift, Elixir and Dart have manifests, test profiles and skills but no file-extension entry; the suggested registry domains omit `index.crates.io` and `files.pythonhosted.org`; file-glob detection (`detect_languages_from_files`) still answers none for the five because they have no `DetectedLanguage` variant, so the stage skill selector (`skills/project/scope.rs::for_files`) now reads the table's `skill` field through `language::skill_for_path`, and a stage scoped to `src/Main.kt` with no manifest gets the kotlin skill | `loom/src/language`, `loom/src/skills/project/scope.rs:28`, `loom/src/plan/schema/validation/v2_lints/registry_domains.rs:14` | registry-safe-io |
| Stage session settings, capsule settings, worktree settings and the local settings preflight interpolate a path into a permission rule with no check for rule syntax characters | `loom/src/sandbox/settings.rs:188-192`, `loom/src/orchestrator/terminal/launch/session_settings/contents.rs:128,185`, `loom/src/sandbox/config/preflight/local_settings.rs:130`, `loom/src/git/worktree/settings.rs:244-246`; the planning session checks at `loom/src/plan_session/sandbox/mod.rs:259-285` | confinement |
| The criteria launcher's Seatbelt ancestor rules omit the data-volume spellings the worker boundary emits for the same path | `loom/src/verify/criteria/confine_ancestors.rs:158`, `loom/src/native_worker/boundary/seatbelt_profile.rs:199` | confinement |
| The read roots of a Linux worker boundary are computed three times per launch | `loom/src/native_worker/boundary/linux.rs:200,228,255` | confinement |
| `connectionAtom` is replaced on every frame, so the composer and every resend control render again per streamed frame | `web/src/plan/api/socket.ts:241` | web |
| The dashboard socket's reconnect loop ends when the socket constructor throws, and its attempt counter resets on open instead of on the first valid frame | `web/src/api/ws.ts:138,147` | web |
| `git/worktree/settings.rs` keeps a test-only copy of `extract_permissions`, and two tests exercise the copy | `loom/src/git/worktree/settings.rs:147` | test-suite |
| Dead code: `fs/worktree_files/` (7 files), `fs/safe_write.rs`, `daemon/server/dispute_store.rs`, `commands/status/merge_status.rs`, `ClaudeLine` | importer searches return none | removals, shared-types |
| `create_journal` creates the memory journal with mode 0644 and follows a symlink while `append_entry` documents 0600, and nothing outside tests calls it; the function and its re-export are deleted | `loom/src/fs/memory/storage.rs:49` | registry-safe-io |

## Findings not adopted

| Claim | Reason |
| --- | --- |
| Split the crate into a workspace (CQ-01) | Decision 2 |
| Nest `StageDefinition` inside `Stage` (CQ-07) | About 1,800 line hits in 440 files and 270 struct literals; `serde` forbids `deny_unknown_fields` with `flatten`. The shared field list removes the hand-synced copy, which is where fields were dropped. |
| `WebAttention` duplicates `AttentionEntry` (CQ-07) | Six fields differ, and the wire shape is pinned by `web/src/api/schema.ts` and fixtures |
| Two hand-rolled HTTP servers (CQ-11) | One accept loop serves both (`web_server::serve`); only small helpers repeat |
| A second tmux runtime in the planning session (CQ-11) | It calls the shared control command already. One duplicate runner in `plan_session/tmux_io.rs` is folded and the pressure driver's raw call is fixed; the raw calls in `commands/attach` hand the terminal to tmux and stay. |
| Three of the four frontmatter scanners (CQ-12) | They already call the shared splitter |
| Derive the grammar dialects, the test profiles and the census, context, preflight and install-root manifest lists from the language table (CQ-12) | A dialect is narrower than a language (`ts` and `tsx` are two), a profile carries runner data keyed by language, and the four manifest lists are policy subsets with entries of their own (`.git`, `Makefile`); deriving them moves census boundaries. A test already ties every dialect extension to a language. |
| Duplicate `Chip`, `SectionHead` and `StateMark` components (CQ-14) | Different components that share a name |
| Generate TypeScript schemas from Rust (CQ-14) | No schema derive exists for about 190 types; 51 shared fixtures and an enum parity test already hold the two sides together |
| Move `testrun/fixtures` out of `src/` (CQ-15) | The fixtures are read at test time and are in no release binary |
| One declarative table for the 23 test-runner adapters (CQ-15) | About 500 lines saved; eleven adapters need real parsing code, and the shared helpers already hold the common logic |
| Replace the Python spawns (CQ-15) | Five files, three of them testing a hook that is itself Python |
| Replace Perl in the macOS-only confinement tests (CQ-15) | A Linux stage cannot compile or run them; Perl is part of the macOS base system |
| Move the signal's session header below the stable prefix | `tests_cache.rs` asserts the per-session hash on purpose, and no measurement shows a cache gain |
| Shorten the 47 ledgered test functions | Each is a long fixture literal; splitting one rewrites assertion statements the integrity gate tracks |

## Decisions

1. **Size gate.** Production code keeps 400 lines per file and 50 per function. A test file has no file-length cap; its functions keep the 50-line cap. A test file is one where some path component, with a file extension removed, is `tests`, or starts with `tests_` or `test_`, or ends with `_tests`. Three production modules whose names end in `_tests` (`impact_tests`, `wiring_tests`, `zero_tests`) are listed in the scanner and stay production code; the nine test-runner adapters named `*_test.rs` match no part of the rule. Inline `#[cfg(test)]` modules still count toward their production file. Rule 17 in `CLAUDE.md.template`, `AGENTS.md.template`, the three engineer agent files, `CONTRIBUTING.md` and the contract-writer text say the same thing. The 300-line limit on an `impl` block is documented as a convention, since nothing measures it.
2. **No workspace.** All 43 modules that import a sibling form one strongly connected component. The crates that could leave today (`web_server`, `testrun`, and the `parser`, `yaml`, `validation`, `version` kit) hold 1.6% of the code and 1.8% of the tests, so the test-crate peak stays near 10 GB while build scripts, the size scanner, CI test filters and about twenty relative `include_str!` paths would all change. The plan removes the upward edges instead.
3. **Hook engine.** One lexer in `loom/src/parser/shell_lex.rs` and nine guards in `loom/src/hooks/guard/` run behind `loom hook run <name>`: `commit-filter`, `git-add-guard`, `worktree-isolation`, `subagent-verify-guard`, `loom-relay-guard`, `loom-control-complete`, `loom-control-subagents`, `poll-guard`, `prefer-modern-tools`. Their shell scripts and the one shell library they alone use (`_verify_matchers.sh`) are deleted. `_parser.sh` and the other shell libraries stay for the scripts outside this port that still source them, such as the commit reminder of `post-tool-use.sh` and `loom-relay.sh`; both run after the command and cannot block it. `codex-forward-guard.sh` and `no-preexisting-failures.sh` stay shell hooks on Bash commands: the first has a strict parser of its own and the second only matches text and advises. An unknown name exits 0 with a warning on stderr, because a settings file can outlive the binary that wrote it. A command the lexer cannot parse, or a guard that panics, blocks that one command with exit 2 and a first stderr line starting with `[<guard>/unparsed] ` or `[<guard>/internal] `. loom-relay-guard, loom-control-complete and loom-control-subagents act only inside a loom session: each exits 0 without its session variables before it reads the payload, as its shell version does. Hooks run outside the sandbox, so every program a guard runs or looks up is resolved on `LOOM_HOOK_PATH`, else `PATH`, as the shell guards resolved it. A settings file and the Codex `hooks.json` register the absolute path of the running binary; when that path cannot be resolved, install and repair fail with an error and write nothing, never a bare `loom`, which would resolve through the inherited `PATH`. The Codex Bash list keeps its order with each ported guard in its script's place: prefer-modern-tools, commit-filter, subagent-verify-guard, git-add-guard, worktree-isolation, `no-preexisting-failures.sh`, poll-guard. Every block keeps its `[guard/rule]` first line and its block-ledger row.
4. **Compatibility code.** Code is removed when its only purpose is to read, convert or tolerate state or input written by an older loom. `CodexBackend::Legacy` stays: it is the only codex lane on macOS until the native lane is qualified there (`doc/loom/knowledge/concerns/native-codex-qualification.md`). The version 1 plan format stays. An item that turns out to be current behaviour under a legacy name is renamed, never deleted.
5. **`--no-cache` means refresh.** On every path it runs each criterion and stores verified passes (`CachePolicy::Refresh`), as the help text and the host-job path already say. `LOOM_ACCEPTANCE_CACHE=0` stays the operator's bypass and is read, never written; an explicit `--no-cache` wins over it. A session's request for a host job, the job record and the session's wait state carry the requested `CachePolicy` (`"use"`, `"refresh"` or `"bypass"` on the wire) instead of a `no_cache` boolean, so a bypass asked in a session stays a bypass in the host job. A job answers or absorbs a request only when its policy is at least as strict (`Use` < `Refresh` < `Bypass`), and a waiting job that absorbs a request takes the stricter of the two. A merge resolver's job is `Bypass` (it neither reads nor stores) for its acceptance, contract and impact-test runs. The contract and impact-test runs of a host job take the job's policy explicitly when it is `Refresh` or `Bypass`, and the daemon environment's default when it is `Use`; a trial still forces `Bypass`. The renamed field has no reader for the old key, so a host job record written by an older binary no longer loads (Operator notes).
6. **Stage ids.** A stage id starts with an ASCII letter or digit. A new `validation::validate_stage_id` (`validate_id` plus that rule) adopts the rule the lease and authorization code already enforce; the plan validator, for stage and dependency ids, and `native_worker::ids::validate_stage_id` call it. `validate_id` keeps its exact accept set: it also checks session ids, request keys, contract choice keys and worktree ids, and `clap_id_validator` parses a stage id and a session id in one command (`loom stage complete <stage> --session <id>`, `loom sessions kill <ids> | --stage <id>`), so tightening it would refuse an existing session argument such as `_fixture` at parse time. Runtime checks that call `validate_id` on a stage id keep the wider rule, because every stage id they see passed the plan validator. Every other id rule keeps its exact accept set.
7. **Stage persistence.** `verify/transitions/persistence.rs` and `serialization.rs` become `loom/src/fs/stage_store/`; `state.rs` and `dependency_cache.rs` become `loom/src/stage_state/`; `compute_all_levels` moves to `loom/src/models/levels.rs`. `verify` keeps no re-export.
8. **Dispute payload types.** `ImpactFailure`, `IntegrityEvent`, `Finding`, `OpenFinding` and `RulingKind` move into `models`, since `models::dispute` embeds them and the files that import them (`rg -l 'impact_tests::|verify::integrity|verify::review|review::(report|store)' loom/src loom/tests` lists the candidates) are a small share of the 163 (`rg -l 'models::dispute' loom/src loom/tests`) that import the dispute record.
9. **Services.** A service is set once per context; a second set is refused and returns `false`. `routes::install_all` first claims the context with `Services::begin_install`, so a second call returns before any installer runs; an installer whose set is refused (`chat::install_with`, `summaries::install`, the quota poller's stop flag) returns before it starts a thread, subscription, shutdown hook or poller. Tests replace a service through a `#[cfg(test)]` method.
10. **Planning socket.** The planning server sends a protocol ping after 10 seconds of outbound silence (`plan_server/ws/conn.rs`) and no application frame; browser code cannot observe a protocol ping, so the planning socket gets no staleness watchdog. Components that need only the phase read `connectionPhaseAtom`; the banner keeps `connectionAtom`.
11. **Lanes.** Every implementation stage lists `codex` and `claude`. Codex units run `gpt-6.2-sol` at effort `high`, as the plan owner asked; this replaces the default `xhigh`. Claude workers take the pieces that need fixture-backed test convergence or judgment on confinement and shell-parsing semantics (opus, per the security rule of model allocation). The first review round of every stage and the integration-verify stage run on opus by default. `loom usage --quota` returned no fresh data when the plan was written.
12. **macOS-gated code.** A Linux host cannot run code under `cfg(target_os = "macos")`, but it can type-check and lint it for the `aarch64-apple-darwin` target. That run finds the dead code and unused imports that break the macOS CI jobs when a Linux-only change strands a helper. A stage changes macOS-gated code only by moving it or by rewriting a `use` path, gates every import and helper that only newly Linux-gated code uses, and lists each changed file in `loom memory`. The stages that edit such code (removals, layering, confinement, file-shape, test-suite) run the recipe below at the end of their AFTER THE WAVES, and integration-verify runs it in its FUNCTIONAL round and reads every macOS-gated hunk. The recipe runs in a shell where `LOOM_SCRATCH_DIR` is set. The stub `cc` creates the file named after `-o` and the stub `ar` creates each `*.a` argument, because clippy never links and the build script of `aws-lc-sys` otherwise needs an Apple C toolchain; the run has its own `CARGO_TARGET_DIR` so it never reuses the host target directory:

    ```bash
    scratch="$LOOM_SCRATCH_DIR/macos-clippy"; mkdir -p "$scratch/bin"
    printf '%s\n' '#!/usr/bin/env bash' 'while [ "$#" -gt 0 ]; do if [ "$1" = -o ] && [ "$#" -gt 1 ]; then : > "$2"; fi; shift; done' 'exit 0' > "$scratch/bin/cc"
    printf '%s\n' '#!/usr/bin/env bash' 'for a in "$@"; do case "$a" in *.a) : > "$a" ;; esac; done' 'exit 0' > "$scratch/bin/ar"
    chmod +x "$scratch/bin/cc" "$scratch/bin/ar"
    (cd "$(git rev-parse --show-toplevel)/loom" \
      && CC_aarch64_apple_darwin="$scratch/bin/cc" AR_aarch64_apple_darwin="$scratch/bin/ar" \
         CARGO_TARGET_DIR="$scratch/target" \
         cargo clippy --target aarch64-apple-darwin --all-targets -- -D warnings > "$scratch/clippy.log" 2>&1; echo "exit=$?")
    rg -n -m 20 -M 300 '^(error|warning)' "$scratch/clippy.log" | head -c 6000
    ```

    A finding in a macOS-gated file is fixed by gating or moving the item, never by an `allow`. If `rustup target list --installed` does not list `aarch64-apple-darwin`, the stage records that in `loom memory` and skips the run; it never installs a toolchain. The run type-checks macOS code and cannot execute it, so before the plan branch merges, the macOS jobs must pass on the SHA integration-verify reviewed (not an earlier push): `test-macos` (suites lib, integration and host-lane) of `.github/workflows/nightly.yml`, dispatched with `gh workflow run nightly.yml --ref <branch> -f jobs=macos` when no nightly run covers that SHA, and `lint-macos` and `hooks-macos` of `.github/workflows/ci.yml`. integration-verify records the SHA it reviewed in `loom memory` so the operator can match those runs to it.

    Stage `confinement` changes macOS-compiled Seatbelt code in three places beyond moves and `use` rewrites. `CargoScratch::host_cargo_home` (macOS only) widens from `pub(super)` to `pub(crate)`. The criteria profile in `verify::criteria::confine_seatbelt` writes its read, write and deny rules through `os_confine::seatbelt::rule`, so each rule gains the twin and data-volume spellings the worker boundary already emits. `containment_policy_revision` replaces every spelling of the scratch path, not only the written one. `confine_seatbelt` compiles on macOS and in Linux test builds, so a Linux `cargo test` proves the rendered rule text for Linux-shaped paths (`seatbelt_grant_contract_tests`, `confine_seatbelt_network_tests`, the `os_confine::seatbelt::ancestors` tests, the non-macOS branches of `stage_cache::contract_tests`) and the scratch replacement for a `/private/var` path (`every_scratch_spelling_leaves_the_policy_revision`). The cross-clippy run type-checks the gated items (`protected_rules`, `host_cargo_home` and `platform_command` in `confine_seatbelt.rs`, `boundary/macos_spec.rs`, `os_confine/developer_tools.rs`, the macOS arms of `os_confine::scratch::reclaim`) and reports dead code on macOS. Neither runs them. Only the macOS CI run proves the macOS branches of `stage_cache::contract_tests`, the macOS-only test modules of `confine_seatbelt` (`confine_seatbelt_tests`, `confine_provision_tests`, `confine_seatbelt_signal_tests`, `confine_git_config_tests`), cache identity under a real `/private/var` scratch (`private_scratch_does_not_change_acceptance_cache_identity` on macOS), and `sandbox-exec` accepting the profile. The stage records these in `loom memory`.

## Execution Diagram

```mermaid
graph LR
    removals --> layering & web
    layering --> plan-server & confinement
    plan-server & confinement --> orchestrator-core
    orchestrator-core --> hook-engine
    hook-engine --> shared-types
    shared-types --> registry-safe-io
    registry-safe-io --> file-shape
    file-shape --> test-suite
    test-suite & web --> integration-verify
    integration-verify --> knowledge-distill
```

There is no knowledge-bootstrap stage: the tier-1 files describe this codebase and `loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt` reports no issue.

## Operator notes

- Before `loom run`, commit this plan, every brief under `doc/plans/briefs/code-quality-remediation/`, the audit `doc/agy-2026-12-02-code-quality.md` that the Overview cites, and any change in progress under `doc/loom/knowledge/` and `web/`. `loom run` refuses a plan with an uncommitted input, and stage worktrees are cut from `HEAD`, so an uncommitted brief leaves its worker without instructions and an uncommitted knowledge edit conflicts with knowledge-distill at merge. `loom plan verify` on this plan reports every input that is not committed; it must report none.
- Before `loom run`, run `loom plan verify --strict --dry-run` on this plan. It runs every criterion on a checkout of `HEAD` under confinement, and reports an environment failure or a timeout as an error. Read its result for the commands integration-verify adds (web dist freshness, dashboard smoke, hook syntax check, hook corpus plain and under BSD shims) and for the full-suite command, which needs `curl`, `jq` and `rg` for the smoke script and a binary at `loom/target/debug/loom` for the corpus. Write the observed pass count and duration of the full-suite command under the Integration Verification prose, so the 3600 s budget is judged against a measured run.
- Run this plan first and alone, on a Linux host. It moves or rewrites files in every top-level module, and the pending plans in `doc/plans/` name paths as they are today. The sandbox block sets `allow_local_binding: false`: on Linux a criterion runs in its own namespace with a private loopback, so the `web_server::` and `plan_server::` filters and the full suite pass; on a macOS host a criterion would get no loopback and they would fail. `plan-server` and `confinement` run side by side with up to six codex units each; the cap of six is per stage, so up to twelve `gpt-6.2-sol` units draw on one account's quota.
- The stages that run in sequence do so because they write the same files. `layering` runs four codex units in sequence, each a tree-wide import rewrite; it is the longest chain in the plan.
- The containment revision: `confinement` raises the number in `host-os-boundary-v<N>` (`containment_policy_revision` in `loom/src/verify/criteria/confine.rs`) by one from the value the tree holds when it runs, which is v9 today, and records the new value in `loom memory`. Pending plans that bump the same string (PLAN-live-test-lane.md, PLAN-autonomous-recovery.md) or probe for a fixed number (`rg -qF 'host-os-boundary-v10'` in a `before_stage`) must be re-anchored to "one above the value the tree holds" before they run, or their pass-cache invalidation is skipped silently.
- After this plan merges, every pending plan in `doc/plans/` is grounded again against the merged tree by symbol (`loom map --find-all <symbol>`), never by line number, in the order PLAN-vm-test-devices.md, PLAN-live-test-lane.md, PLAN-autonomous-recovery.md, then the others. These anchors break:

  | Pending plan | Names, as they are today | After this plan merges |
  | --- | --- | --- |
  | PLAN-vm-test-devices.md | `verify/criteria/{confine_host,confine_bwrap,confine_devices,boundary}.rs`, `wrap(.., &CommandBoundary, ..)`, `fs/shared_cache.rs` | The bubblewrap argument builder is `os_confine::bwrap::base(share_net: bool, ..)` in `src/os_confine/bwrap.rs`, roots and environment are `os_confine::roots` and `os_confine::env`; device arguments become arguments to `base`. BLOCKING amendment: the stage that owns `confine_bwrap.rs` keeps there only the criteria-side adapter (device and live policy arguments) that calls `os_confine::bwrap::base`; its YAML gains a test that runs a criterion through the resulting call path, and the live plan's wiring is re-pointed to the same file before its live gate runs. |
  | PLAN-live-test-lane.md | wiring on `confine_bwrap.rs` `live_bwrap_args(`, `confine_seatbelt.rs` `live_seatbelt_rules(` and `confine_host.rs` `runner_facilities(`; `read_roots`, `environment_path`; `commands::stage::criterion_output::format_criterion_result` and the filter `cargo test --lib commands::stage::criterion_output`; new `Stage` fields in `Stage::from_definition`, `fs/stage_loading.rs` and `models/stage/{types,defaults,methods}.rs`; `tests/integration/hooks_*.rs`; the `dispatch` and other ledger rows; the `v9` to `v10` bump | The launchers live in `src/os_confine/`; `ReadRoots::for_command` and `ReadRoots::beside` replace `read_roots` and `environment_path`; `format_criterion_result` is `verify::criteria::format_criterion_result`, and the old filter selects zero tests, which fails a stage; a new `Stage` field is one line in `copy_shared_stage_fields!`; the hook tests drive `loom hook run <name>`; no production ledger row remains; the bump is "one above the tree". BLOCKING amendment: `live_bwrap_args(` wiring follows the adapter/builder split agreed in the PLAN-vm-test-devices.md row; live-specific policy stays on the `verify::criteria` side of the import boundary and never enters `os_confine`. |
  | PLAN-autonomous-recovery.md | `host-os-boundary-v10` and `live_seatbelt_rules(` pins; `reachable: symbol tool_roots from read_roots`; `commands/stage/complete_verification_v2.rs` as the home of `run_v2` and `reverify_reachable`; `verify::transitions::{save_stage, load_stage, update_stage}`; the daemon dispute adapters `daemon/server/{contracts,control_block,dispute,dispute_kinds}.rs` and their tests; `models/stage/types.rs`; the four orchestrator traits | Re-anchor the revision and the Seatbelt pin on the tree; `ReadRoots` replaces `read_roots`, so BLOCKING amendment: the `confined-tools` stage's `reachable: symbol tool_roots from read_roots` becomes `from` the launcher entry (the criteria command builder in `verify::criteria` that calls `os_confine::roots::ReadRoots::for_command`), and the check must reach both `ReadRoots::for_command` and `tool_roots`; `run_v2` is in `src/verify/completion/complete_verification_v2.rs` (that `commands/stage` path is a 7-line shim today and is deleted), so re-verification code goes in `verify::completion` and `commands::stage` re-exports nothing, because `tests/layering_contracts.rs` rejects a production import of `commands` from a lower module; stage persistence is `fs::stage_store`; handlers are the `stage_service` ones; `TickStates` and inherent orchestrator methods replace the traits. |
  | PLAN-ignored-plan-inputs.md | `commands/plan/verify/inputs.rs`, `inputs/tests.rs`, the filter `commands::plan::verify::`; `spawn_setup.rs`; `git/worktree/mod.rs` | The plan verifier lives in `src/plan_check/` (`plan_check::inputs`), so the old filter selects nothing; `orchestrator-core` edits `spawn_setup.rs`. BLOCKING amendment: rebase onto the merged tree and rerun its copy-to-worktree acceptance there; until that plan ships, this plan's launch condition (every input committed) stands. |
  | PLAN-web-host-graft-followthrough.md | `connection::handle`, `serve(TcpListener, PathBuf, Arc<AtomicBool>, ServeOptions)`, the bootstrap and cookie helpers and `http::host_allowed` under `commands/status/web/`; the HTTP reason phrases; the `dispatch` ledger row; `signals/tests_doctrine.rs` | `plan-server` moves or rewrites the connection, bootstrap, cookie and accept-loop code into `web_server` (`connection::fail` and `respond` lose their `reason` parameter); no production ledger row remains. BLOCKING amendment: rebase its exposure and terminal tests on the merged `web_server` and client. |
  | PLAN-loom-ui-mods.md | `commands/hook/mod.rs`, `cli/types_ops.rs`, `cli/dispatch*.rs`; its `.work` reads | `hook-engine` adds `commands/hook/run.rs` and a `HookCommands` variant in the same files; the `.work` layout is removed. BLOCKING amendment: rebase after `hook-engine` merges and exercise both its command family and `loom hook run` through real CLI dispatch. |
  | PLAN-model-router-hooks.md | `fs/permissions/constants.rs` (`LOOM_HOOKS`), `fs/permissions/hooks.rs::loom_hooks_config_for_dir` and its test assertions; `cli/types.rs`, `cli/dispatch.rs` | Nine guard scripts leave `LOOM_HOOKS` and are registered as `<absolute binary> hook run <name>`. `fs/permissions/hooks.rs` only delegates to `fs/permissions/hooks/config.rs::build`, so a wiring pattern on `hooks.rs` matches a comment at best. BLOCKING amendment: its `wiring` stage registers the router in `config::build`, and its acceptance asserts the event and matcher in the emitted settings (`loom_hooks_config_for_dir` output), never a literal in the facade file. |

- After this plan, production code has no row in `loom/maintainability-baseline.txt`. A later plan keeps files at 400 lines and functions at 50, adds no production row, and builds each test repository with the shared `test_git` builder or a `// bespoke-git-fixture: <reason>` line.
- Before merging the plan branch, confirm the ci.yml jobs "Web dashboard" (`bun run check`, `bun run test:browser`, the dist rebuild), "Hook syntax" (both hook corpus runs), "Lint (macos)" and "Hook tests (macos)", and the nightly.yml "Test (macos, ...)" jobs (start them with workflow_dispatch; the schedule tests only `main`) passed on the commit SHA that integration-verify recorded in loom memory. A green run on an earlier or later commit does not count.
- After the plan merges, install the new binary and run `loom repair --fix` in each project: a settings file written before the merge keeps naming the deleted shell guards until it is rewritten. Run `loom clean` before the next `loom run` in each project: host job records and relay requests written by an older binary name `no_cache`, and the new reader refuses them (Decision 5; no compatibility reader is added).
- Run `bun install --frozen-lockfile` in `web/` of the main checkout before `knowledge-distill`: that stage runs in the main checkout, provisioning covers worktree stages only, and its acceptance calls `web/node_modules/.bin/markdownlint-cli2`.
- The untracked `test-hooks.sh`, `test-hooks-advanced.sh` and `test-commit-filter-only.sh` in the main checkout are local files that nothing references; no stage touches them. Remove them by hand.
- `doc/plans/briefs/code-quality-remediation/common.md` holds the rules every worker follows; each stage's briefs sit in a directory beside it, named after the stage.

## Stages

### 1. removals

Changes the size gate (Decision 1), deletes dead code, and deletes compatibility code (Decision 4): the `.work` layout in Rust and in the shell hooks, `legacy_tracking_key`, `removed_context_budget`, the `## Summary` memory branch, the version 1 handoff fallback, permission and trust migrations, `LEGACY_TOP_LEVEL_HOOKS`, the flat knowledge layout, `loom knowledge recover-baseline`, `completions --migrate`, the `BaseConflict` session type with its `loom/_base` branch handling (no code path creates either), and the back-compat aliases. Four items read as legacy and are current behaviour; they are renamed or kept (`MergeState::Unknown`, `legacy_disposition`, `RelayMode::Legacy`, `migrate_inert_write_denies`).

Necessity: Q1. Later stages move inline tests into test files over 400 lines and need the changed gate merged. Q2. Its deletions touch files in every later stage's territory.

Risk walk: configuration propagation (the gate reads a new rule: contracts `test-files-have-no-length-cap` and `test-path-predicate-is-structural`); filesystem paths (a `.work/config.toml` the code no longer adopts as the state root: contract `legacy-dot-work-is-ignored`).

Planned edits of pinned tests: `signals/contract_tests.rs` pins the contract-writer size text; tests of each removed compatibility path are deleted with it; `tests_size.rs` byte ceilings are checked after the template edit.

### 2. layering

Deletes the re-export shims of CQ-05, moves every item that a lower module imports from `commands` to the module that should own it, splits stage persistence per Decision 7, moves `tool_artifacts` to `git`, the shell lexer to `parser`, and the dispute payload types to `models` (Decision 8).

Necessity: Q2. It rewrites imports in every file `rg -l 'verify::transitions' loom/src loom/tests` lists, plus the importers of the other moved items, hundreds of files that the next three stages also edit. Q3. Without a checkpoint on the moves, a later stage's behaviour change and a broken import would fail in one diff.

Risk walk: reachability (every moved item keeps a single path: contracts `only-cli-and-commands-import-commands`, `models-fs-git-do-not-import-verify`, `testrun-does-not-import-plan`, `stage-persistence-lives-in-fs`, `re-export-shims-are-gone`, `moved-items-have-one-home`).

Four codex units run in sequence (C1, C2, then the two parts of C3) because each rewrites imports across the tree; it is the longest chain in the plan, and no two codex units run a tree-wide rewrite at once.

### 3. plan-server

Replaces `Extensions` with a typed `Services` struct, deletes `GuidanceSlot`, `ChecklistGuidance` and both `Weak` slots, replaces `RebuildingSink` with a closure, gives the HTTP reason phrases, the WebSocket accept of the two socket servers and the redirect's cookie list one owner in `web_server`, waits in `poll` with a 1 s backstop and a wake connection on stop instead of sleeping 50 ms between accepts, and removes the process-wide install mutexes.

Necessity: Q2. `confinement` runs beside it on disjoint files; `orchestrator-core` follows both, because it edits the pressure driver and owns `src/orchestrator`, where `confinement` edits one file; `shared-types` later edits `plan_server/wire/pressure.rs`.

Risk walk: lifecycle and concurrency (threads read a service while another is installed: contract `second-set-is-refused`; a second install starts no second driver or poller: contract `install-runs-once-per-context`); reachability (a request before install: contract `fresh-context-has-plain-services`).

### 4. orchestrator-core

Turns the four `Orchestrator` traits into inherent methods, folds `SessionBackend` into `TmuxBackend`, moves the two suppression sets into `TickStates` with a `forget_stage` that clears them when a stage starts again, removes the per-tick waste listed in the defect table, passes the cache policy as a value from the flag and the environment through the relay to the host job record (Decision 5), drains spools for the stage ids the tick's graph sync validated, raises a typed `CompletionFailure`, makes the paste Enter a per-session deadline the bridge's driver presses on a later tick, groups `Flow`, and routes the pressure driver's tmux call through the shared control command.

Necessity: Q2. It follows `plan-server` (both edit the pressure driver) and `confinement` (which edits one capsule settings file inside `src/orchestrator`, this stage's territory, and moves the confinement code the cache plumbing sits beside); `hook-engine` then edits `cli/dispatch.rs`, which this stage also edits.

Risk walk: lifecycle and concurrency (a stage that is reset and completes again: contracts `forgotten-stage-retries-its-merge` and `skip-reasons-log-once-each`; tmux missing at spawn: contract `missing-tmux-refuses-before-launch-files`); configuration propagation (the flag reaches the policy without the environment: contract `no-cache-leaves-the-environment-alone`; a session's bypass reaches the host job as a bypass: contract `env-bypass-crosses-the-relay-as-bypass` and the tests `host_verify::submit::cache_tests`); external data (an error recognised by its type: contract `completion-failure-is-found-by-type`; a record that does not parse holds its spools: test `an_invalid_record_holds_spools_until_it_is_restored`); process scale (one session's paste does not hold another's tick: test `a_waiting_enter_does_not_hold_another_session`).

### 5. confinement

Creates `loom/src/os_confine/` as the one owner of the Seatbelt quoter and rule builder, the bubblewrap argument builder, the overlap predicate, the read-root computation, the fixed tool environment and the cargo scratch directory, which removes the import cycle between `verify::criteria` and `native_worker::boundary`. Stage settings, capsule settings, worktree settings and the local settings preflight share their rule and hook helpers, and a path that carries rule syntax is refused. For a checkout or state root holding one of * ? [ ] { } ( ) \ !, stage worktree setup fails while writing .claude/settings.json and every session spawn fails at its capsule settings, each with "<path> holds permission-rule syntax characters <chars>", as the planning session already refuses such a project root (plan_session/sandbox/mod.rs::check_paths); the local settings preflight drops the rule. The chain is the foundation, two codex units, then the launchers.

Necessity: Q2. It runs beside stage 3 on disjoint files. Q3. A confinement change gets its own review before the hook port builds on the same settings files.

Risk walk: filesystem paths and symlinks (contract `overlap-follows-a-symlinked-root`); untrusted input (contracts `rule-path-with-rule-syntax-is-refused` and `seatbelt-quote-refuses-control-characters`); process scale (one Linux launch discovers its read roots once, counted across the real `linux::command`: contract `read-roots-are-computed-once`).

Expected integrity events: three tests that pin the ancestor rules gain the data-volume spelling when the spelling lists are unified; the stage names them in a single integrity dispute.

### 6. hook-engine

Decision 3. Fixes `$'..'` escapes in the shared lexer (comments, backslash-newline and heredocs after a real `<<` token are already lexed correctly there) and adds a parsed-command API on it (`sh -c` splicing, wrapper stripping, heredoc bodies and enclosing group closers on each command), ports nine guards, registers them as `loom hook run <name>` with the absolute binary path, converts the shell test corpus to drive the binary, and deletes the ported scripts.

Necessity: Q2. It edits `cli/dispatch.rs` after stage 4 and the settings emitters after stage 5. Q4. About five thousand lines of new Rust with their own review.

One codex unit ports the containment rules two guards share, then seven port in parallel, each into its own registry group; the chain is S1, C0, the units, W1.

Risk walk: untrusted input (one contract per reproduced bypass: `ansi-c-quote-does-not-hide-a-command`, `quoted-heredoc-text-does-not-open-a-heredoc`, `line-continuation-does-not-hide-the-command-word`, and `quoted-text-is-not-a-command` for the allow side); lifecycle (`unknown-guard-name-exits-zero`, `unparsed-command-is-blocked`); reachability (the settings file names the binary: wiring on `fs/permissions/hooks/config.rs`).

### 7. shared-types

One `TokenUsage` for the planning session and pressure wire, one Claude usage type with `resident()`, one stage-id rule and one `lower_hex`, a typed `FrontmatterError`, one field list shared by `Stage::from_definition` and `definition_from_stage`, a generated `ProviderDiagnostics`, one tail clamp at a character boundary, and `utils::parse_rfc3339_utc` as the one RFC 3339 parser at every site that does not surface the parser's own error text. No id newtypes are added: `is_safe_id` is already the single owner of the session, agent and tool-use rule.

Necessity: Q2. It edits files of stages 3 to 6 (`plan_server/wire/pressure.rs`, `orchestrator/spawner.rs`, `verify/criteria/cache_contract.rs`, the shell hooks' id patterns).

Risk walk: untrusted input (contracts `stage-id-rule-is-one-rule`, `lower-hex-refuses-uppercase`, `unclosed-frontmatter-is-a-typed-error`); external data (contracts `resident-counts-split-cache-creation` and `claude-parse-reconciles-the-cache-split`); reachability (both conversion directions call `copy_shared_stage_fields!`, and the plan validator calls `validate_stage_id`: wiring).

### 8. registry-safe-io

One `LANGUAGES` table with views for extensions, manifests, skills and registry domains; one no-follow open, one bounded read and one in-place writer in `fs`, with the hand-rolled sites and the unbounded agent-chosen reads moved onto them. A second wave of one codex unit moves the hand-rolled no-follow reads and opens that equal a primitive; the other opens outside `fs` hold their descriptor for a lock, an owner check, an append or a blocking open and stay.

Necessity: Q2. Its call sites sit in files stage 7 edits (`fs/session_files/exact.rs`, path checks beside id checks).

Risk walk: filesystem paths and symlinks (contract `bounded-read-refuses-a-symlink`); process scale (contract `bounded-read-refuses-an-oversized-file`); configuration propagation (contracts `kotlin-source-has-a-language`, `file-scope-selects-the-table-skill` and `rust-registry-domains-match-the-lint`); data loss (`locked_update` keeps its missing-file-as-empty branch and writes nothing on a read or modifier error: `fs::locking::tests::locked_update_creates_an_absent_file` and `failed_modifier_leaves_the_old_bytes`).

### 9. file-shape

Retires every production row of `loom/maintainability-baseline.txt` (8 file rows and the function rows still listed when the stage starts) by splitting at responsibility seams, merges the 17 single-caller fragments under 60 lines whose parent stays under 400 lines, and removes all 22 `clippy::too_many_arguments` allows: sixteen functions get parameter structs and six, with exactly 7 parameters, only lose a stale attribute. Workers own directories, and each does all three jobs inside its own. Fragments whose merge would push the parent past 400 lines stay as they are, since splitting the parent to absorb a 50-line child moves code for no gain; the one exception, where the parent has a real seam, is named in the stage text.

Necessity: Q2. It reshapes files in every earlier stage's territory. Q4. Fourteen codex units and their review do not fit beside another stage's work.

Risk walk: external data (signal text other tools parse stays byte-identical: contract `signal-sections-keep-their-bytes`; validation messages keep their order: contract `validation-errors-keep-their-order`); the behaviour the stage exists for (contracts `production-ledger-rows-are-retired`, `single-caller-fragments-are-merged`, `no-too-many-arguments-allow`).

### 10. test-suite

One `write_executable` helper replaces the hand-rolled copies in the files the briefs list (one helper in the library's test support, one in the integration tests' shared module; other hand-rolled write-then-chmod sites in the tree stay); the native-invocation seed helper and the other byte-equal fixtures get one copy each; one module exports the prose sources the doctrine tests include; the codex deadline and the wrapper wait have one Rust constant each, which the signal text and the signal tests read, while `loom-hooks/codex-forward.sh` and `agents/loom-codex-forwarder.md` keep their literals and the contract holds each live timeout argument and each published wait figure in them to the constants (the same figures in the skills, README.md, CLAUDE.md.template, `commands/usage/codex_scope.rs`, `codex_lifecycle/direct.rs`, `orchestrator/monitor/foreground_progress.rs` and `loom-hooks/_codex-direct.py` stay as written); a wording pin is dropped only where a named test still asserts the same text (the C2 brief names the test for each); the guidance-gate test seeds its ledger and spawns the hook 11 times instead of 314; the test-only copy of `extract_permissions` is deleted with the two tests that duplicate the real function's. The repository and stage fixtures the audit calls duplicates are near-copies that differ field by field, built on the shared `test_git` builder, and stay.

Necessity: Q2. It edits test files across the tree after every source stage has merged.

Risk walk: the behaviour the stage exists for (contracts `write-executable-sets-the-mode` and `codex-deadline-has-one-source`).

Expected integrity events: `TI-assert-rust` and `TI-edit` on the doctrine test files whose needles are removed or rebuilt from the constants, `TI-decl-rust` for the doctrine tests the C2 brief deletes or renames (`block_f_states_the_refused_commit_rule`, `block_c_pins_the_owned_wait_contract`, `orchestration_review_loop_pins_followup_and_edit_exceptions`) and for the two deleted tests of the test-only copy; the C2 and W1 briefs list each test and the stage names them in one dispute.

### 11. web

Shared `fakePlanSocket` and `FakeWebSocket` test fakes replacing about 65 hand-rolled ones, a `socket-core` module for the three socket clients with the two reconnect defects fixed, `connectionPhaseAtom`, a module manifest written at build time that the bundle check reads in place of text searches, five merges and one deletion of chat fragments, and the removal of the unused `colorSchemeAtom`.

Necessity: Q2 in reverse: after `removals`, whose deleted session type it drops from the client schema, it shares no file with any Rust stage and runs beside all of them.

Risk walk: lifecycle (contracts `throwing-socket-constructor-is-retried` and `retry-delay-resets-on-first-applied-frame`); process scale (contract `frames-do-not-notify-phase-subscribers`); external data (contract `fake-plan-socket-refuses-an-invalid-frame`).

### Integration Verification

Full Rust suite, doc tests, lint, format and rustdoc; the web check, a clean rebuild of web/dist with no untracked output; the hook corpus on a freshly built binary, plain and under BSD tool shims; the browser regressions and macOS jobs as CI jobs required green on the reviewed SHA before merge; three reviewers (security, architecture, test integrity); a smoke run of `loom hook run`, `loom plan verify` and `loom check --no-cache --help`.

### Knowledge Distillation

Applies every stale-knowledge memory first: the knowledge files name about 680 `loom/src` paths, and this plan moves many of them.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read:
        ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains:
        [
          "crates.io",
          "index.crates.io",
          "static.crates.io",
          "registry.npmjs.org",
        ]
      allow_local_binding: false
      allow_unix_sockets: []
  stages:
    - id: removals
      name: "Size gate for tests, dead code and compatibility code"
      summary: "Test files no longer count against the 400-line cap, dead modules and config are deleted, and every routine that only reads state written by an older loom is removed, the .work layout included."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "."
      dependencies: []
      description: |
        Build stage 1 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read its Decisions 1, 4 and 12 and doc/plans/briefs/code-quality-remediation/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; cargo commands take --manifest-path loom/Cargo.toml; brief paths are repo-relative.
        PUBLIC SURFACE (the contract session writes loom/tests/maintainability_policy_contracts.rs and loom/tests/removals_contracts.rs from this text; the first is a test target of its own that includes loom/tests/maintainability/scanner.rs and lexer.rs with #[path], as loom/tests/maintainability.rs does):
        - loom/tests/maintainability/scanner.rs gains pub fn is_test_path(relative: &Path) -> bool (relative to the crate root): true when some path component, with a file extension removed, is tests, or starts with tests_ or test_, or ends with _tests, and is not one of the three production module names the scanner lists in pub const PRODUCTION_MODULES_NAMED_LIKE_TESTS (impact_tests, wiring_tests, zero_tests). src/a/tests.rs, src/a/b_tests.rs, src/a/tests_x/y.rs, src/a/tests/fixture.rs, src/test_git/repo.rs, src/verify/impact_tests/failure_tests.rs and tests/e2e/x.rs are test paths; src/testrun/adapters/jest.rs, src/testrun/adapters/go_test.rs, src/verify/impact_tests/failure.rs, src/verify/criteria/zero_tests.rs, src/attestation.rs, src/contest.rs, src/native_worker/testkit/seed.rs and build/assets.rs are not.
        - scanner.rs gains pub struct OverLimit { pub path: String, pub function: Option<String>, pub lines: usize } and pub fn over_limit(crate_root: &Path) -> Result<Vec<OverLimit>, String>: one entry per production file over FILE_LINE_LIMIT (function: None) and one per function over FUNCTION_LINE_LIMIT in any file (function: Some(name)). A test path never yields a file entry. over_limit and scan_repository treat a missing build/, tests/ or build.rs as empty; a missing src/ stays an error. scan_repository(crate_root: &Path) keeps its signature.
        - The loom binary (env!("CARGO_BIN_EXE_loom")): in a git repository whose only state directory is .work/ (holding config.toml and empty stages/, sessions/ and signals/), loom status exits with the same status and prints the same stderr as in a git repository with no state directory at all.
        WAVES: (1) G1 as loom-software-engineer and codex unit C2, together. (2) codex units C1, C3a, C3b, C3c, C4a and C4b and S1 as loom-senior-software-engineer, together. Codex units run gpt-6.2-sol at effort high. Territories within a wave are DISJOINT. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else. C2 runs in wave 1 because the plan-field deletion is the one every later wave compiles against; the one file a wave-2 unit also edits, loom/src/orchestrator/session_registry.rs, is edited by C3c after C2 finished.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | G1 | Size gate and the rule text | sonnet | loom/tests/maintainability/**; loom/tests/maintainability.rs; loom/tests/ledger_hook_contracts.rs; loom/src/orchestrator/signals/contract/**; loom/src/orchestrator/signals/contract_tests.rs; CLAUDE.md.template; AGENTS.md.template; agents/loom-software-developer.md; agents/loom-software-engineer.md; agents/loom-senior-software-engineer.md; CONTRIBUTING.md | common.md | doc/plans/briefs/code-quality-remediation/removals/g1-size-gate.md |
        | C2 | Session, plan-field and memory compatibility | codex sol | loom/src/orchestrator/session_registry.rs; loom/src/orchestrator/orphan_candidates.rs; loom/src/orchestrator/tests_session_registry_adoption.rs; loom/src/models/session/methods.rs; loom/src/plan/schema/types.rs; loom/src/plan/schema/validation.rs; loom/src/plan/schema/tests/validation_tests.rs; loom/src/plan/parser/validation.rs; loom/src/fs/stage_loading.rs; loom/src/fs/tests_stage_loading_round_trip.rs; loom/src/models/stage/methods_tests.rs; loom/src/fs/memory/parser.rs | common.md | doc/plans/briefs/code-quality-remediation/removals/c2-plan-and-session-fields.md |
        | C1 | Dead modules and dead config | codex sol | loom/src/fs/worktree_files/**; loom/src/fs/mod.rs; loom/src/fs/safe_write.rs; loom/src/daemon/server/dispute_store.rs; loom/src/commands/status/merge_status.rs; loom/src/commands/status.rs; loom/src/orchestrator/core/orchestrator.rs; loom/src/orchestrator/core/mod.rs; loom/src/daemon/server/orchestrator.rs; loom/src/commands/run/foreground.rs; loom/tests/e2e/daemon_config/** | common.md | doc/plans/briefs/code-quality-remediation/removals/c1-dead-code.md |
        | C3a | Version 1 handoff fallback and its signal consumers | codex sol | loom/src/handoff/schema/parsing.rs; loom/src/handoff/schema/mod.rs; loom/src/handoff/mod.rs; loom/src/handoff/generator/lookup.rs; loom/src/handoff/generator/tests.rs; loom/src/handoff/generator/merge_tests.rs; loom/src/handoff/generator/merge_snapshot_tests.rs; loom/src/handoff/completion/unsigned_artifact_tests.rs; loom/src/commands/handoff/create/merge_tests.rs; loom/src/orchestrator/continuation/context.rs; loom/src/orchestrator/continuation/mod.rs; loom/src/orchestrator/signals/generate/context.rs; loom/src/orchestrator/signals/format/sections.rs; loom/src/orchestrator/signals/tests.rs; loom/src/orchestrator/adjudication/escalation_tests.rs; loom/src/orchestrator/core/event_handler/governor_retry_tests.rs; loom/tests/e2e/manual_mode.rs | common.md | doc/plans/briefs/code-quality-remediation/removals/c3a-handoff-fallback.md |
        | C3b | Merge-state, issue-history, relay, host-verify and adjudication-draft compatibility | codex sol | loom/src/git/merge/status.rs; loom/src/stage_service/types.rs; loom/src/models/stage/issue_history.rs; loom/src/models/stage/issue_history/**; loom/src/models/stage/mod.rs; loom/src/host_verify/**; loom/src/relay/**; loom/src/orchestrator/adjudication/prompt.rs; loom/src/orchestrator/adjudication/session.rs; loom/src/orchestrator/adjudication/session_tests.rs; loom/src/orchestrator/adjudication/record.rs; loom/src/orchestrator/adjudication/mod.rs; loom/src/orchestrator/adjudication/prompt/tests_golden.rs; loom/src/status/data/history.rs; loom/src/status/data/rounds.rs; loom/src/status/data/rounds_tests.rs; loom/src/commands/stage/commit.rs; loom/src/commands/stage/complete_relay.rs; loom/src/commands/stage/adjudicate.rs; loom/src/commands/stage/state_relay.rs; loom/src/commands/stage/merge/relay.rs; loom/src/commands/stage/contracts/freeze.rs; loom/src/commands/stage/tests/complete.rs; loom/src/commands/verify_relay.rs; loom/src/commands/verify_relay_tests.rs; loom/src/commands/subagents/native_start.rs; loom/src/commands/subagents/native_cli_tests.rs; loom/src/fs/stage_request/tests/spool.rs; loom/src/orchestrator/adjudication/prompt/tests.rs; loom/src/orchestrator/signals/adjudication.rs; loom/tests/adjudication_e2e.rs; loom/tests/adjudication_e2e/kinds.rs | common.md | doc/plans/briefs/code-quality-remediation/removals/c3b-relay-and-verify-compat.md |
        | C3c | The BaseConflict session type and the loom/_base branch cluster, which nothing creates | codex sol | loom/src/git/cleanup/base.rs; loom/src/orchestrator/merge_lifecycle/containment/base_tests.rs; loom/src/models/session/types.rs; loom/src/models/session/tests/identity.rs; loom/src/models/stage/phases.rs; loom/src/models/stage/phases_tests.rs; loom/src/models/stage/types.rs; loom/src/orchestrator/merge_attribution.rs; loom/src/orchestrator/merge_attribution/tests.rs; loom/src/orchestrator/merge_lifecycle/containment.rs; loom/src/orchestrator/merge_lifecycle/orphans.rs; loom/src/orchestrator/core/inbox_drain/commit.rs; loom/src/orchestrator/core/inbox_drain/tests_matrix.rs; loom/src/orchestrator/core/merge_handler/merge_gate.rs; loom/src/orchestrator/monitor/never_worked.rs; loom/src/orchestrator/terminal/launch/prepare.rs; loom/src/orchestrator/terminal/launch/session_settings.rs; loom/src/orchestrator/terminal/launch/wrapper.rs; loom/src/orchestrator/terminal/launch/tests.rs; loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs; loom/src/orchestrator/terminal/launch/tests_capsule_denies.rs; loom/src/orchestrator/terminal/launch/tests_launch.rs; loom/src/orchestrator/terminal/launch/tests_session_settings.rs; loom/src/orchestrator/terminal/launch/tests_wrapper_env.rs; loom/src/orchestrator/terminal/launch/wrapper/tests.rs; loom/src/git/cleanup/batch.rs; loom/src/git/cleanup/config.rs; loom/src/git/cleanup/mod.rs; loom/src/git/cleanup/removal.rs; loom/src/git/cleanup/tests_tracked_scaffold.rs; loom/src/git/cleanup/removal/tests.rs; loom/src/git/mod.rs; loom/src/commands/worktree_cmd.rs; loom/src/commands/clean/worktrees.rs; loom/src/commands/hook/idle_stop_tests.rs; loom/src/commands/status/web/schema_parity.rs; loom/src/commands/verify_timing_tests.rs; loom/src/native_worker/ingress_contract_tests.rs; loom/tests/host_verification_contracts.rs; loom/tests/integration/dependency_cleanup.rs; loom/tests/integration/dependency_conflict.rs; loom/tests/integration/dependency_multi.rs | common.md | doc/plans/briefs/code-quality-remediation/removals/c3c-base-conflict.md |
        | C4a | Permission, trust and hook-ownership migrations | codex sol | loom/src/fs/permissions/write_rules.rs; loom/src/fs/permissions/tests/write_rules_tests.rs; loom/src/fs/permissions/settings/merge.rs; loom/src/fs/permissions/settings/tests.rs; loom/src/fs/permissions/settings/tests/hook_detection.rs; loom/src/fs/permissions/trust.rs; loom/src/fs/permissions/trust_tests.rs; loom/src/fs/permissions/mod.rs; loom/src/fs/permissions/hooks/ownership.rs; loom/src/fs/permissions/hooks/registration_tests.rs | common.md | doc/plans/briefs/code-quality-remediation/removals/c4a-permission-migrations.md |
        | C4b | Flat knowledge layout, the baseline recovery command, shell-setup migration, token alias | codex sol | loom/src/fs/knowledge/types.rs; loom/src/fs/knowledge/dir.rs; loom/src/fs/knowledge/mod.rs; loom/src/fs/knowledge/tests_dir.rs; loom/src/commands/knowledge/**; loom/src/verify/completion/knowledge_baseline.rs; loom/src/verify/completion/knowledge.rs; loom/src/cli/types_memory.rs; loom/src/cli/types_runtime.rs; loom/src/cli/dispatch.rs; loom/src/completions/install.rs; loom/src/git/worktree/mod.rs; loom/src/daemon/server/tokens.rs; loom/src/daemon/server/mod.rs; loom/src/daemon/mod.rs; loom/src/commands/status/ui/tui/daemon_client.rs; skills/loom-usage/SKILL.md; skills/loom-plan-writer/references/plan-template.md; skills/loom-plan-writer/references/bookend-stages.md | common.md | doc/plans/briefs/code-quality-remediation/removals/c4b-knowledge-and-aliases.md |
        | S1 | The .work layout in Rust and in the shell hooks | opus | loom/src/fs/work_dir.rs; loom/src/fs/work_dir/**; loom/src/fs/work_integrity.rs; loom/src/fs/work_integrity/**; loom/src/sandbox/**; loom/src/commands/repair/**; loom-hooks/**; loom/src/utils.rs; loom/src/fs/permissions/state_root.rs; loom/src/fs/permissions/constants.rs; loom/src/fs/permissions/approved.rs; loom/src/fs/permissions/sync/tests.rs; loom/src/fs/permissions/tests/constants_tests.rs; loom/src/fs/permissions/tests/sync_read_deny_tests.rs; loom/src/fs/knowledge/catalog/prose.rs; loom/src/fs/knowledge/chunker/references.rs; loom/src/fs/knowledge/tests/chunker.rs; loom/src/git/worktree/settings.rs; loom/src/git/worktree/main_identity.rs; loom/src/git/worktree/main_identity_tests.rs; loom/src/git/worktree/operations.rs; loom/src/git/worktree/tests_settings.rs; loom/src/git/cleanup/worktree.rs; loom/src/git/cleanup/tests_cleanup_ownership.rs; loom/src/git/hooks/tests.rs; loom/src/git/stage_commit/checks.rs; loom/src/commands/init/execute.rs; loom/src/commands/init/plan_setup.rs; loom/src/commands/clean/mod.rs; loom/src/commands/common/mod.rs; loom/src/commands/hook/relay.rs; loom/src/commands/hook/tests_pre_compact.rs; loom/src/commands/memory/handlers/work_dir.rs; loom/src/cli/dispatch_admin.rs; loom/src/completions/dynamic/sessions.rs; loom/src/completions/dynamic/stages.rs; loom/src/context/refresh/source_graph.rs; loom/src/skills/project/scan.rs; loom/src/plan_session/guard/search.rs; loom/src/verify/criteria/confine_protected.rs; loom/src/plan/amendment.rs; loom/src/plan/schema/validation/v2_lints/sandbox_capability.rs; loom/src/models/stage/sandbox_config.rs; loom/src/handoff/completion/content.rs; loom/src/handoff/completion/content_tests.rs; loom/src/native_worker/prompt.rs; loom/src/native_worker/protocol/wire.rs; loom/src/native_worker/protocol/wire_tests.rs; loom/src/orchestrator/adjudication/prompt/execution_site.rs; loom/src/orchestrator/adjudication/prompt/sources.rs; loom/src/orchestrator/terminal/tmux/viewer.rs; loom/src/orchestrator/core/coherence_tests.rs; loom/src/orchestrator/core/session_adoption_tests.rs; loom/src/orchestrator/core/verdict_apply_tests.rs; loom/src/orchestrator/core/verdict_apply_held_tests.rs; loom/src/orchestrator/core/provision_gate_pin_tests.rs; loom/src/orchestrator/core/event_handler/stalled_judge_tests.rs; loom/src/orchestrator/core/verdict_completion/tests.rs; loom/tests/integration/hooks_git_add_guard.rs; loom/tests/integration/hooks_poll_guard.rs; agents/loom-codex-forwarder.md; scripts/retrieval-ab; .gitignore; loom/.gitignore | common.md | doc/plans/briefs/code-quality-remediation/removals/s1-dot-work-layout.md |

        A unit may rewrite import lines and call sites of a symbol it renames or deletes in any file, and those lines only; it lists each file outside its row in its report, and each brief names the files so that no two units of a wave name the same one. A test file follows the code it tests. Items that turned out to be current behaviour under a legacy name are renamed and kept, as their briefs state: MergeState::Unknown stays, legacy_disposition becomes disposition_of_ending, RelayMode::Legacy becomes RelayMode::NoScratch and LEGACY_REFUSAL becomes NO_SCRATCH_REFUSAL with their messages unchanged, migrate_inert_write_denies and the strip_write_rule it calls stay, and no_session_recovery stays because completion uses it. C3c also edits loom/src/orchestrator/session_registry.rs, which C2 finished in wave 1, and C3b removes the BaseConflict arms under loom/src/relay, which it owns. The web client keeps its baseconflict entry until the web stage, which follows this one, drops it: the parity test only requires that the client lists every variant the daemon has. The verify re-export of save_stage is left for the layering stage, which moves that module. CLAUDE.md.template is 6 bytes under its byte ceiling (loom/src/orchestrator/signals/tests_size.rs); G1's rule text adds 5.
        INTEGRITY: expected events are TI-decl-rust and TI-assert-rust (the tests of each deleted compatibility path go with it) and TI-edit on loom/src/orchestrator/signals/contract_tests.rs (the contract-writer text now exempts test files from the file cap). Also expected: TI-decl-rust for loom/src/verify/completion/knowledge.rs test a_missing_session_baseline_recovers_only_from_a_trusted_ancestor (its subject recover is deleted); TI-assert-rust for loom/src/fs/permissions/settings/tests/hook_detection.rs test_settings_json_has_hooks (a top-level ~/.claude/hooks script is no longer loom-owned), loom/src/orchestrator/adjudication/prompt/tests.rs build_tells_the_session_how_to_record_the_verdict and the verdict.json assertion in loom/src/orchestrator/signals/adjudication.rs (the briefing names only the scratch draft path), loom/src/relay/tests_matrix.rs matches_the_full_six_by_nine_writer_matrix (renamed matches_the_full_five_by_nine_writer_matrix, length 54 to 45), loom/src/plan/parser/validation.rs test_parse_metadata_retired_field_guidance (it asserts the guidance paired to each retired field) and the tests renamed in loom/src/fs/knowledge/tests_dir.rs and loom/src/commands/knowledge/tests_sync.rs; TI-edit for loom/src/fs/stage_request/tests/spool.rs blank_lines_are_ignored_not_counted_malformed (its spool line becomes a QueuedRequest) and the relay-mode test renames in loom/src/commands/stage/merge/relay.rs, loom/src/commands/stage/tests/complete.rs and loom/src/commands/subagents/native_cli_tests.rs. File them in ONE loom stage dispute-integrity removals, reason "tests of removed compatibility code are removed with it and the size rule exempts test files (plan Decisions 1 and 4)". The size ledger only loses rows.
        AFTER THE WAVES: cargo fmt --manifest-path loom/Cargo.toml --all; run LOOM_LEDGER_TIGHTEN=1 cargo test --manifest-path loom/Cargo.toml --test maintainability so the ledger rows of code this stage shrank or moved are lowered before the gate, and stage loom/maintainability-baseline.txt with the change (the new rule makes nine test-file rows stale, and the after_stage check requires that none of the nine remains: src/fs/work_dir/tests.rs, src/orchestrator/signals/tests.rs, src/orchestrator/signals/tests_cache.rs, src/plan/schema/tests/validation_tests.rs, src/plan/tests/amendment.rs, src/sandbox/settings/tests.rs, src/commands/repair/tests.rs, tests/adjudication_e2e.rs, tests/integration/plan_verify.rs); bash loom-hooks/tests/run-all.sh from a shell without LOOM_ variables; run the macOS cross-clippy recipe of Decision 12 and fix each finding in a macOS-gated file by gating or moving the item; spawn ONE loom-software-engineer with any failing test output (it runs alone and may edit any file of the stage); then one loom check removals beside the review rounds. One reviewer reads the .work removal with the security-audit skill: every deny rule that named the old directory, and every hook that resolved it.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), every macOS-gated file changed (Decision 12) and a stale-knowledge note for each knowledge section or README passage that describes a removed path, flag or command; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "loom/src/**"
        - "loom/tests/**"
        - "loom/maintainability-baseline.txt"
        - "loom-hooks/**"
        - "agents/**"
        - "CLAUDE.md.template"
        - "AGENTS.md.template"
        - "CONTRIBUTING.md"
        - "scripts/retrieval-ab"
        - ".gitignore"
        - "loom/.gitignore"
        - "skills/loom-usage/SKILL.md"
        - "skills/loom-plan-writer/references/plan-template.md"
        - "skills/loom-plan-writer/references/bookend-stages.md"
      before_stage:
        - command: 'rg -q ''V1Fallback|ParsedHandoff|as_v1|load_and_parse_handoff'' loom/src loom/tests'
          description: "the version 1 handoff fallback is still present"
      after_stage:
        - command: "test ! -e loom/src/fs/worktree_files && test ! -e loom/src/fs/safe_write.rs && test ! -e loom/src/daemon/server/dispute_store.rs && test ! -e loom/src/commands/status/merge_status.rs"
          description: "the dead modules are deleted"
        - command: '! rg -q ''V1Fallback|ParsedHandoff|as_v1|load_and_parse_handoff'' loom/src loom/tests'
          description: "the version 1 handoff fallback is gone"
        - command: '! rg -q --glob ''*.rs'' ''legacy_disposition|RelayMode::Legacy|LEGACY_REFUSAL|load_uncontrolled_groups|verdict_draft_file|VERDICT_DRAFT_FILENAME'' loom/src loom/tests'
          description: "the renamed and deleted relay, host-verify and adjudication-draft items have no use left"
        - command: '! rg -q --glob ''*.rs'' ''BaseConflict|base_conflict|cleanup_base_branch|cleanup_all_base_branches|base_branch_exists'' loom/src loom/tests'
          description: "the BaseConflict session type and the loom/_base cleanup are gone"
        - command: '! rg -q --glob ''*.rs'' ''Layout::Legacy|LEGACY_WORK_DIR|LEGACY_LAYOUT'' loom/src loom/tests'
          description: "the legacy layout types and constants are gone"
        - command: '! rg -q ''max_skill_recommendations|removed_context_budget|legacy_tracking_key|migrate_legacy_trust|LEGACY_TOP_LEVEL_HOOKS|prune_legacy_permission_grants|KnowledgeLayout|RecoverBaseline|recover_baseline|read_auth_token|refresh_index_if_hierarchical|upgrade_flat_layout|check_migration'' loom/src loom/tests'
          description: "no compatibility or dead symbol of this stage is left"
        - command: '! rg -q ''^file (src/fs/work_dir/tests[.]rs|src/orchestrator/signals/tests[.]rs|src/orchestrator/signals/tests_cache[.]rs|src/plan/schema/tests/validation_tests[.]rs|src/plan/tests/amendment[.]rs|src/sandbox/settings/tests[.]rs|src/commands/repair/tests[.]rs|tests/)'' loom/maintainability-baseline.txt'
          description: "the ledger holds no file row of a test path"
      wiring:
        - source: "loom/tests/maintainability/baseline.rs"
          pattern: "is_test_path"
          literal: true
          description: "the ledger gate drops the file row of a test path"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml --all-targets"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::work_dir::"
          timeout_secs: 1200
        - "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::"
        - "cargo test --manifest-path loom/Cargo.toml --lib handoff::"
        - "cargo test --manifest-path loom/Cargo.toml --lib fs::permissions::"
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - "cargo test --manifest-path loom/Cargo.toml --test ledger_hook_contracts"
        - "cargo test --manifest-path loom/Cargo.toml --test software_developer_contracts"
        - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::contract::"
        - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size"
        - "cargo test --manifest-path loom/Cargo.toml --lib assets::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan::parser::"
        - "cargo test --manifest-path loom/Cargo.toml --lib fs::knowledge::"
        - "cargo test --manifest-path loom/Cargo.toml --lib commands::knowledge::"
        - "cargo test --manifest-path loom/Cargo.toml --lib verify::completion::"
        - "cargo test --manifest-path loom/Cargo.toml --lib fs::memory::"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      contracts:
        - id: test-path-predicate-is-structural
          file: loom/tests/maintainability_policy_contracts.rs
          scenario: "is_test_path for src/a/tests.rs, src/a/b_tests.rs, src/a/tests_x/y.rs, src/a/tests/fixture.rs, src/test_git/repo.rs, src/verify/impact_tests/failure_tests.rs and tests/e2e/x.rs, then for src/testrun/adapters/jest.rs, src/testrun/adapters/go_test.rs, src/verify/impact_tests/failure.rs, src/verify/criteria/zero_tests.rs, src/attestation.rs, src/contest.rs, src/native_worker/testkit/seed.rs and build/assets.rs"
          rejects: "a substring match on the word test, which exempts src/testrun and attestation.rs from the file cap"
        - id: test-files-have-no-length-cap
          file: loom/tests/maintainability_policy_contracts.rs
          scenario: "a TempDir crate root holding only src/big.rs and src/big_tests.rs, 450 lines each, where big_tests.rs has one 60-line function; over_limit on that root"
          rejects: "a scanner that still reports src/big_tests.rs as a file over the cap, or one that skips test files whole and loses the 60-line function"
        - id: legacy-dot-work-is-ignored
          file: loom/tests/removals_contracts.rs
          scenario: "two TempDir git repositories, one with .work/config.toml and empty .work/stages, .work/sessions and .work/signals, one with no state directory; loom status run in each with the same environment"
          rejects: "a discovery that still adopts .work as the state root, so the two runs differ in exit status or stderr"

    - id: layering
      name: "Module layering: shims, upward imports, stage persistence"
      summary: "Re-export shims are deleted, nothing below the CLI imports the commands module any more, stage persistence lives in fs, and models, fs and git no longer import verify."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "loom"
      dependencies: ["removals"]
      description: |
        Build stage 2 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read its Decisions 7, 8 and 12 and doc/plans/briefs/code-quality-remediation/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is loom/; brief paths are repo-relative.
        PUBLIC SURFACE (the contract session writes tests/layering_contracts.rs from this text; that file reads the text of src/ through env!("CARGO_MANIFEST_DIR")):
        - A production file is a .rs file under src/ that is not a test path (any path component equal to tests, or a file stem equal to tests, starting with tests_ or test_, or ending with _tests or _test; directory names other than tests are not tested for the prefix and suffix rules, so src/orchestrator/signals/tests_dependency_harness/packs.rs is a production file until C3 moves it into tests_dependency_harness/tests/). This definition is local to the contract and wider than the size gate's on purpose: it skips the nine test-runner adapters named *_test.rs, whose inline tests reference crate::plan. A line whose first non-blank characters are // is ignored. A reference to module M is the text crate::M:: or crate::M; or the name M as an item of a use crate::{...} group. A use statement runs from use to its ; and may span lines, so the scans read statements, not lines; a group item is a name at depth one of use crate::{...}, ending at ::, a comma, { or }; a // line inside a statement is ignored.
        - After this stage no production file outside src/commands, src/cli, src/main.rs and src/lib.rs references commands; no production file under src/models, src/fs or src/git references verify; no production file under src/testrun references plan.
        - loom::fs::stage_store::{load_stage, save_stage, update_stage, list_all_stages} and loom::stage_state::transition_stage are public, with the signatures those functions have today under loom::verify::transitions. src/verify/transitions does not exist, and no line of src/verify/mod.rs contains transitions, stage_store, stage_state, load_stage, save_stage or list_all_stages.
        - loom::git::tool_artifacts, loom::parser::shell_lex and loom::models::levels::compute_all_levels exist; src/verify/tool_artifacts.rs and src/plan/schema/validation/shell_lex.rs do not.
        - These files do not exist: src/commands/subagents/ledger.rs, src/commands/subagents/resolve.rs, src/commands/usage/codex_discovery.rs, src/fs/stage_request/types.rs, src/commands/stage/criterion_output.rs, src/commands/status/data.rs, src/commands/status/render/attention_model.rs, src/commands/stage/contracts/freeze/prepared.rs, src/commands/run/graph_loader.rs, src/verify/criteria/environment.rs, src/commands/stage/complete_verification_v2.rs, src/status/merge_status.rs, src/daemon/server/contracts.rs, src/daemon/server/control_block.rs, src/daemon/server/dispute.rs, src/daemon/server/dispute_kinds.rs.
        - No moved item keeps a second path. In production files under src/verify, src/commands and src/daemon, no use statement that starts with pub, pub(crate) or pub(super) names FailureKind, ImpactFailure, IntegrityEvent, EventKind, Finding, OpenFinding, RulingKind, StageRequest, tool_artifacts or shell_lex as a whole word. A private use is allowed. The re-exports that stay re-export from the item's own submodule or name other items, and none sits in a statement this scan reads and rejects: pub use types::{QueuedRequest, StageRequest} in src/stage_service/mod.rs, the pub use lines of src/fs/stage_store/mod.rs and src/stage_state/mod.rs, pub(crate) use unmerged::{...} in src/git/branch/mod.rs, pub use install::execute_in_agent_dir in src/skills/keyword_index.rs and pub use failure::check_failure_id in src/verify/impact_tests.rs.
        WAVES, in sequence, because each rewrites imports across the tree: (1) codex unit C1. (2) codex unit C2. (3) one codex unit on Part A of the C3 brief, and S1 as loom-software-engineer, together. (4) a second codex unit on Part B of the C3 brief, on the tree Part A left. Codex units run gpt-6.2-sol at effort high. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else. Compile the tree (cargo build --all-targets) after each wave before starting the next.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | C1 | Stage persistence to fs::stage_store and stage_state, levels to models | codex sol | src/verify/transitions/**; src/fs/stage_store/**; src/stage_state/**; src/models/levels.rs; src/plan/graph/**; src/verify/mod.rs; src/lib.rs | common.md | doc/plans/briefs/code-quality-remediation/layering/c1-stage-store.md |
        | C2 | tool_artifacts to git, the shell lexer to parser, shim files deleted | codex sol | src/verify/tool_artifacts.rs; src/git/tool_artifacts.rs; src/plan/schema/validation/shell_lex.rs; src/parser/shell_lex.rs; src/commands/subagents/ledger.rs; src/commands/subagents/resolve.rs; src/commands/usage/codex_discovery.rs; src/commands/status/**; src/commands/status.rs; src/status/**; src/fs/stage_request/**; src/commands/run/graph_loader.rs; src/verify/criteria/environment.rs; src/verify/criteria/mod.rs; src/commands/stage/criterion_output.rs; src/commands/stage/complete_verification.rs; src/commands/stage/complete_verification_v2.rs; src/commands/stage/complete_verification_v2_tests.rs; src/commands/stage/contracts/freeze.rs; src/commands/stage/contracts/freeze/prepared.rs; src/plan/schema/validation.rs | common.md | doc/plans/briefs/code-quality-remediation/layering/c2-shims-and-leaf-moves.md |
        | C3 | Items lower modules import from commands (Part A, then Part B of its brief) | codex sol | src/commands/stage/admin_proof.rs; src/fs/admin_proof.rs; src/commands/stage/native_gate.rs; src/native_worker/gate.rs; src/native_worker/gate_tests.rs; src/commands/common/**; src/utils.rs; src/utils/**; src/agent_state/**; src/commands/subagents/classify.rs; src/commands/subagents/classify/**; src/commands/stage/acceptance_runner.rs; src/commands/stage/acceptance_runner_tests.rs; src/host_verify/wait_report.rs; src/orchestrator/signals/tests_dependency_harness/**; src/commands/plan/verify/**; src/plan_check/**; src/commands/run/sandbox_preflight.rs; src/sandbox/prerequisites.rs; src/fs/state_dir.rs; src/commands/clean/**; src/git/branch/**; src/commands/skill_index.rs; src/commands/skill_index/**; src/skills/**; src/commands/self_update/**; src/update_check/**; src/main.rs; src/assets/install.rs; src/fs/admin_proof_tests.rs; src/commands/stage/tests/admin_proof.rs; src/commands/stage/native_gate_tests.rs; src/orchestrator/signals/tests_dependency_harness.rs; src/commands/plan/verify.rs; src/verify/completion/guidance.rs; src/verify/completion/guidance_tests.rs | common.md | doc/plans/briefs/code-quality-remediation/layering/c3-items-below-commands.md |
        | S1 | Dispute payload types to models; daemon adapters deleted | sonnet | src/models/dispute.rs; src/models/dispute_tests.rs; src/models/review.rs; src/models/integrity.rs; src/models/impact.rs; src/models/impact_failure_tests.rs; src/verify/impact_tests/**; src/verify/integrity/mod.rs; src/verify/review/report.rs; src/verify/review/store.rs; src/daemon/**; src/stage_service/**; src/orchestrator/core/inbox_drain/**; tests/completion_gates_contracts.rs; tests/integrity_noise_contracts.rs; tests/adjudication_e2e/kinds.rs; tests/usage_evidence_contracts/support.rs; src/verify/impact_tests.rs | common.md | doc/plans/briefs/code-quality-remediation/layering/s1-dispute-types-and-daemon-adapters.md |

        Each unit also edits the mod declarations its moves require in parent module files (lib.rs and mod.rs files) and, in every file of the tree, the import lines, in-line paths and comment lines that name its moved or deleted items, and those lines only. C3 and S1 meet in one file: S1 alone edits src/orchestrator/core/inbox_drain/commit.rs, including its call of the test seed helper that C3 moves to crate::native_worker::gate::tests::seed_active_worker; C3 never touches inbox_drain. The four daemon adapter files are deleted: callers use the stage_service handlers and stage_service::Response, and src/daemon/server/stage_control.rs converts with .map(Into::into). FailureKind and EventKind move with the types that embed them. update_check::run_refresh takes its version fetcher as an argument, supplied from src/main.rs, so update_check no longer imports commands. A moved function that has a ledger row is brought under the limit in the same change (parse_skill_triggers, 80 lines, on its way to src/skills/keyword_index.rs), because the ledger cannot follow a path.
        INTEGRITY: import paths change in test files and no assertion does; no event is expected. A lost assertion is a defect to revert.
        AFTER THE WAVES: cargo fmt --all; run LOOM_LEDGER_TIGHTEN=1 cargo test --test maintainability so the ledger rows of code this stage shrank or moved are lowered before the gate, and stage maintainability-baseline.txt with the change; run the macOS cross-clippy recipe of Decision 12 and fix each finding in a macOS-gated file by gating or moving the item; spawn ONE loom-software-engineer with any failing test output; one loom check layering beside the review rounds. The contract moved-items-have-one-home rejects a pub use alias at an old path; the reviewer also confirms that no type alias, wrapper function or `pub mod` stub was added to keep an old path callable, and that every doc comment moved by a unit still resolves (the RUSTDOCFLAGS gate).
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), every macOS-gated file whose imports changed (Decision 12) and a stale-knowledge note per knowledge section that names a moved path; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "src/**"
        - "tests/**"
        - "maintainability-baseline.txt"
      acceptance:
        - command: "cargo build --all-targets"
          timeout_secs: 1800
        - command: "cargo test --lib fs::"
          timeout_secs: 1200
        - command: "cargo test --lib git::"
          timeout_secs: 1200
        - "cargo test --lib models::"
        - "cargo test --lib stage_service::"
        - "cargo test --lib parser::"
        - "cargo test --lib plan_check::"
        - "cargo test --lib skills::"
        - "cargo test --lib native_worker::gate"
        - "cargo test --lib stage_state::"
        - "cargo test --lib update_check::"
        - "cargo test --lib sandbox::prerequisites::"
        - "cargo test --lib agent_state::"
        - "cargo test --lib verify::integrity::"
        - "cargo test --lib verify::review::"
        - command: "cargo test --lib orchestrator::adjudication::"
          timeout_secs: 900
        - "cargo test --lib orchestrator::core::inbox_drain::"
        - "cargo test --lib status::"
        - "cargo test --lib commands::clean::"
        - command: "cargo test --lib verify::impact_tests::"
          timeout_secs: 900
        - "cargo test --test maintainability"
        - command: "cargo clippy --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps"
          timeout_secs: 1800
      contracts:
        - id: only-cli-and-commands-import-commands
          file: tests/layering_contracts.rs
          scenario: "walks src/ and lists every production file outside src/commands, src/cli, src/main.rs and src/lib.rs that references the commands module, in the single-path and the grouped use form"
          rejects: "a move that leaves the item in commands behind a re-export, or misses an importer in daemon, orchestrator, status, host_verify, plan_server, assets or update_check"
        - id: models-fs-git-do-not-import-verify
          file: tests/layering_contracts.rs
          scenario: "walks src/models, src/fs and src/git and lists every production file that references the verify module"
          rejects: "moving stage persistence but leaving models::dispute importing verify types, or git importing verify::tool_artifacts"
        - id: testrun-does-not-import-plan
          file: tests/layering_contracts.rs
          scenario: "walks src/testrun and lists every production file that references the plan module"
          rejects: "a shell lexer left under plan::schema::validation with testrun importing it"
        - id: stage-persistence-lives-in-fs
          file: tests/layering_contracts.rs
          scenario: "names loom::fs::stage_store::load_stage and loom::stage_state::transition_stage as function items, then reads src/verify/mod.rs and checks src/verify/transitions is absent"
          rejects: "a rename that keeps pub use aliases under verify, so both paths stay importable"
        - id: re-export-shims-are-gone
          file: tests/layering_contracts.rs
          scenario: "checks each shim path named in the stage description against the file system"
          rejects: "importers repointed while the shim file stays, ready to be imported again"
        - id: moved-items-have-one-home
          file: tests/layering_contracts.rs
          scenario: "walks production files under src/verify, src/commands and src/daemon, reads each use statement from use to its semicolon, and lists every statement that starts with pub, pub(crate) or pub(super) and names FailureKind, ImpactFailure, IntegrityEvent, EventKind, Finding, OpenFinding, RulingKind, StageRequest, tool_artifacts or shell_lex; then reads src/verify/mod.rs and lists every line containing transitions, stage_store, stage_state, load_stage, save_stage or list_all_stages"
          rejects: "importers repointed while a pub use alias keeps the old path importable, such as pub use crate::fs::stage_store::{load_stage, save_stage} in verify/mod.rs or pub use crate::models::impact::ImpactFailure in verify/impact_tests.rs"

    - id: plan-server
      name: "Planning server: typed services and one HTTP helper set"
      summary: "The planning server reaches its services through typed fields in place of a TypeId map, the guidance slot and the sink trait are gone, and the shared web server waits for connections instead of polling every 50 ms."
      stage_type: standard
      skills: ["loom-rust", "loom-concurrency"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "loom"
      dependencies: ["layering"]
      description: |
        Build stage 3 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read its Decision 9 and doc/plans/briefs/code-quality-remediation/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is loom/; brief paths are repo-relative. This stage does not edit anything under src/plan_session, and it leaves the tmux call of src/plan_server/pressure/driver/step.rs to the orchestrator-core stage, which follows it.
        PUBLIC SURFACE (crate-internal; the contract session writes src/plan_server/services_contract_tests.rs from this text and adds #[cfg(test)] mod services_contract_tests; to src/plan_server/mod.rs):
        - crate::plan_server::services::Slot<T: ?Sized>: Slot::new() -> Self, set(&self, value: Arc<T>) -> bool (false and no change when a value is already set), get(&self) -> Option<Arc<T>>, get_or_init(&self, init: impl FnOnce() -> Arc<T>) -> Arc<T>, and #[cfg(test)] replace(&self, value: Arc<T>).
        - crate::plan_server::services::Services, reached as PlanContext::services(&self) -> &Services. Services built with the context have accessors that return a reference and never fail: run_jobs(), dashboard(), pressure_running(), leases(), catalogue(), board(), chat_state(), validation(). Services installed later have accessors returning Option<Arc<_>>: text_store(), search(), concept(), review(), bridge(), rebuilds(), pressure_runs(), settle_queue(), guidance(), web_fetch(); each has a setter set_<accessor>(Arc<_>) -> bool, and web_fetch has web_fetch_or_init(init). Two stop guards sit in slots driver_stop and poller_stop (set_driver_stop, set_poller_stop); they are the first fields of Services, so they drop before the bridge and the rebuild service. Services::begin_install(&self) -> bool returns true on the first call for a context and false after; routes::install_all calls it first and returns when it is false. Test-only, under #[cfg(test)]: replace_rebuilds(&self, Arc<Rebuilds>), and keep<T>(&self, Arc<T>) with kept<T>(&self) -> Option<Arc<T>>, a place where a test hangs a fixture that its own route handler reads back; production code has no type-keyed store.
        - #[cfg(test)] PlanContext::for_test(root: &Path) -> Arc<PlanContext>: a context over an empty planning root (it wraps PlanContext::new) with nothing installed.
        - src/plan_server/extensions.rs does not exist after this stage.
        FOUNDATION (S1, before the codex wave): src/plan_server/services.rs with Slot and Services, the accessors and setters above, begin_install and its gate at the top of routes::install_all, PlanContext::for_test, ApiRequest.ctx as &Arc<PlanContext>, and the visibility-only edits the accessors need in files the codex units own afterwards (ChatState, Board, Catalogue::new, SettleQueue, Dashboard and their modules; S1's brief lists each line). Extensions stays until the wave has moved every consumer. S1 proves the foundation with cargo check --lib; test files compile again once the wave returned.
        WAVES: (1) S1 foundation. (2) codex units C1a, C1b, C2, C3a and C3b together. (3) S1 again as a fresh spawn: delete extensions.rs, move request.rs onto the reason table C3b left in web_server, repoint the five integration tests and gate_tests.rs, and check with rg that no INSTALL static and no Extensions use is left. Codex units run gpt-6.2-sol at effort high. Territories within a wave are DISJOINT. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | S1 | Services, the context, the request type, the final deletion | sonnet | src/plan_server/services.rs; src/plan_server/services/**; src/plan_server/extensions.rs; src/plan_server/context.rs; src/plan_server/request.rs; src/plan_server/routes.rs; src/plan_server/mod.rs; src/plan_server/gate_tests.rs; src/plan_server/tests/**; tests/plan_chat_operator.rs; tests/plan_chat_operator/**; tests/plan_handoff_operator.rs; tests/planning_guidance_operator.rs; tests/file_mode_contracts.rs; tests/plan_server_contracts.rs | common.md | doc/plans/briefs/code-quality-remediation/plan-server/s1-services.md |
        | C1a | Chat consumers; GuidanceSlot and ChecklistGuidance deleted | codex sol | src/plan_server/chat/** | common.md | doc/plans/briefs/code-quality-remediation/plan-server/c1a-chat.md |
        | C1b | Guidance, commands, concept and review consumers | codex sol | src/plan_server/guidance/**; src/plan_server/commands/**; src/plan_server/concept/**; src/plan_server/review/** | common.md | doc/plans/briefs/code-quality-remediation/plan-server/c1b-guidance-and-review.md |
        | C2 | Files, search, summaries, trace and web-fetch consumers; RebuildingSink replaced | codex sol | src/plan_server/files/**; src/plan_server/search/**; src/plan_server/summaries/**; src/plan_server/trace/**; src/plan_server/web_fetch/**; src/plan_server/uploads/** | common.md | doc/plans/briefs/code-quality-remediation/plan-server/c2-files-and-summaries.md |
        | C3a | Run and pressure consumers; the two INSTALL statics | codex sol | src/plan_server/run/**; src/plan_server/pressure/** | common.md | doc/plans/briefs/code-quality-remediation/plan-server/c3a-run-and-pressure.md |
        | C3b | HTTP helpers, the accept loop and its wake | codex sol | src/web_server/**; src/commands/status/web/**; src/plan_server/ws/**; src/plan_server/router.rs; src/plan_server/worker_owner.rs | common.md | doc/plans/briefs/code-quality-remediation/plan-server/c3b-http-and-accept.md |

        The accept loop keeps its non-blocking listener and waits in poll with a 1 s backstop; web_server::wake(local) makes a loopback connection, called from Workers::stop, the Workers::launch failure branch and the status-web interrupt closure. A test that stores the running flag with no wake still stops within the backstop, and a test-only counter of idle accept returns proves the loop parks in poll: it stays at most 1 over 600 ms of silence, where the 50 ms sleep reaches about 12. The log lines and refusal bodies of the shared server code say "web server" where they said "dashboard", since the planning server emits them too; no test pins the old text. C1a and C1b compile against each other through the two names their briefs pin (guidance::provider and chat::install_with), so the library may not compile until both have returned. The hub fan-out of the two servers and the three Host checks stay: the hubs hold different structures, and each check is pinned by a test or guards a separate entry.
        INTEGRITY: expected events are TI-decl-rust and TI-assert-rust for tests whose subject is deleted: five tests of GuidanceSlot and ChecklistGuidance in src/plan_server/chat/guidance/tests.rs, chat/tests_dispatch/start.rs::a_start_with_an_id_the_checklist_does_not_offer_is_refused_by_the_provider (it relies on the default ChecklistGuidance refusing an id), gate_tests::extensions_hold_one_value_per_type, the Arc::ptr_eq assertion of run/dashboard/tests.rs::two_calls_reuse_child_and_installation, and the guidance/tests/install.rs test, renamed provider_is_the_one_chat_and_the_brief_route_share, which loses its assertions on the state before installation; the C1a, C3a and S1 briefs name each. File them in ONE loom stage dispute-integrity plan-server, reason "the tested types are deleted; one dashboard and one provider per context are structural (plan stage 3)". Test setup that built a PlanContext by hand moves to PlanContext::for_test; any other changed assertion is a defect to revert.
        AFTER THE WAVES: cargo fmt --all; run LOOM_LEDGER_TIGHTEN=1 cargo test --test maintainability and confirm it leaves maintainability-baseline.txt unchanged (the ledger holds no row for a file of this stage, and the stage running beside this one, confinement, owns the ledger file; a changed ledger here means a unit edited a file outside its row, which is reverted); once every wave has returned, run cargo build --all-targets and then cargo test --lib plan_server::services_contract_tests (the contract file is frozen and fails to compile until the last unit that creates what it names has returned); spawn ONE loom-software-engineer with any failing test output; one loom check plan-server beside the review rounds. One reviewer uses the loom-concurrency skill on the order in which services are set while request threads read them, on worker shutdown order (the stop guards drop before the bridge and the rebuild service) and on the accept loop's wake.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too) and stale-knowledge notes for the knowledge sections that describe extensions (architecture/plan-server.md and the planning topics that cite it); NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "src/plan_server/**"
        - "src/web_server/**"
        - "src/commands/status/web/**"
        - "tests/plan_chat_operator.rs"
        - "tests/plan_chat_operator/**"
        - "tests/plan_handoff_operator.rs"
        - "tests/planning_guidance_operator.rs"
        - "tests/file_mode_contracts.rs"
        - "tests/plan_server_contracts.rs"
      acceptance:
        - command: "cargo build --all-targets"
          timeout_secs: 1800
        - command: "cargo test --lib plan_server::"
          timeout_secs: 1800
        - "cargo test --lib web_server::"
        - "cargo test --lib web_server::serve::tests::accept_loop"
        - command: "cargo test --lib commands::status::web::"
          timeout_secs: 900
        - "cargo test --test maintainability"
        - command: "cargo clippy --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps"
          timeout_secs: 1800
      wiring:
        - source: "src/plan_server/routes.rs"
          pattern: "services().begin_install()"
          literal: true
          description: "install_all claims the context before any installer starts a worker"
      contracts:
        - id: second-set-is-refused
          file: src/plan_server/services_contract_tests.rs
          test: plan_server::services_contract_tests::second_set_is_refused
          scenario: "a Slot<u32> set with Arc::new(1), then set with Arc::new(2); the two return values and the value get returns"
          rejects: "a slot that overwrites like the HashMap insert it replaces, swapping a service under threads that hold the first"
        - id: fresh-context-has-plain-services
          file: src/plan_server/services_contract_tests.rs
          test: plan_server::services_contract_tests::fresh_context_has_plain_services
          scenario: "PlanContext::for_test over a TempDir; calls run_jobs(), dashboard() and validation(), then search(), bridge() and text_store()"
          rejects: "plain services still installed on first use, so a request that arrives before install panics or locks a process-wide mutex"
        - id: install-runs-once-per-context
          file: src/plan_server/services_contract_tests.rs
          test: plan_server::services_contract_tests::install_runs_once_per_context
          scenario: "PlanContext::for_test over a TempDir; services().begin_install() called twice; the two return values"
          rejects: "an install_all with no once-per-context gate, so a second install starts a second chat driver, recovery thread and quota poller for services the refusing setters never store"

    - id: orchestrator-core
      name: "Orchestrator core: plain methods, tick state, typed errors"
      summary: "The orchestrator's four single-implementation traits become plain methods, per-stage scheduling memory is cleared when a stage starts again, each tick stops repeating git and file work, and --no-cache and completion errors travel as values."
      stage_type: standard
      skills: ["loom-rust", "loom-concurrency"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "loom"
      dependencies: ["plan-server", "confinement"]
      description: |
        Build stage 4 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read its Decision 5 and doc/plans/briefs/code-quality-remediation/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is loom/; brief paths are repo-relative. This stage does not edit src/orchestrator/terminal/launch, src/orchestrator/signals or src/plan_session/sandbox. It follows the confinement stage, so src/verify/criteria is as that stage left it.
        PUBLIC SURFACE (crate-internal; the contract session writes the four contract files from this text):
        - crate::verify::completion::CompletionFailure { AcceptanceFailed { stage_id: String, failed: String }, GoalBackwardFailed { stage_id: String, gaps: String } } implementing Display and std::error::Error. Display of AcceptanceFailed is "Acceptance criteria failed for stage '<stage_id>': <failed>"; of GoalBackwardFailed, "Goal-backward verification failed for stage '<stage_id>'<gaps>". CompletionFailure::find(error: &anyhow::Error) -> Option<&CompletionFailure> walks error.chain().
        - crate::orchestrator::core::tick_state::{TickStates, SkipReason::{DependencyRefusal, SchedulingError, QueuedWriteback, TargetGuardRecord}}: TickStates::default(), first_merge_retry(&mut self, stage_id: &str) -> bool (true the first time for a stage), first_skip_log(&mut self, stage_id: &str, reason: SkipReason) -> bool (true the first time for that stage and reason), forget_stage(&mut self, stage_id: &str) (clears both for the stage).
        - crate::orchestrator::terminal::tmux::TmuxBackend gains #[cfg(test)] with_tmux_probe(self, probe: fn() -> bool) -> Self, and its spawn refuses with exactly TMUX_MISSING_MESSAGE before any launch file is written when the probe returns false. The existing tests of SessionBackend in src/orchestrator/terminal/backend/tests.rs show how a spawn is set up; SessionBackend does not exist after this stage.
        - crate::orchestrator::terminal::tmux::tmux_control_command_at(program: &std::ffi::OsStr, args: &[&str]) -> Command builds what tmux_control_command builds for another tmux program path; tmux_control_command(args) calls it with tmux. The pressure driver runs its injectable Tools tmux path through it.
        - crate::commands::stage::acceptance_runner::cache_policy_for(no_cache: bool) -> Option<CachePolicy>: Some(CachePolicy::Refresh) for true, None for false; it never reads or writes the process environment. The policy reaches the acceptance criteria and the contract run of loom check, and the acceptance criteria, the contract run and the impact-test run of completion, on the local path and in the host job. An explicit --no-cache wins over LOOM_ACCEPTANCE_CACHE=0; a trial run and a merge resolver's check keep their bypass.
        - crate::commands::stage::acceptance_runner::requested_policy(no_cache: bool, env: CachePolicy) -> CachePolicy: Refresh when no_cache, else env; it reads no environment itself (callers pass CachePolicy::from_env()).
        - crate::relay::payload::HostJobRequest carries pub cache: CachePolicy in place of no_cache: bool; CachePolicy serializes as "use", "refresh" or "bypass", and a payload that names no_cache is refused (deny_unknown_fields).
        WAVES: before wave 1 the orchestrator changes run_tmux_control in src/orchestrator/terminal/tmux/mod.rs from pub(super) to pub(crate), so P1 compiles beside C2. (1) codex units C1, C2 and C3 and P1 as loom-software-engineer, together. (2) codex unit C5, alone, after C1 returned: the host job's cache request becomes a CachePolicy end to end (it edits record literals under src/orchestrator/core and four files C1 owns in wave 1, acceptance_runner.rs, complete.rs, verify_relay.rs and verify_relay_tests.rs; the waves never overlap, so the two rows sharing them is expected and the plan verifier's ownership warnings for those four files are known). (3) one codex unit on Part A of the C4 brief, alone: the four traits become inherent methods across src/orchestrator/core. (4) a second codex unit on Part B of the same brief, alone, on the tree Part A left. Codex units run gpt-6.2-sol at effort high. Territories within a wave are DISJOINT. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else. The two C4 units run in sequence because both rewrite the same files. The frozen contract src/orchestrator/core/tick_state_contract_tests.rs names TickStates, which only the second C4 unit creates, and it is compiled into the library's test target from the start: until that unit returns, cargo check --all-targets, cargo build --all-targets and every cargo test --lib fail on it. The wave 1 units, C5 and the first C4 unit therefore prove their work with cargo check --lib and cargo clippy --lib (C3 also builds the e2e target, P1 the plan_redesign_contracts target, C5 the integration-test targets its brief names) and never create, stub or alias an item to make a contract compile; their test filters run afterwards. Once all waves returned, the main agent runs cargo build --all-targets, then cargo test --lib for the four contract files by name (verify::completion::failure_contract_tests, orchestrator::core::tick_state_contract_tests, orchestrator::terminal::tmux::probe_contract_tests, commands::stage::cache_flag_contract_tests), and only then cargo fmt and the rest of AFTER THE WAVES.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | C1 | Cache policy as a value; typed completion and amendment-cap errors | codex sol | src/commands/stage/complete.rs; src/commands/stage/complete_cache.rs; src/commands/stage/complete_resolved.rs; src/commands/stage/complete_pipeline.rs; src/commands/stage/knowledge_complete.rs; src/commands/stage/acceptance_runner.rs; src/commands/stage/mod.rs; src/commands/stage/tests/complete_knowledge_tests.rs; src/commands/verify.rs; src/commands/verify_relay.rs; src/commands/verify_relay_tests.rs; src/commands/verify_selection.rs; src/cli/dispatch.rs; src/verify/completion/**; src/verify/contracts/completion.rs; src/verify/impact_tests.rs; src/plan/amendment.rs; src/plan/amendment/apply.rs; src/commands/stage/complete_verification_v2_tests.rs; src/commands/stage/contracts/freeze_run_dir_tests.rs; src/host_verify/child.rs; src/host_verify/child_complete.rs; src/host_verify/child_contracts.rs; src/host_verify/child_policy.rs; src/verify/contracts/completion_cache_tests.rs; src/plan/amendment/cap_error_tests.rs | common.md | doc/plans/briefs/code-quality-remediation/orchestrator-core/c1-values-not-globals.md |
        | C2 | SessionBackend folded into TmuxBackend; the pressure driver's tmux call | codex sol | src/plan_server/pressure/driver/step.rs; src/orchestrator/terminal/backend.rs; src/orchestrator/terminal/backend/**; src/orchestrator/terminal/tmux/**; src/orchestrator/terminal/mod.rs; src/orchestrator/terminal/contract_tests.rs; src/orchestrator/mod.rs; src/orchestrator/liveness.rs; src/orchestrator/session_registry.rs; src/orchestrator/tests_session_registry.rs; src/orchestrator/spawner.rs; src/orchestrator/adjudication/session.rs; src/commands/sessions.rs; src/commands/stage/state.rs; src/commands/stage/state/**; src/commands/stage/merge_resolver.rs | common.md | doc/plans/briefs/code-quality-remediation/orchestrator-core/c2-tmux-backend.md |
        | C3 | One OrchestratorConfig builder for the daemon and foreground paths | codex sol | src/daemon/server/orchestrator.rs; src/commands/run/foreground.rs; tests/e2e/** | common.md | doc/plans/briefs/code-quality-remediation/orchestrator-core/c3-config-builders.md |
        | P1 | Planning session: paste Enter, the duplicate tmux runner, owner view name, Flow groups | sonnet | src/plan_session/bridge/**; src/plan_session/tmux_io.rs; src/plan_session/tmux_host.rs; src/plan_session/owner_watch.rs; tests/plan_redesign_contracts.rs | common.md | doc/plans/briefs/code-quality-remediation/orchestrator-core/p1-planning-session.md |
        | C4 | Orchestrator core: inherent methods (Part A of its brief), then TickStates and per-tick work (Part B) | codex sol | src/orchestrator/core/**; src/orchestrator/tick.rs; src/orchestrator/scheduling_report.rs; src/orchestrator/scheduling_report_write_tests.rs; src/orchestrator/tick_cache_tests.rs | common.md | doc/plans/briefs/code-quality-remediation/orchestrator-core/c4-core-methods-and-tick.md |
        | C5 | The host job's cache request as a CachePolicy: relay payload, job record, wait state, reuse and coalescing, host child; also the test files its brief lists, each inside the stage's files | codex sol | src/verify/criteria/cache.rs; src/relay/payload.rs; src/relay/payload_tests.rs; src/host_verify/**; src/commands/stage/acceptance_runner.rs; src/commands/stage/complete.rs; src/commands/stage/complete_relay.rs; src/commands/verify_relay.rs; src/commands/verify_relay_tests.rs; src/commands/stage/contracts.rs; src/orchestrator/core/inbox_drain/**; src/stage_service/contracts.rs; src/git/cleanup/batch.rs | common.md | doc/plans/briefs/code-quality-remediation/orchestrator-core/c5-cache-request.md |

        C2 changes src/orchestrator/core call sites of the spawn wrappers only where its brief lists them, and reports them; the first C4 unit starts after C2 returned. TickStates holds the two suppression sets only; the orchestrator's other per-stage maps stay where they are. P1 renames the OwnerProbe trait of src/plan_session/owner_watch.rs to OwnerWatchProbe.
        INTEGRITY: tests that read the orchestrator's maps directly are rewritten to read TickStates with the same assertions; a dropped assertion is a defect to revert. Expected events: TI-edit and TI-assert in the test files the C5 brief lists, where a host job literal's no_cache becomes cache and an assertion on the boolean becomes an assertion on the policy with the same meaning; TI-edit on src/orchestrator/core/spool_drain_tests.rs (drain_stage_spools takes the synced ids) and on src/plan_session/tmux_io_tests.rs (the long-paste test presses Enter after paste_text). File them in ONE loom stage dispute-integrity orchestrator-core, reason "the host job carries the requested cache policy instead of a boolean, the spool drain takes the ids the graph sync validated, and paste_text no longer presses Enter (plan Decision 5, CQ-09)".
        AFTER THE WAVES: cargo fmt --all; run LOOM_LEDGER_TIGHTEN=1 cargo test --test maintainability so the ledger rows of code this stage shrank or moved are lowered before the gate, and stage maintainability-baseline.txt with the change; spawn ONE loom-software-engineer with any failing test output; one loom check orchestrator-core beside the review rounds. One reviewer uses the loom-concurrency skill on the tick order (what each step may assume the previous step wrote), forget_stage's call sites, the paste Enter's deadline on the driver (no sleep and no thread; a session's next paste waits for its Enter; an ended session drops it), and the cache policy order in job reuse and coalescing under the stage lock (Use < Refresh < Bypass; a resolver's job is Bypass).
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too) and a stale-knowledge note for every knowledge file outside the mistakes files that names a symbol this stage removes or renames (find them with rg -n 'SessionBackend|merge_retry_attempted|spawn_skip_logged|loom-paste-enter|enter_after_paste|AMENDMENT_CAP_ERROR_PREFIX' doc/loom/knowledge; today architecture.md, entry-points.md, entry-points/orchestrator-daemon-and-sessions.md, entry-points/remote-control.md, patterns.md, patterns/orchestrator-daemon-loop.md, patterns/merge-and-recovery.md, architecture/target-guard.md and architecture/planning-session-bridge.md); NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "src/orchestrator/**"
        - "maintainability-baseline.txt"
        - "src/plan_session/bridge/**"
        - "src/plan_session/tmux_io.rs"
        - "src/plan_session/tmux_host.rs"
        - "src/plan_session/owner_watch.rs"
        - "src/plan_server/pressure/driver/step.rs"
        - "src/commands/stage/**"
        - "src/commands/verify.rs"
        - "src/commands/verify_relay.rs"
        - "src/commands/verify_selection.rs"
        - "src/commands/sessions.rs"
        - "src/commands/run/foreground.rs"
        - "src/cli/dispatch.rs"
        - "src/verify/completion/**"
        - "src/commands/verify_relay_tests.rs"
        - "src/verify/contracts/completion.rs"
        - "src/verify/impact_tests.rs"
        - "src/verify/contracts/completion_cache_tests.rs"
        - "src/host_verify/**"
        - "src/relay/payload.rs"
        - "src/relay/payload_tests.rs"
        - "src/verify/criteria/cache.rs"
        - "src/stage_service/contracts.rs"
        - "src/stage_service/contracts_choices_tests.rs"
        - "src/stage_service/dispute_trial_tests.rs"
        - "src/git/cleanup/batch.rs"
        - "src/status/data/contract_testing_tests.rs"
        - "src/status/data/verdict_completion_tests.rs"
        - "src/verify/contracts/trial_admission_contract_tests.rs"
        - "src/verify/contracts/trial_receipt_tests.rs"
        - "src/commands/hook/relay/tests.rs"
        - "src/plan_session/tmux_io_tests.rs"
        - "tests/criteria_authoring_contracts/support.rs"
        - "tests/daemon_completion_contracts.rs"
        - "tests/daemon_completion_contracts/**"
        - "tests/gate_dedup_contracts.rs"
        - "tests/host_verification_contracts.rs"
        - "tests/host_verification_contracts/**"
        - "tests/host_verification_e2e.rs"
        - "tests/integration/relay_dispute_replacement_fixture.rs"
        - "tests/plan_redesign_contracts.rs"
        - "src/plan/amendment.rs"
        - "src/plan/amendment/apply.rs"
        - "src/plan/amendment/cap_error_tests.rs"
        - "src/daemon/server/orchestrator.rs"
        - "tests/e2e/**"
      before_stage:
        - command: "rg -q 'AMENDMENT_CAP_ERROR_PREFIX' src"
          description: "the amendment-cap error is still recognised by a text prefix"
      after_stage:
        - command: "! rg -q 'set_var.{1,2}LOOM_ACCEPTANCE_CACHE' -g '!*_tests.rs' src/cli src/commands"
          description: "no code path writes LOOM_ACCEPTANCE_CACHE into the process"
        - command: "! rg -q 'complete_cache|bypass_acceptance_cache' src"
          description: "the helper that wrote the variable is deleted"
        - command: "! rg -q 'contains.{1,2}(Acceptance criteria|Goal-backward verification) failed' src/commands src/host_verify"
          description: "no consumer classifies a completion failure by its text"
        - command: "! rg -q 'AMENDMENT_CAP_ERROR_PREFIX' src"
          description: "the amendment-cap error is a typed error, not a text prefix"
        - command: "! rg -q 'loom-paste-enter|enter_after_paste' src"
          description: "the paste Enter no longer runs on a detached thread"
        - command: "! rg -q 'trait OwnerProbe' src/plan_session"
          description: "the planning session's trait no longer shares the subagent lease trait's name"
        - command: "! rg -q 'SessionBackend' -g '!fixtures' -g '!*_contract_tests.rs' src tests"
          description: "the SessionBackend facade and every mention of it are gone"
        - command: "! rg -q 'Command::new' src/plan_server/pressure/driver/step.rs"
          description: "the pressure driver starts tmux through the shared control command"
        - command: "! rg -q 'merge_retry_attempted|spawn_skip_logged' -g '!*_contract_tests.rs' src"
          description: "the two never-cleared sets are replaced by TickStates"
        - command: "! rg -q 'resolve_target_branch([^_]|$)' -g '!target_hold.rs' src/orchestrator/core"
          description: "only target_hold.rs resolves the target branch; every other site reads the per-tick value"
        - command: "! rg -q 'extract_stage_id|read_dir|load_stage' src/orchestrator/core/spool_drain.rs"
          description: "the spool drain neither lists stages/ nor parses a stage file; it drains the ids the graph sync validated"
        - command: "! rg -q '\\bno_cache\\b' src/relay/payload.rs src/host_verify/mod.rs src/host_verify/submit.rs src/host_verify/wait.rs src/host_verify/wait_state.rs"
          description: "the host job request, record and wait state carry a cache policy, not a boolean"
        - command: "! rg -q 'requested_cache|explicit_refresh' src"
          description: "the host child no longer maps a boolean to a policy"
        - command: "! rg -q 'thread::sleep' src/plan_session/tmux_io.rs"
          description: "pasting never sleeps; the Enter is a deadline on the bridge"
      wiring:
        - source: "src/commands/stage/acceptance_runner.rs"
          pattern: "CachePolicy::Refresh"
          literal: true
          description: "the --no-cache flag maps to an explicit refresh policy"
        - source: "src/host_verify/child.rs"
          pattern: "explicit_policy"
          literal: true
          description: "the host check job passes its policy to the contract run"
        - source: "src/relay/payload.rs"
          pattern: "pub cache: CachePolicy"
          literal: true
          description: "the session's request for a host job carries the policy, not a boolean"
        - source: "src/commands/verify_relay.rs"
          pattern: "requested_policy("
          literal: true
          description: "a relayed check states the flag or the environment's bypass as a policy"
        - source: "src/commands/stage/complete.rs"
          pattern: "requested_policy("
          literal: true
          description: "a relayed completion states the flag or the environment's bypass as a policy"
        - source: "src/orchestrator/core/inbox_drain/check.rs"
          pattern: "CachePolicy::Bypass"
          literal: true
          description: "a merge resolver's check request is a bypass"
        - source: "src/host_verify/submit.rs"
          pattern: "strength(current.cache)"
          literal: true
          description: "job reuse compares policies, so a bypass request never joins a storing job"
        - source: "src/plan/amendment/apply.rs"
          pattern: "AmendmentCapExceeded"
          literal: true
          description: "the amendment cap raises the typed error"
        - source: "src/orchestrator/core/stage_executor.rs"
          pattern: "forget_stage"
          literal: true
          description: "a stage that starts again forgets its suppression memory"
        - source: "src/orchestrator/core/recovery_sync.rs"
          pattern: "keeps_memory"
          literal: true
          description: "the graph sync forgets stages that left the states that keep memory"
        - source: "src/orchestrator/core/run.rs"
          pattern: "begin_tick_target"
          literal: true
          description: "the daemon resolves the target branch once per tick"
        - source: "src/plan_server/pressure/driver/step.rs"
          pattern: "tmux_control_command_at"
          literal: true
          description: "the pressure driver's tmux call goes through the shared control command"
        - source: "src/plan_session/tmux_io.rs"
          pattern: "run_tmux_control"
          literal: true
          description: "the planning session's tmux runner is the shared one"
        - source: "src/orchestrator/core/run.rs"
          pattern: "drain_stage_spools(&synced)"
          literal: true
          description: "the tick drains the spools of the stages its graph sync validated"
        - source: "src/plan_session/bridge/driver.rs"
          pattern: "enter_step"
          literal: true
          description: "the driver presses a due paste Enter on its tick"
        - source: "src/plan_session/bridge/flow.rs"
          pattern: ".submit_paste("
          literal: true
          description: "the bridge's enter_step submits a due paste through the session host"
      acceptance:
        - command: "cargo build --all-targets"
          timeout_secs: 1800
        - command: "cargo test --lib orchestrator::core::"
          timeout_secs: 1800
        - command: "cargo test --lib orchestrator::terminal::"
          timeout_secs: 900
        - command: "cargo test --lib plan_session::"
          timeout_secs: 1200
        - "cargo test --lib verify::completion::"
        - command: "cargo test --lib commands::stage::"
          timeout_secs: 1200
        - "cargo test --lib commands::verify"
        - "cargo test --lib orchestrator::tick"
        - "cargo test --lib orchestrator::scheduling_report"
        - "cargo test --lib orchestrator::session_registry"
        - "cargo test --lib verify::contracts::completion"
        - "cargo test --lib plan::tests::amendment"
        - "cargo test --lib plan::amendment::cap_error_tests"
        - command: "cargo test --lib host_verify::"
          timeout_secs: 1200
        - "cargo test --lib host_verify::child_policy"
        - "cargo test --lib host_verify::submit::cache_tests"
        - "cargo test --lib relay::payload"
        - "cargo test --lib orchestrator::core::spool_drain::tests::an_invalid_record_holds_spools_until_it_is_restored"
        - "cargo test --lib plan_session::bridge::tests_paste_enter"
        - command: "cargo test --test host_verification_contracts"
          timeout_secs: 1200
        - command: "cargo test --test daemon_completion_contracts"
          timeout_secs: 1200
        - "cargo test --lib orchestrator::core::target_branch_tests"
        - "cargo test --lib control_command_at_keeps_the_program_and_pins_term_dumb"
        - command: "cargo test --lib plan_server::pressure::"
          timeout_secs: 900
        - "cargo test --test maintainability"
        - command: "cargo clippy --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps"
          timeout_secs: 1800
      contracts:
        - id: completion-failure-is-found-by-type
          file: src/verify/completion/failure_contract_tests.rs
          test: verify::completion::failure_contract_tests::completion_failure_is_found_by_type
          scenario: "an anyhow error built from CompletionFailure::AcceptanceFailed and wrapped in two context layers, and a second anyhow error whose message is the same text but which holds no CompletionFailure; find on each, and to_string of the first's root"
          rejects: "a classifier that searches the formatted message, so an unrelated error quoting the phrase gets the acceptance guidance"
        - id: forgotten-stage-retries-its-merge
          file: src/orchestrator/core/tick_state_contract_tests.rs
          test: orchestrator::core::tick_state_contract_tests::forgotten_stage_retries_its_merge
          scenario: "first_merge_retry for stage a twice, forget_stage(a), first_merge_retry again; a second stage b is untouched by the forget"
          rejects: "a set that is never cleared, so a stage that is reset and completes again never gets its one merge retry"
        - id: skip-reasons-log-once-each
          file: src/orchestrator/core/tick_state_contract_tests.rs
          test: orchestrator::core::tick_state_contract_tests::skip_reasons_log_once_each
          scenario: "first_skip_log for stage a with DependencyRefusal, then SchedulingError, then DependencyRefusal again"
          rejects: "one flag per stage, so the second reason for the same stage is never logged"
        - id: missing-tmux-refuses-before-launch-files
          file: src/orchestrator/terminal/tmux/probe_contract_tests.rs
          test: orchestrator::terminal::tmux::probe_contract_tests::missing_tmux_refuses_before_launch_files
          scenario: "a TmuxBackend with a probe returning false asked to spawn a stage session over a TempDir work directory; the error text and the directory's contents afterwards"
          rejects: "a merge that checks for tmux after the launch files are written, or wraps the message in a spawn-failed context so callers no longer see TMUX_MISSING_MESSAGE"
        - id: no-cache-leaves-the-environment-alone
          file: src/commands/stage/cache_flag_contract_tests.rs
          test: commands::stage::cache_flag_contract_tests::no_cache_leaves_the_environment_alone
          scenario: "a serial test that removes LOOM_ACCEPTANCE_CACHE, calls cache_policy_for(true) and cache_policy_for(false), then reads the variable"
          rejects: "an implementation that sets LOOM_ACCEPTANCE_CACHE in the process, or maps the flag to Bypass so nothing is stored"
        - id: env-bypass-crosses-the-relay-as-bypass
          file: src/commands/stage/cache_flag_contract_tests.rs
          test: commands::stage::cache_flag_contract_tests::env_bypass_crosses_the_relay_as_bypass
          scenario: "requested_policy for (false, Use), (false, Bypass), (true, Use) and (true, Bypass); a HostJobRequest with cache Bypass serialized to JSON and read back; a JSON request object naming no_cache: true deserialized"
          rejects: "a request that folds the environment's bypass into the --no-cache boolean, so the host job reads it as Refresh and stores passes, or a reader that still accepts the no_cache key"

    - id: confinement
      name: "One owner for the OS confinement launchers"
      summary: "The Seatbelt and bubblewrap builders, the overlap test, read roots, tool environment and cargo scratch move into one module used by both the criteria runner and the worker boundary, and a path carrying rule syntax is refused in stage settings."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "loom"
      dependencies: ["layering"]
      description: |
        Build stage 5 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read its Decision 12 and doc/plans/briefs/code-quality-remediation/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is loom/; brief paths are repo-relative. This stage edits src/orchestrator only in src/orchestrator/terminal/launch/session_settings/contents.rs and src/orchestrator/terminal/launch/tests_capsule_checkout.rs, and src/git only in src/git/worktree/settings.rs.
        PUBLIC SURFACE (crate-internal; the contract session writes src/os_confine/contract_tests.rs, src/native_worker/boundary/read_roots_contract_tests.rs and src/sandbox/settings/emit_contract_tests.rs from this text):
        - crate::os_confine::roots::overlaps(a: &Path, b: &Path) -> bool: true when either path, after symlinks in its existing ancestors are resolved, equals or contains the other.
        - crate::os_confine::roots::EnvView { pub home, pub cargo_home, pub rustup_home, pub loom_bin: each Option<PathBuf> } with Default and EnvView::from_command(command: &Command) -> EnvView. ReadRoots::for_command(env: &EnvView) -> ReadRoots and ReadRoots::beside(environment: &BTreeMap<String, OsString>, writable: &[&Path], seed_env: Option<&BTreeMap<String, OsString>>) -> ReadRoots compute the list when the value is built; roots(&self) -> &[PathBuf] returns it. A boundary builds one ReadRoots and passes it to each step that needs the list.
        - #[cfg(test)] crate::os_confine::roots::discoveries() -> usize: how many ReadRoots::for_command and ReadRoots::beside constructions ran on the calling thread (a thread-local count no production code reads).
        - The Linux boundary under test: crate::native_worker::boundary::linux::{Plan, command} as they are today (Plan::real(spec: &BoundarySpec, host: &[(OsString, OsString)]) -> Result<Plan>, command(plan: &Plan, host: &[(OsString, OsString)], info_fd: i32) -> Result<(Command, CargoScratch)>); the contract file sits in src/native_worker/boundary/, declared #[cfg(test)] mod read_roots_contract_tests; in its mod.rs, and starts with #![cfg(target_os = "linux")].
        - crate::os_confine::seatbelt::quote(path: &Path) -> Result<String>, moved from native_worker/boundary/seatbelt_profile.rs under its name: the Seatbelt string literal for a path, with a double quote and a backslash escaped; an error for a newline or another control character. The slice form quote_checked moves beside it under its name.
        - crate::sandbox::settings::emit::abs_rule(tool: &str, abs: &Path, suffix: &str) -> Result<String>: the permission rule "<tool>(/<abs><suffix>)"; an error when abs holds one of * ? [ ] { } ( ) \ or !. A wildcard a rule needs goes in suffix.
        WAVES: (1) one loom-senior-software-engineer on Part A of the S1 brief, alone: src/os_confine/mod.rs, roots.rs, seatbelt.rs and env.rs with the items above, declared in src/lib.rs; it adds and deletes nothing, and cargo check --lib passes when it returns. The frozen src/sandbox/settings/emit_contract_tests.rs is compiled into the library's test target and names sandbox::settings::emit, which C2 creates, so until wave 2 returns cargo build --all-targets and cargo test --lib fail; wave 1 and C1 prove with cargo check --lib. (2) codex units C1 and C2 together; when both returned, the main agent runs cargo build --all-targets, cargo test --lib os_confine:: and cargo test --lib sandbox::settings::emit_contract_tests before wave 3. (3) a second loom-senior-software-engineer on Part B of the same brief, alone, on the tree wave 2 left: the bubblewrap arguments, the Seatbelt ancestor and file rules, both launchers moved onto the shared pieces, and the old sources deleted. When wave 3 returns, the main agent runs cargo test --lib native_worker::boundary::read_roots_contract_tests, the one contract that turns green only after Part B. Codex units run gpt-6.2-sol at effort high. Territories within a wave are DISJOINT. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | S1 | os_confine: roots, Seatbelt quoting and rules, tool environment (Part A); bubblewrap arguments and both launchers moved onto the shared pieces (Part B) | opus | src/os_confine/mod.rs; src/os_confine/roots.rs; src/os_confine/seatbelt.rs; src/os_confine/seatbelt/**; src/os_confine/env.rs; src/os_confine/bwrap.rs; src/lib.rs; src/verify/criteria/mod.rs; src/verify/criteria/confine.rs; src/verify/criteria/confine_host.rs; src/verify/criteria/confine_seatbelt.rs; src/verify/criteria/confine_*_tests.rs; src/verify/criteria/confine_ancestors.rs; src/verify/criteria/confine_seatbelt_files.rs; src/verify/criteria/confine_read_roots.rs; src/verify/criteria/confine_scratch.rs; src/verify/criteria/confine_scratch/**; src/verify/criteria/confine_linked_home.rs; src/verify/criteria/confine_developer_tools.rs; src/verify/criteria/pid_namespace.rs; src/verify/criteria/seatbelt_grant_contract_tests.rs; src/native_worker/boundary/** | common.md | doc/plans/briefs/code-quality-remediation/confinement/s1-launchers.md |
        | C1 | Cargo scratch, the process-namespace probe and the developer-tools lookup copied into os_confine | codex sol | src/os_confine/scratch.rs; src/os_confine/scratch/**; src/os_confine/pid_namespace.rs; src/os_confine/developer_tools.rs; src/native_worker/supervisor/teardown_tests.rs | common.md | doc/plans/briefs/code-quality-remediation/confinement/c1-roots-env-scratch.md |
        | C2 | Settings emitters: shared rule and hook helpers, the rule-syntax check | codex sol | src/sandbox/**; src/plan_session/sandbox/**; src/orchestrator/terminal/launch/session_settings/contents.rs; src/orchestrator/terminal/launch/tests_capsule_checkout.rs; src/git/worktree/settings.rs | common.md | doc/plans/briefs/code-quality-remediation/confinement/c2-settings-emit.md |

        C1 copies its three modules out of src/verify/criteria and appends their three mod lines to src/os_confine/mod.rs, the one edit it makes to a file of S1's row; it leaves the old files in place, and Part B of S1 repoints their users and deletes them, because S1 owns the files that declare them. Part B keeps both launchers' base rule sets, mount order, the wide-package refusal, the boundary TMPDIR post-check and the dropped .loom directory exactly as they are; only the shared pieces move. The criteria launcher's Seatbelt path, socket and network rules go through the shared rule builder, so they gain the twin and data-volume spellings the worker boundary already emits, and the containment policy revision moves once: increase the number in host-os-boundary-v<N> by one (the tree holds v9 when this plan is written) and record the new value in loom memory. Because the profile then names the scratch in every spelling, containment_policy_revision replaces each spelling of the scratch path (os_confine::seatbelt::spellings, longest first) with $LOOM_COMMAND_SCRATCH, so a macOS run keeps one cache identity. NetworkAccess stays in verify: the bubblewrap base takes share_net: bool.
        INTEGRITY: expected events are TI-edit on three inline tests of src/verify/criteria/confine_ancestors.rs (after the move, os_confine::seatbelt::ancestors): each_spelling_of_a_readable_file_gets_a_literal_read_allow, each_directory_above_the_tree_is_listed_by_literal_in_every_spelling and a_private_root_path_is_also_spelled_through_its_symlink_and_the_data_volume; each gains the /System/Volumes/Data/var spelling. File them in ONE loom stage dispute-integrity confinement, reason "both launchers emit one spelling list, so the pinned ancestor rules gain the data-volume spelling (plan stage 5)". Every other assertion stays.
        AFTER THE WAVES: cargo fmt --all; run LOOM_LEDGER_TIGHTEN=1 cargo test --test maintainability so the ledger rows of code this stage shrank or moved are lowered before the gate, and stage maintainability-baseline.txt with the change; run the macOS cross-clippy recipe of Decision 12 and fix each finding in a macOS-gated file by gating or moving the item; spawn ONE loom-software-engineer with any failing test output; one loom check confinement beside the review rounds. One reviewer uses the security-audit skill on: every deny rule and credential path before and after, mount order on Linux, the overlap test against symlinked roots, and each macOS-gated hunk read line by line (Decision 12).
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), every macOS-gated file changed and what a Linux run did not prove for it (Decision 12), the new host-os-boundary revision, and stale-knowledge notes for the confinement topics that name moved files and for doc/loom/knowledge/architecture/execution-containment.md, which names the revision; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "src/os_confine/**"
        - "src/lib.rs"
        - "maintainability-baseline.txt"
        - "src/verify/criteria/**"
        - "src/native_worker/**"
        - "src/sandbox/**"
        - "src/plan_session/sandbox/**"
        - "src/orchestrator/terminal/launch/session_settings/contents.rs"
        - "src/git/worktree/settings.rs"
        - "src/orchestrator/terminal/launch/tests_capsule_checkout.rs"
      acceptance:
        - command: "cargo build --all-targets"
          timeout_secs: 1800
        - command: "cargo test --lib verify::criteria::"
          timeout_secs: 1800
        - "cargo test --lib os_confine::"
        - command: "cargo test --lib orchestrator::terminal::launch::"
          timeout_secs: 900
        - command: "cargo test --lib native_worker::"
          timeout_secs: 1200
        - "cargo test --lib native_worker::boundary::read_roots_contract_tests"
        - command: "cargo test --lib sandbox::"
          timeout_secs: 900
        - "cargo test --lib plan_session::sandbox::"
        - command: "cargo test --lib stage_cache::contract_tests"
          timeout_secs: 900
        - "cargo test --lib git::worktree::settings"
        - "cargo test --test maintainability"
        - command: "cargo clippy --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps"
          timeout_secs: 1800
      contracts:
        - id: overlap-follows-a-symlinked-root
          file: src/os_confine/contract_tests.rs
          test: os_confine::contract_tests::overlap_follows_a_symlinked_root
          scenario: "a TempDir with directory real and symlink alias pointing at it; overlaps(real/sub, alias), overlaps(alias/sub/file-not-yet-created, real) and overlaps(real, a sibling directory)"
          rejects: "a lexical starts_with, which reports no overlap for the symlinked spelling of the same root"
        - id: read-roots-are-computed-once
          file: src/native_worker/boundary/read_roots_contract_tests.rs
          test: native_worker::boundary::read_roots_contract_tests::a_linux_boundary_discovers_its_read_roots_once
          scenario: "Linux only; skips through super::tests::no_bwrap when bwrap is not on PATH, as its neighbours do. A BoundarySpec built as codex_home_tests::RealFixture builds one (canonical TempDirs for HOME, the worktree and the package; a .codex home) but with stage_cache: Some(StageCache::resolve(..)) as seatbelt_profile_kernel_cargo_tests::boundary builds it, so one launch reaches the read-root binds, the Codex home and the stage cache; host is HOME plus PATH=/usr/bin:/bin. Record os_confine::roots::discoveries(), build linux::Plan::real(&spec, &host) and call linux::command(&plan, &host, 3) once; it returns Ok and the count grew by exactly 1"
          rejects: "a launcher whose steps each compute the read roots (today bind_read_roots, bind_codex_home and bind_stage_cache each call read_roots, three discoveries), or one that builds a ReadRoots per step"
        - id: seatbelt-quote-refuses-control-characters
          file: src/os_confine/contract_tests.rs
          test: os_confine::contract_tests::seatbelt_quote_refuses_control_characters
          scenario: "quote for a plain path, a path holding a space, a double quote and a backslash, and paths holding a newline and another control character"
          rejects: "a quoter kept private to one launcher, or one that escapes the quote character and writes a newline into the profile"
        - id: rule-path-with-rule-syntax-is-refused
          file: src/sandbox/settings/emit_contract_tests.rs
          test: sandbox::settings::emit_contract_tests::rule_path_with_rule_syntax_is_refused
          scenario: "abs_rule(Edit, path, /**) for a plain absolute path and for paths holding ( and ), *, a backslash, !, [ and {; for the plain path /a/b the result is exactly Edit(//a/b/**)"
          rejects: "interpolating the path into the rule, so a parenthesis in a checkout path closes the rule early and widens or voids it"
      before_stage:
        - command: 'rg -q ''fn (quote|quote_checked|spellings|rule|with_targets|join_rest|overlaps)\b'' src/native_worker/boundary/seatbelt_profile.rs'
          description: "the worker profile still keeps its own copy of the shared Seatbelt helpers"
      after_stage:
        - command: '! rg -q ''crate::(verify|native_worker)'' src/os_confine'
          description: "os_confine imports neither launcher side, comments included"
        - command: '! rg -q ''crate::native_worker'' src/verify/criteria'
          description: "the criteria runner no longer imports the worker boundary"
        - command: 'test "$(rg -c ''ReadRoots::for_command'' src/native_worker/boundary/linux.rs)" = 1'
          description: "a Linux boundary computes its read roots once"
        - command: '! rg -q ''\bread_roots\('' src/native_worker/boundary/linux.rs'
          description: "no step of the Linux boundary recomputes the read roots"
        - command: '! rg -q ''fn (quote|quote_checked|spellings|rule|with_targets|join_rest|overlaps)\b'' src/native_worker/boundary/seatbelt_profile.rs'
          description: "the worker profile keeps no copy of the shared Seatbelt helpers"
        - command: '! rg -q ''format!\("(Read|Edit)\(/'' src/sandbox/settings.rs src/orchestrator/terminal/launch/session_settings/contents.rs src/sandbox/config/preflight/local_settings.rs src/plan_session/sandbox/permissions.rs src/git/worktree/settings.rs'
          description: "every absolute permission rule goes through abs_rule"

    - id: hook-engine
      name: "Bash guards on one Rust lexer"
      summary: "Nine Bash guards run inside the loom binary on one shell lexer, which closes the quoting, heredoc and line-continuation bypasses and replaces about 600 ms of shell per Bash call."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "."
      dependencies: ["orchestrator-core"]
      description: |
        Build stage 6 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read its Decision 3 and doc/plans/briefs/code-quality-remediation/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; cargo commands take --manifest-path loom/Cargo.toml; brief paths are repo-relative.
        PUBLIC SURFACE (the contract session writes loom/tests/hook_run_contracts.rs from this text; it runs env!("CARGO_BIN_EXE_loom") with a PreToolUse JSON document on stdin, clears every LOOM_ variable for the child, and reads the exit status and stderr; the child may exit without reading stdin, so a broken pipe on the write is not a failure):
        - loom hook run <name> reads one hook payload from stdin, at most 1 MiB: {"tool_name":"Bash","tool_input":{"command":"<cmd>"}}.
        - Exit 0 allows. Exit 2 blocks, and the first stderr line starts with [<name>/<rule>]: the tag is the whole line for git-add-guard's dangerous-add, and is followed by a space and the message for unparsed, bad-payload and internal.
        - git-add-guard is always active: it needs no LOOM_ variable, repository or working directory. It blocks with [git-add-guard/dangerous-add]: git add -A, git add --all, a short-flag bundle holding A before a -- (such as -vA), git add ., and git add .loom/work or a path under it, in any command position (after && ; or |, inside $(..), under sudo or env FOO=1, with git -C or -c options before add). It allows git add .workspace, git add ./file, git add .loom/cache, cargo add, and the same text inside quotes.
        - An unknown <name> exits 0 and prints a line containing "unknown hook" on stderr.
        - A command the lexer cannot parse (an unterminated quote) exits 2 with a first stderr line starting with "[<name>/unparsed] ".
        - Lexer rules the contracts exercise: inside $'..' a backslash escapes the next character, so $'\'' is one quote character and the string ends at the following unescaped quote; a heredoc starts only at an unquoted << operator token and ends at a line equal to its full marker; a backslash followed by a newline is removed, joining the two lines; text inside any quote never starts a command.
        FOUNDATION (S1, before the codex waves): the lexer's public types in loom/src/parser/shell_lex.rs (commands as words with their separators, redirects with their descriptor number, the heredoc bodies each command opens and the closer commands of the groups that enclose it, splicing of sh -c and bash -c arguments, wrapper stripping with npx and bunx among the wrappers, and the helpers Parsed::pipeline (the member indices), Parsed::has_plain_word, Command::has_arg_pair and Word::is_plain); loom/src/hooks/guard/mod.rs with the run entry (name lookup over the group registries, each guard's environment gate checked before stdin is read, stdin bounded to 1 MiB and one second, a silent panic hook and catch_unwind, the block-ledger row, the unknown-name, unparsed and bad-payload rules, a first stderr line that starts with the tag; run never returns Err, because exit 1 does not block); the pieces more than one unit needs (loom/src/hooks/guard/registry.rs with the Guard descriptor and its requires_env gate, verdict.rs, context.rs with the hook PATH (LOOM_HOOK_PATH, else PATH) every spawned program and lookup resolves on, the hook process's directory and the three-valued main-agent ancestry, payload.rs, identity.rs, and stage_file.rs, the stage-file lookup subagent-verify-guard and the completion heartbeat share; control.rs with the trusted loom binary check, the identity ids and the caller test both control guards use; session_ledger.rs for poll-guard and prefer-modern-tools); git-add-guard as the pattern; one registry file per unit, loom/src/hooks/guard/<group>/mod.rs for the groups git, isolation, verify, relay, finish, discipline and tools, each exporting its GUARDS slice; and an empty loom/src/hooks/guard/paths/mod.rs. git holds git-add-guard; the other six slices are empty until their unit fills them. A bad payload exits 2 for commit-filter, git-add-guard, worktree-isolation, loom-relay-guard, loom-control-complete and loom-control-subagents, and exits 0 for subagent-verify-guard, poll-guard and prefer-modern-tools, as their shell versions do. loom-relay-guard (LOOM_SESSION_ID and LOOM_SCRATCH_DIR), loom-control-complete and loom-control-subagents (LOOM_STAGE_ID and LOOM_SESSION_ID) exit 0 without their variables before the payload is read, so a plain Claude session's malformed payload never blocks there.
        WAVES: (1) S1 foundation. (2) codex unit C0 alone: the containment rules commit-filter and worktree-isolation both use, and the git-target rules built on them. (3) codex units C1a, C1c, C1b, C2a, C2b, C3a and C3b, each porting into its own group directory against the pinned lexer types and registering its guards in its own registry file; start six and start the seventh as one returns. (4) W1 as loom-software-engineer: registration and the test corpus. Codex units run gpt-6.2-sol at effort high. Territories within a wave are DISJOINT. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | S1 | Lexer, run entry, registries, shared checks, git-add-guard | opus | loom/src/parser/shell_lex.rs; loom/src/parser/shell_lex/**; loom/src/hooks/mod.rs; loom/src/hooks/guard/*.rs; loom/src/hooks/guard/*/mod.rs; loom/src/hooks/guard/tests/**; loom/src/hooks/guard/git/git_add.rs; loom/src/commands/hook/run.rs; loom/src/commands/hook/mod.rs; loom/src/cli/types_ops.rs; loom/src/cli/dispatch.rs | common.md | doc/plans/briefs/code-quality-remediation/hook-engine/s1-lexer-and-entry.md |
        | C0 | Containment rules shared by two guards, and the git-target rules built on them | codex sol | loom/src/hooks/guard/paths/mod.rs; loom/src/hooks/guard/paths/containment/**; loom/src/hooks/guard/paths/git_target/** | common.md | doc/plans/briefs/code-quality-remediation/hook-engine/c0-containment.md |
        | C1a | commit-filter | codex sol | loom/src/hooks/guard/git/mod.rs; loom/src/hooks/guard/git/commit_filter/** | common.md | doc/plans/briefs/code-quality-remediation/hook-engine/c1a-git-guards.md |
        | C1c | worktree-isolation | codex sol | loom/src/hooks/guard/isolation/mod.rs; loom/src/hooks/guard/isolation/worktree_isolation/** | common.md | doc/plans/briefs/code-quality-remediation/hook-engine/c1c-worktree-isolation.md |
        | C1b | subagent-verify-guard and its matchers | codex sol | loom/src/hooks/guard/verify/mod.rs; loom/src/hooks/guard/verify/subagent_verify/**; loom/src/hooks/guard/verify/matchers/** | common.md | doc/plans/briefs/code-quality-remediation/hook-engine/c1b-verify-guard.md |
        | C2a | loom-relay-guard and loom-control-subagents | codex sol | loom/src/hooks/guard/relay/mod.rs; loom/src/hooks/guard/relay/relay_guard/**; loom/src/hooks/guard/relay/control_subagents/** | common.md | doc/plans/briefs/code-quality-remediation/hook-engine/c2a-relay-guards.md |
        | C2b | loom-control-complete and the heartbeat writer | codex sol | loom/src/hooks/guard/finish/mod.rs; loom/src/hooks/guard/finish/control_complete/**; loom/src/hooks/guard/finish/heartbeat/** | common.md | doc/plans/briefs/code-quality-remediation/hook-engine/c2b-finish-guard.md |
        | C3a | poll-guard with the read-discipline and progress rules | codex sol | loom/src/hooks/guard/discipline/mod.rs; loom/src/hooks/guard/discipline/poll_guard/**; loom/src/hooks/guard/discipline/progress/**; loom/src/hooks/guard/discipline/read_discipline/** | common.md | doc/plans/briefs/code-quality-remediation/hook-engine/c3a-poll-guard.md |
        | C3b | prefer-modern-tools | codex sol | loom/src/hooks/guard/tools/mod.rs; loom/src/hooks/guard/tools/modern_tools/** | common.md | doc/plans/briefs/code-quality-remediation/hook-engine/c3b-modern-tools.md |
        | W1 | Registration in settings, test corpus on the binary, shell deletion | sonnet | loom/src/fs/permissions/**; loom/src/orchestrator/terminal/launch/session_settings/**; loom/src/orchestrator/terminal/launch/session_settings.rs; loom/src/orchestrator/terminal/launch/prepare/host.rs; loom/src/orchestrator/terminal/launch/tests_capsule_interpreters.rs; loom/src/orchestrator/terminal/launch/tests_capsule_cwd_grants.rs; loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs; loom/src/orchestrator/terminal/launch/tests_session_settings.rs; loom/src/sandbox/config/preflight/hook_commands.rs; loom/src/sandbox/config/preflight/tests_hook_commands.rs; loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs; loom/src/orchestrator/terminal/launch/tests_capsule_contents_config.rs; loom/src/orchestrator/signals/tests_doctrine.rs; loom/src/assets/tests/hooks.rs; loom/src/commands/hook/relay.rs; loom/src/commands/hook/relay/admission.rs; loom/src/commands/hook/relay/provenance_contract_tests.rs; loom/src/orchestrator/monitor/stall_line.rs; loom/src/orchestrator/terminal/launch/wrapper.rs; loom/src/sandbox/settings.rs; loom/src/orchestrator/signals/tests_doctrine_blocks.rs; loom/src/orchestrator/signals/tests_doctrine/verify_guidance.rs; loom-hooks/**; loom/tests/hook_false_positive_contracts.rs; loom/tests/hook_false_positive_contracts/**; loom/tests/hook_payload_guard_contracts.rs; loom/tests/hook_main_checkout_contracts.rs; loom/tests/hook_completion_heartbeat_contracts.rs; loom/tests/gate_dedup_contracts/**; loom/tests/read_gate_contracts/**; loom/tests/integration/**; loom/tests/host_verification_e2e.rs; .github/workflows/ci.yml | common.md | doc/plans/briefs/code-quality-remediation/hook-engine/w1-registration-and-corpus.md |

        S1's foundation also creates the seven registry files and paths/mod.rs; from wave 2 on, each belongs to the unit whose row lists it. Each guard keeps the rule names, messages and block-ledger rows of its shell version; where the shell version prints a refusal with no [guard/rule] line (the fail-closed path of the two control guards, poll-guard's two denials) the port gives it a rule name, as the unit's brief states, and the entry then writes a ledger row for it. A codex unit ports the rules and the Rust unit tests and does not run the shell corpus. W1 points every black-box entry of loom-hooks/tests at loom hook run <name>, deletes the nine ported scripts and loom-hooks/_verify_matchers.sh, keeps the shell libraries that scripts outside this port still source, rewrites the comments and the one message that name a deleted script, and makes ownership detection, drift detection, the codex hook table, the capsule settings and the sandbox preflight accept a loom hook run command (W1's brief settles each; a settings file names the absolute path of the running binary and a session capsule names the binary the launcher verified, HostFacts.loom_bin, each followed by hook run <name>; an unresolvable binary path fails install, init and repair with an error and is never written as a bare loom; the Codex Bash list is the six ported guards as hook run commands and no-preexisting-failures.sh in the order of today's table, and a repeat install over a hooks.json holding a user hook keeps the user hook and adds no duplicate).
        INTEGRITY: expected events are TI-decl and TI-assert for two deleted tests: loom/tests/integration/hooks_subagent_verify_guard_helper.rs (its one test, fail-open on a missing _verify_matchers.sh, has no equivalent once the matchers are compiled in) and loom/tests/integration/hooks_guard_fail_open.rs (it asserts exit 1 and "jq is not installed", which a binary that needs no jq cannot produce); TI-decl and TI-assert for loom/tests/integration/hooks_commit_filter_session.rs, whose HOOK_COMMIT_FILTER.contains(..) source-text assertions are deleted or become black-box message assertions; TI-edit where a corpus entry or a Rust test changes only the command it runs: the hooks_commit_filter, hooks_git_add_guard, hooks_poll_guard and hooks_subagent_verify_guard tests, hook_payload_guard_contracts, hook_main_checkout_contracts, hook_false_positive_contracts, hook_completion_heartbeat_contracts, gate_dedup_contracts and read_gate_contracts; TI-assert where a case that fed an unterminated quote and expected exit 0 now expects exit 2 and a first line starting with [<name>/unparsed]; TI-edit and TI-assert on loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs and tests_capsule_contents_config.rs (a guard registration is <loom_bin> hook run <name>, not a script run under /bin/bash), on loom/src/fs/permissions/tests/hooks_tests.rs, relay_hooks_tests.rs, constants_tests.rs, loom/src/fs/permissions/hooks/registration_tests.rs, loom/src/fs/permissions/codex_hooks_tests.rs and loom/src/assets/tests/hooks.rs (they name the deleted scripts and their constants), and on loom/src/orchestrator/signals/tests_doctrine.rs (it asserts SUBAGENT_VERIFY_MESSAGE instead of HOOK_SUBAGENT_VERIFY_GUARD). File them in ONE loom stage dispute-integrity hook-engine, reason "the guards moved into the binary; tests that read the scripts, ran them under bash or needed jq now drive loom hook run <name> (plan Decision 3)".
        AFTER THE WAVES: cargo fmt --manifest-path loom/Cargo.toml --all; run LOOM_LEDGER_TIGHTEN=1 cargo test --manifest-path loom/Cargo.toml --test maintainability so the ledger rows of code this stage shrank or moved are lowered before the gate, and stage loom/maintainability-baseline.txt with the change; build the binary and run LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/run-all.sh and LOOM_HOOK_TEST_REQUIRE_BINARY=1 LOOM_HOOK_TEST_BSD=1 bash loom-hooks/tests/run-all.sh (without the variable a missing binary skips every retargeted test and the run still reports 0 failed); spawn ONE loom-software-engineer with any failure; one loom check hook-engine beside the review rounds. One reviewer uses the security-audit skill: every bypass in the plan's defect table tried against the binary, the fail-closed rules, the working directory each guard trusts (worktree-isolation's activity and poll-guard's relative paths on the hook process's directory, as the shell read it; per-command directory tracking from the payload's cwd, with the process directory as the fallback), the hook PATH every spawned program and lookup resolves on (LOOM_HOOK_PATH, else PATH), the heredoc rule of loom-control-complete (a body fed to bash, sh, source, eval, xargs or an interpreter), the grouped-command rule of loom-relay-guard, the absolute binary path in each settings file and in the Codex hooks.json (and the install error when it cannot be resolved), the sandbox preflight that refuses a hook program under a writable root (only an installed binary is accepted), and a settings file written by an older binary.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too) and stale-knowledge notes for the hook topics and for README.md and CONTRIBUTING.md where they name the nine scripts; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "loom/src/parser/**"
        - "loom/src/hooks/**"
        - "loom/src/commands/hook/**"
        - "loom/src/cli/types_ops.rs"
        - "loom/src/cli/dispatch.rs"
        - "loom/src/fs/permissions/**"
        - "loom/src/orchestrator/terminal/launch/session_settings/**"
        - "loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs"
        - "loom/src/orchestrator/terminal/launch/tests_capsule_contents_config.rs"
        - "loom/src/orchestrator/signals/tests_doctrine.rs"
        - "loom/src/assets/tests/hooks.rs"
        - "loom/src/orchestrator/monitor/stall_line.rs"
        - "loom/src/orchestrator/terminal/launch/wrapper.rs"
        - "loom/src/sandbox/settings.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_blocks.rs"
        - "loom/src/orchestrator/signals/tests_doctrine/verify_guidance.rs"
        - "loom/src/orchestrator/terminal/launch/session_settings.rs"
        - "loom/src/orchestrator/terminal/launch/prepare/host.rs"
        - "loom/src/orchestrator/terminal/launch/tests_capsule_interpreters.rs"
        - "loom/src/orchestrator/terminal/launch/tests_capsule_cwd_grants.rs"
        - "loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs"
        - "loom/src/orchestrator/terminal/launch/tests_session_settings.rs"
        - "loom/src/sandbox/config/preflight/hook_commands.rs"
        - "loom/src/sandbox/config/preflight/tests_hook_commands.rs"
        - ".github/workflows/ci.yml"
        - "loom/tests/**"
        - "loom-hooks/**"
        - "loom/maintainability-baseline.txt"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml --all-targets"
          timeout_secs: 1800
        - "cargo test --manifest-path loom/Cargo.toml --lib parser::"
        - "cargo test --manifest-path loom/Cargo.toml --lib hooks::"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::permissions::"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --lib sandbox::config::preflight"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration hooks_"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test hook_payload_guard_contracts --test hook_main_checkout_contracts --test hook_false_positive_contracts --test hook_completion_heartbeat_contracts --test gate_dedup_contracts --test read_gate_contracts"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml --bin loom && LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/run-all.sh"
          timeout_secs: 1800
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      before_stage:
        - command: "test -f loom-hooks/git-add-guard.sh"
          description: "the guard is still a shell script"
      after_stage:
        - command: "for f in commit-filter git-add-guard worktree-isolation subagent-verify-guard loom-relay-guard loom-control-complete loom-control-subagents poll-guard prefer-modern-tools _verify_matchers; do test ! -e loom-hooks/$f.sh || exit 1; done"
          description: "the nine ported scripts and the matcher library are deleted"
        - command: "! rg -q 'HOOK_(COMMIT_FILTER|GIT_ADD_GUARD|WORKTREE_ISOLATION|SUBAGENT_VERIFY_GUARD|LOOM_RELAY_GUARD|LOOM_CONTROL_COMPLETE|LOOM_CONTROL_SUBAGENTS|POLL_GUARD|PREFER_MODERN_TOOLS|VERIFY_MATCHERS)' loom/src loom/tests"
          description: "no embedded copy of a ported script is left"
        - command: "! rg -q '\"(prefer-modern-tools|commit-filter|subagent-verify-guard|git-add-guard|worktree-isolation|poll-guard)[.]sh\"' loom/src/fs/permissions/codex_hooks.rs && rg -q 'no-preexisting-failures[.]sh' loom/src/fs/permissions/codex_hooks.rs"
          description: "the Codex Bash list names no ported script and keeps the advisory script"
        - command: "! rg -q 'unwrap_or[_a-z]*\\(.*\"loom\"' loom/src/fs/permissions"
          description: "no bare loom fallback for the registered guard binary"
      artifacts:
        - "loom/src/hooks/guard/mod.rs"
        - "loom/src/commands/hook/run.rs"
      wiring:
        - source: "loom/src/fs/permissions/hooks/config.rs"
          pattern: "hook run git-add-guard"
          literal: true
          description: "the project settings register the guard as a loom subcommand"
        - source: "loom/src/cli/dispatch.rs"
          pattern: "hook::run::run("
          literal: true
          description: "the hook subcommand dispatches the run entry"
      contracts:
        - id: ansi-c-quote-does-not-hide-a-command
          file: loom/tests/hook_run_contracts.rs
          scenario: "loom hook run git-add-guard with the command: echo $'\\'' ; git add -A #' (in bash the quote ends after the escaped quote character, so git add -A runs); exit 2 and a first stderr line of exactly [git-add-guard/dangerous-add]"
          rejects: "a lexer that ends the $'..' string at the backslash-quote and reads the rest of the line as a quoted argument"
        - id: quoted-heredoc-text-does-not-open-a-heredoc
          file: loom/tests/hook_run_contracts.rs
          scenario: "loom hook run git-add-guard with a two-line command: echo '<<EOF' on the first line and git add -A on the second; exit 2 and a first stderr line of exactly [git-add-guard/dangerous-add]"
          rejects: "a heredoc detector that matches << inside quotes and drops every following line as a heredoc body"
        - id: line-continuation-does-not-hide-the-command-word
          file: loom/tests/hook_run_contracts.rs
          scenario: "loom hook run git-add-guard with the command text git, a space, a backslash, a newline, then add -A (bash joins it to git add -A); exit 2 and a first stderr line of exactly [git-add-guard/dangerous-add]"
          rejects: "a tokenizer that splits at the newline and sees a bare git followed by an unrelated add command"
        - id: unknown-guard-name-exits-zero
          file: loom/tests/hook_run_contracts.rs
          scenario: "loom hook run no-such-guard with a valid Bash payload on stdin; exit status and stderr"
          rejects: "an argument parser that rejects the name with exit 2, which blocks every Bash call when a settings file names a guard this binary lacks"
        - id: unparsed-command-is-blocked
          file: loom/tests/hook_run_contracts.rs
          scenario: "loom hook run git-add-guard with the command: git add -A 'unterminated; exit 2 and a first stderr line starting with [git-add-guard/unparsed] followed by a space"
          rejects: "a guard that exits 0 when tokenizing fails, as loom-relay-guard.sh does today"
        - id: quoted-text-is-not-a-command
          file: loom/tests/hook_run_contracts.rs
          scenario: 'loom hook run git-add-guard with each of: echo ''git add -A'', git commit -m "run git add -A later", git add ./file, cargo add serde; each exits 0 with empty stderr'
          rejects: "a guard that matches git add -A as text instead of as a parsed command, or blocks every command"

    - id: shared-types
      name: "One owner for tokens, id rules, frontmatter errors and the stage field list"
      summary: "Token counts, the stage-id rule, hex checks and frontmatter errors each get one owner, the stage model's two hand-synced field copies share one list, and the token undercount in subagent metrics is fixed."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "."
      dependencies: ["hook-engine"]
      description: |
        Build stage 7 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read its Decision 6 and doc/plans/briefs/code-quality-remediation/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; cargo commands take --manifest-path loom/Cargo.toml; brief paths are repo-relative.
        PUBLIC SURFACE (public items of the crate's public modules; the contract session writes the three contract files from this text and adds their #[cfg(test)] mod lines to loom/src/validation.rs, loom/src/provider_data/mod.rs and loom/src/parser/mod.rs):
        - crate::validation::validate_stage_id(id: &str) -> Result<()> runs validate_id and then refuses an id whose first byte is not an ASCII letter or digit. crate::validation::validate_id and crate::validation::clap_id_validator keep their exact accept set (a session id such as _fixture still parses). crate::native_worker::ids::validate_stage_id returns Err for exactly the ids validate_stage_id refuses, and the plan validator checks stage and dependency ids with validate_stage_id.
        - crate::validation::lower_hex(text: &str, lengths: &[usize]) -> bool: true when text is made only of 0-9 and a-f and its length is one of lengths.
        - crate::provider_data::claude::ClaudeUsage gains resident(&self) -> u64: input tokens plus cache-read tokens plus cache-creation tokens, saturating. crate::provider_data::claude::parse(usage: &serde_json::Value) -> (ClaudeUsage, bool) is unchanged by this stage: a flat cache_creation_input_tokens that is absent or 0, beside a non-zero split cache_creation object, gives the sum of its ephemeral_5m_input_tokens and ephemeral_1h_input_tokens and false; a non-zero flat value that differs from the split sum, or a split whose sum overflows u64, keeps the flat value as cache_creation and ephemeral_5m, sets ephemeral_1h to 0, and returns true; a flat value equal to the split sum keeps all three and returns false; with no split object the flat value is both cache_creation and ephemeral_5m and the bool is false.
        - crate::parser::frontmatter::FrontmatterError { NoOpening, Unclosed } implementing std::error::Error; split_frontmatter_raw(content: &str) -> Result<(&str, &str)> returns it as the root cause.
        WAVES: (1) codex units C1a, C1b, C2, C3 and C4 together. (2) codex unit C5: the hex and timestamp call sites outside the wave-1 territories, moved onto crate::validation::lower_hex, which wave 1 left, and crate::utils::parse_rfc3339_utc, which exists today. Codex units run gpt-6.2-sol at effort high. Territories within a wave are DISJOINT. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else.
        WAVE-1 BUILD STATE: the three contract files reference items that C1a, C2 and C3 create (ClaudeUsage::resident, validation::lower_hex, FrontmatterError), so until all three have landed the lib test target and cargo build --all-targets do not compile. Each of those units lands its contract item first. Wave-1 workers prove their code with cargo check --manifest-path loom/Cargo.toml --lib only; the main agent runs the acceptance commands after wave 1 and before wave 2.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | C1a | Claude usage and resident(), the two token defects, ProviderDiagnostics | codex sol | loom/src/provider_data/**; loom/src/commands/usage/**; loom/src/commands/subagents/metrics.rs; loom/src/commands/subagents/metrics_tests.rs | common.md | doc/plans/briefs/code-quality-remediation/shared-types/c1a-provider-usage.md |
        | C1b | One TokenUsage for the planning session and the pressure wire | codex sol | loom/src/tokens/**; loom/src/plan_session/model/**; loom/src/plan_stats/**; loom/src/plan_server/wire/pressure.rs; loom/src/plan_server/pressure/view.rs; loom/src/plan_session/transcript/usage.rs | common.md | doc/plans/briefs/code-quality-remediation/shared-types/c1b-token-usage.md |
        | C2 | One stage-id rule and lower_hex | codex sol | loom/src/validation.rs; loom/src/validation/**; loom/src/plan/schema/validation.rs (the two stage-id calls and their use line); loom/src/native_worker/ids.rs; loom/src/native_worker/ids_tests.rs; loom/src/native_worker/index_tests.rs; loom/src/native_worker/index_tests_damage.rs; loom/src/native_worker/admission_tests.rs; loom/src/codex_lifecycle/authorization.rs; loom/src/host_verify/submit.rs; loom-hooks/_stage_lookup.sh | common.md | doc/plans/briefs/code-quality-remediation/shared-types/c2-ids.md |
        | C3 | Frontmatter error, the completion scanner, the tail-clamp owner | codex sol | loom/src/parser/frontmatter.rs; loom/src/completions/dynamic/**; loom/src/planning/summary/format.rs; loom/src/planning/guidance/plugin.rs; loom/src/utils/**; loom/src/orchestrator/spawner.rs; loom/src/host_verify/spawn.rs; loom/src/git/signing.rs; loom/src/verify/criteria/cache_contract.rs | common.md | doc/plans/briefs/code-quality-remediation/shared-types/c3-frontmatter-and-helpers.md |
        | C4 | One field list for Stage and StageDefinition | codex sol | loom/src/models/stage/**; loom/src/fs/stage_loading.rs; loom/src/plan/schema/types.rs | common.md | doc/plans/briefs/code-quality-remediation/shared-types/c4-stage-field-list.md |
        | C5 | lower_hex and the timestamp parser at the remaining call sites | codex sol | loom/src/relay/line.rs; loom/src/fs/inbox/paths.rs; loom/src/host_verify/store.rs; loom/src/fs/memory/parser.rs; loom/src/plan_session/attachments/stored.rs; loom/src/plan_session/attachments/parse.rs; loom/src/plan_server/ids.rs; loom/src/plan_server/review/compare.rs; loom/src/git/worktree/scratch_admin.rs; loom/src/git/stage_commit/checks.rs; loom/src/verify/criteria/cache_manifest.rs; loom/src/web_server/auth.rs; loom/src/planning/trace/settle.rs; loom/src/models/forward_receipt/transcript/argv.rs; loom/src/commands/subagents/forward_jobs_wait.rs; loom/src/handoff/completion/identity.rs; loom/src/handoff/completion/attest.rs; loom/src/git/target_guard/attestation.rs; loom/src/fs/admin_proof.rs; loom/src/subagent_lifecycle/validation.rs; loom/src/commands/hook/worker_brief.rs; loom/src/orchestrator/tick.rs; loom/src/orchestrator/monitor/completion_blockers.rs; loom/src/planning/summary/cost/estimate.rs; loom/src/quota/claude.rs | common.md | doc/plans/briefs/code-quality-remediation/shared-types/c5-hex-and-time-call-sites.md |

        A wave-1 unit also edits, in files no row owns, only the lines that name an item it deleted or renamed (use lines and type names); its brief lists each such file, no two briefs list the same one, and the unit repeats the list in its report. Checks built on is_ascii_hexdigit accept uppercase and stay as they are; so does a timestamp site that puts the parser's own error text into its message or parses leniently, and a test that checks a generator's output with its own predicate. is_safe_id stays the one owner of the session, agent and tool-use id rule.
        INTEGRITY: expected events are TI-edit on the four tests that accept a stage id starting with _ or - today (Decision 6): native_worker::ids::tests::stage_id_follows_loom_stage_rule, native_worker::index::tests::stages_lists_only_safe_directories_in_sorted_order, native_worker::index::damage_tests::disposition_none_for_loom_stage_ids_without_records and native_worker::admission::tests::admission_accepts_every_loom_stage_id_shape; and TI-edit where a test changes only a type or function name inside an assertion: TokenCounts to TokenUsage (plan_session transcript and model tests, the team bridge and wire tests, the pressure fake and duties tests), ClaudeLine and parse_line to ClaudeObservation and parse_observation with the expected timestamp as a DateTime<Utc> (tokens/claude_line_tests.rs), and the commands::usage TokenUsage to ClaudeUsage (accounting, forward_join and sections tests). File them in ONE loom stage dispute-integrity shared-types, reason "stage ids start with a letter or digit (plan Decision 6); two token types and one line type are renamed inside otherwise unchanged assertions (plan stage 7)". Any other changed assertion is a defect to revert.
        AFTER THE WAVES: cargo fmt --manifest-path loom/Cargo.toml --all; run LOOM_LEDGER_TIGHTEN=1 cargo test --manifest-path loom/Cargo.toml --test maintainability so the ledger rows of code this stage shrank or moved are lowered before the gate, and stage loom/maintainability-baseline.txt with the change; spawn ONE loom-software-engineer with any failing test output; one loom check shared-types beside the review rounds.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too) and stale-knowledge notes for the token and id topics; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "loom/src/**"
        - "loom/tests/**"
        - "loom-hooks/_stage_lookup.sh"
        - "loom/maintainability-baseline.txt"
      before_stage:
        - command: "rg -q 'struct TokenUsage' loom/src/commands"
          description: "the private usage token type in commands/usage is still present"
      after_stage:
        - command: "! rg -q -w -e TokenCounts -e TokenTotals -e ClaudeLine loom/src"
          description: "the duplicate token types and the line twin are gone"
        - command: "! rg -q 'struct TokenUsage' loom/src/commands"
          description: "the private usage token type in commands/usage is gone"
        - command: "! rg -q 'fn parse_at' loom/src/plan_stats"
          description: "plan_stats uses the one RFC 3339 parser"
        - command: "! rg -q 'fn clamp_from_front' loom/src/orchestrator/spawner.rs"
          description: "the tail clamp has one owner"
        - command: "! rg -q is_lower_hex loom/src/host_verify loom/src/orchestrator"
          description: "the hex check lives in validation::lower_hex"
        - command: "! rg -q 'stage.(auto_merge|contracts|harness) = definition' loom/src"
          description: "Stage::from_definition copies the shared fields through one macro"
        - command: "! rg -q 'auto_merge: stage[.]auto_merge|harness: stage[.]harness' loom/src/fs/stage_loading.rs"
          description: "definition_from_stage copies the shared fields through the same macro"
      artifacts:
        - "loom/src/models/stage/shared_fields.rs"
      wiring:
        - source: "loom/src/models/stage/methods.rs"
          pattern: "copy_shared_stage_fields!(definition => stage)"
          literal: true
          description: "Stage::from_definition copies the shared fields through the one list"
        - source: "loom/src/fs/stage_loading.rs"
          pattern: "copy_shared_stage_fields!(stage => definition)"
          literal: true
          description: "definition_from_stage copies the shared fields through the one list"
        - source: "loom/src/plan/schema/validation.rs"
          pattern: "validate_stage_id"
          literal: true
          description: "plan validation applies the stage-id rule"
        - source: "loom/src/native_worker/ids.rs"
          pattern: "crate::validation::validate_stage_id"
          literal: true
          description: "the native worker stage-id check calls the one rule"
        - source: "loom/src/commands/subagents/metrics.rs"
          pattern: ".resident()"
          literal: true
          description: "subagent metrics count resident tokens through ClaudeUsage::resident"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml --all-targets"
          timeout_secs: 1800
        - "cargo test --manifest-path loom/Cargo.toml --lib tokens::"
        - "cargo test --manifest-path loom/Cargo.toml --lib provider_data::"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::usage::"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --lib validation::"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --lib parser::"
        - "cargo test --manifest-path loom/Cargo.toml --lib models::stage::"
        - "cargo test --manifest-path loom/Cargo.toml --lib fs::stage_loading::"
        - "cargo test --manifest-path loom/Cargo.toml --lib completions::dynamic"
        - "cargo test --manifest-path loom/Cargo.toml --lib utils::"
        - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::ids"
        - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::index::"
        - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::admission::"
        - "cargo test --manifest-path loom/Cargo.toml --lib commands::usage::codex_provider::tests::codex_cache_write_is_not_fresh_input"
        - "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::metrics::tests::peak_resident_tokens_counts_split_cache_creation"
        - "cargo test --manifest-path loom/Cargo.toml --lib completions::dynamic::tests::tests_stage::stage_completion_reads_status_through_the_frontmatter_splitter"
        - "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::metrics"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::"
        - "cargo test --manifest-path loom/Cargo.toml --lib codex_lifecycle::"
        - "cargo test --manifest-path loom/Cargo.toml --lib quota::claude"
        - "cargo test --manifest-path loom/Cargo.toml --lib handoff::completion"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_session::model"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_session::transcript"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_stats::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::pressure::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::ids"
        - "cargo test --manifest-path loom/Cargo.toml --lib planning::guidance"
        - "cargo test --manifest-path loom/Cargo.toml --lib planning::summary::"
        - "cargo test --manifest-path loom/Cargo.toml --lib planning::trace"
        - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::tick"
        - "cargo test --manifest-path loom/Cargo.toml --lib relay::"
        - "cargo test --manifest-path loom/Cargo.toml --lib fs::inbox"
        - "cargo test --manifest-path loom/Cargo.toml --lib fs::memory"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --lib git::signing"
        - "cargo test --manifest-path loom/Cargo.toml --lib cache_contract"
        - command: "cargo test --manifest-path loom/Cargo.toml --doc validation::validate_id"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      contracts:
        - id: stage-id-rule-is-one-rule
          file: loom/src/validation/ids_contract_tests.rs
          test: validation::ids_contract_tests::stage_id_rule_is_one_rule
          scenario: "validate_stage_id and native_worker::ids::validate_stage_id both return Err for -x, _x, an empty string, a/b and a..b and Ok for build-api and x_1; for every one of those inputs validate_stage_id(id).is_ok() implies agent_state::is_safe_id(id); validate_id(\"_x\"), validate_id(\"-x\") and clap_id_validator(\"_fixture\") stay Ok, so a session argument keeps its accept set"
          rejects: "a stage-id check that accepts a leading - or _, so a plan passes validation with a stage id the lease and codex authorization code later refuse; and a fix that tightens validate_id itself, which refuses an existing session id at CLI parse time"
        - id: lower-hex-refuses-uppercase
          file: loom/src/validation/ids_contract_tests.rs
          test: validation::ids_contract_tests::lower_hex_refuses_uppercase
          scenario: "lower_hex on abc123 with lengths [6], ABC123 with [6], abc12 with [6, 8], an empty string with [0] and a 64-character digest with [40, 64]"
          rejects: "a check built on is_ascii_hexdigit, which accepts uppercase digests that then miss the lowercase names on disk"
        - id: resident-counts-split-cache-creation
          file: loom/src/provider_data/claude_contract_tests.rs
          test: provider_data::claude_contract_tests::resident_counts_split_cache_creation
          scenario: "claude::parse on a usage object with input_tokens 10, cache_read_input_tokens 5 and only cache_creation { ephemeral_5m_input_tokens: 100, ephemeral_1h_input_tokens: 50 }; resident() of the first tuple element is 165"
          rejects: "summing the three flat fields, which reads no cache-creation tokens from a transcript that reports only the split form"
        - id: claude-parse-reconciles-the-cache-split
          file: loom/src/provider_data/claude_contract_tests.rs
          test: provider_data::claude_contract_tests::claude_parse_reconciles_the_cache_split
          scenario: "claude::parse with split 100/50 and (a) no flat cache_creation_input_tokens: cache_creation 150, flag false; (b) flat 0: 150, false; (c) flat 150: cache_creation 150, ephemeral_5m 100, ephemeral_1h 50, false; (d) flat 120: cache_creation 120, ephemeral_5m 120, ephemeral_1h 0, true; and (e) flat 7 with split u64::MAX and 1: cache_creation 7, ephemeral_5m 7, ephemeral_1h 0, true"
          rejects: "a reconciliation that reports an explicit-zero flat value as a conflict, prefers the split over a conflicting non-zero flat value, or wraps an overflowing split"
        - id: unclosed-frontmatter-is-a-typed-error
          file: loom/src/parser/frontmatter_error_contract_tests.rs
          test: parser::frontmatter_error_contract_tests::unclosed_frontmatter_is_a_typed_error
          scenario: "split_frontmatter_raw on text that opens with --- and never closes it, and on text with no opening line; downcast of each error"
          rejects: "callers that tell the two cases apart by matching the error message"

    - id: registry-safe-io
      name: "One language table and one safe file IO set"
      summary: "Language extensions, manifests, skills and registry domains come from one table, and no-follow opens, bounded reads and in-place writes each have one implementation that the scattered copies now call."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "loom"
      dependencies: ["shared-types"]
      description: |
        Build stage 8 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read doc/plans/briefs/code-quality-remediation/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is loom/; brief paths are repo-relative.
        PUBLIC SURFACE (crate-internal; the contract session writes src/language/registry_contract_tests.rs and src/fs/safe_io_contract_tests.rs from this text):
        - crate::language::registry::{LANGUAGES: &[LanguageSpec], by_extension(extension: &str) -> Option<&'static LanguageSpec>, by_id(id: &str) -> Option<&'static LanguageSpec>}; LanguageSpec has pub id: &'static str, pub extensions: &'static [&'static str], pub manifests: &'static [&'static str], pub manifest_suffixes: &'static [&'static str], pub registry_domains: &'static [&'static str] and pub skill: Option<&'static str>. The ids are rust, typescript, javascript, python, go, java, kotlin, scala, csharp, ruby, php, swift, elixir, c, cpp and dart; skill equals the id except for go (golang). kotlin: extensions kt and kts, manifests build.gradle.kts and settings.gradle.kts. scala: extensions scala and sc, manifest build.sbt. swift: extension swift, manifest Package.swift. elixir: extensions ex and exs, manifest mix.exs. dart: extension dart, manifest pubspec.yaml. rust registry_domains are crates.io, index.crates.io and static.crates.io; python are pypi.org and files.pythonhosted.org. detect_languages_from_files still answers none for the five new languages, because they have no DetectedLanguage variant. crate::language::skill_for_path(path: &str) -> Option<&'static str> returns by_extension(<extension of the path's file name>)?.skill, a glob such as src/**/*.kt included, and crate::skills::project::ProjectProfile::for_files takes each file's skill from it, so a stage scoped to src/Main.kt in a project with no Kotlin manifest selects kotlin; for the eleven languages with a variant the table's skill equals skill_name(), so their selection is unchanged.
        - crate::fs::safe_read::read_bounded_no_follow(path: &Path, max_bytes: u64) -> Result<Vec<u8>>: refuses a final path component that is a symlink, refuses a file longer than max_bytes, and never reads more than max_bytes + 1 bytes. read_to_string_no_follow(path: &Path, max_bytes: u64) -> Result<String> is the same read as text. Result is anyhow::Result; the error of an oversized file carries crate::fs::safe_read::OverLimit (error.downcast_ref::<OverLimit>() is Some), and is_not_found in the same module recognises the error of a missing path. crate::fs::locking::MAX_LOCKED_FILE_BYTES: u64 is pub(crate).
        - crate::fs::safe_fs::open_read_no_follow(path: &Path) -> std::io::Result<File> is pub(crate): it opens read-only with O_NOFOLLOW | O_NONBLOCK and nothing else, and returns the file to callers that seek, stream or inspect it; read_bounded_no_follow opens through it.
        WAVES: (1) codex units C1, C2 and C3 together; they prove their work with cargo check --lib only, because each frozen contract file names items another of the three creates, and the main agent runs the test filters once all three have returned. (2) codex unit C4 alone, on the primitives C2 left: it moves onto them the hand-rolled no-follow reads and opens outside src/fs/safe_fs and src/fs/safe_read whose flags, mode and bound equal a primitive. Codex units run gpt-6.2-sol at effort high. Territories within a wave are DISJOINT. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | C1 | Language table and its views; the file-scope skill selector reads the table | codex sol | src/language.rs; src/language/**; src/plan/schema/validation/v2_lints/registry_domains.rs; src/context/extract/dialect.rs; src/skills/project/scope.rs; src/skills/project/tests.rs | common.md | doc/plans/briefs/code-quality-remediation/registry-safe-io/c1-language-table.md |
        | C2 | Safe IO primitives: one opener, one bounded read, one in-place writer | codex sol | src/fs/safe_fs.rs; src/fs/safe_fs/**; src/fs/safe_read.rs; src/fs/safe_read/**; src/fs/lexical.rs; src/fs/mod.rs; src/fs/locking.rs | common.md | doc/plans/briefs/code-quality-remediation/registry-safe-io/c2-safe-io-primitives.md |
        | C3 | State-directory readers and writers moved onto the primitives; the agent-chosen reads bounded | codex sol | src/orchestrator/signals/helpers.rs; src/orchestrator/signals/crud.rs; src/orchestrator/signals/merge.rs; src/orchestrator/signals/recovery_parsing.rs; src/orchestrator/adjudication/record.rs; src/orchestrator/adjudication/record_tests.rs; src/fs/stage_store/**; src/daemon/server/status.rs; src/fs/memory/storage.rs; src/fs/memory/storage_tests.rs; src/fs/dispute_lock.rs; src/plan/amendment/journal.rs; src/commands/stage/dispute_criteria.rs; src/commands/stage/dispute_criteria_tests.rs; src/commands/stage/adjudicate.rs; src/commands/stage/adjudicate_tests.rs; src/fs/memory/mod.rs; src/fs/session_files/exact.rs; src/fs/stage_loading.rs; src/orchestrator/merge_lifecycle/orphans.rs; src/orchestrator/signals/tests.rs | common.md | doc/plans/briefs/code-quality-remediation/registry-safe-io/c3-call-sites.md |
        | C4 | Hand-rolled no-follow reads and directory opens moved onto the primitives | codex sol | src/fs/jsonl_spool.rs; src/verify/review/gate.rs; src/plan_session/owner_watch.rs; src/stage_cache/base_checkout.rs; src/orchestrator/core/inbox_drain/entry.rs; src/tokens/tail.rs; src/commands/hook/blocks.rs; src/verify/criteria/cache_fingerprint.rs; src/pressure/record.rs; src/models/forward_receipt/load.rs; src/os_confine/scratch/marker.rs | common.md | doc/plans/briefs/code-quality-remediation/registry-safe-io/c4-open-sites-a.md |

        C2's signatures are pinned in its brief and quoted in C3's, so both start together. A site moves onto a primitive only when the primitive's open flags, mode and bound equal what the site has today; a site that differs stays, and C4's brief groups those with the reason (a descriptor kept for a lock, an owner or link check, an append with a kept descriptor, a blocking open). Nine plain read-only opens that keep the file for a seek or a stream move onto open_read_no_follow, the open expression only. No tree remover is added or moved. The capped remover that exists (safe_remove_tree_in_workdir: 4096 entries, 64 levels) cannot take the place of std::fs::remove_dir_all where a session fills the directory (the relay inbox and scratch directories that loom clean removes, the inbox drain) or where the tree is a checkout, and the other removers restore modes or have no entry cap, which their callers need; a new public remover with no caller would be dead code. Of the three agent-chosen reads, --verdict-file (in record_verdict and in the relay's relay_verdict) takes the 4 MiB log bound and is refused above it, a named behaviour change, because a cut JSON document is useless; --failure-output is read as a prefix through the no-follow opener (a file larger than 4 KiB plus four bytes is cut, never refused), which is what the command already shipped. create_journal has no caller outside tests, so it is deleted with its re-export; append_entry already creates the journal with mode 0600. Three more state reads move onto read_to_string_no_follow: load_session_exact_unlocked in fs/session_files/exact.rs, the per-file read in fs/stage_loading.rs and the stage read in orchestrator/merge_lifecycle/orphans.rs. The replacement-file read in commands/stage/dispute_kinds.rs already goes through a bounded no-follow read and stays. The census, context, preflight and install-root manifest lists, the grammar dialects and the test profiles are left as they are (plan section Findings not adopted).
        INTEGRITY: expected TI-edit on the two registry_domains assertions of language::tests::test_registry_domains, which gain index.crates.io and files.pythonhosted.org; file ONE loom stage dispute-integrity registry-safe-io, reason "the suggested registry domains gain the two hosts the plan lint already requires, and the test of the deleted create_journal is removed (plan stage 8)". The second event is TI-decl-rust on fs::memory::tests::test_create_and_read_journal in src/fs/memory/mod.rs, deleted with create_journal; the other tests of that file lose only their create_journal setup line (append_entry creates the journal), and test_list_journals keeps its assertions. The inline tests of src/commands/stage/adjudicate.rs move unchanged into src/commands/stage/adjudicate_tests.rs, and two tests are added there. Adding the five languages to the extension table changes no existing answer of language_for_path, which still maps them to none, and the census boundaries stay as they are. One named behaviour change: ProjectProfile::for_files now gives a file with one of the five extensions the table's skill instead of none; no existing test pins the old answer, and C1 adds skills::project::tests::file_only_scope_selects_the_table_skill. C2 moves locked_update onto read_to_string_no_follow with its missing-file-as-empty branch kept, and adds fs::locking::tests::locked_update_creates_an_absent_file and failed_modifier_leaves_the_old_bytes.
        AFTER THE WAVES: cargo fmt --all; run LOOM_LEDGER_TIGHTEN=1 cargo test --test maintainability so the ledger rows of code this stage shrank or moved are lowered before the gate, and stage maintainability-baseline.txt with the change; once every wave has returned, run cargo build --all-targets and then cargo test --lib language::registry_contract_tests and cargo test --lib fs::safe_io_contract_tests (the contract files are frozen and fail to compile until the last unit that creates what they name has returned); spawn ONE loom-software-engineer with the reported call sites and any failing test output; one loom check registry-safe-io beside the review rounds. One reviewer uses the security-audit skill on each moved open: the flags before and after, and that no bounded read grew its bound.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too) and stale-knowledge notes for the safe-IO and language topics; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "src/**"
        - "tests/**"
        - "maintainability-baseline.txt"
      acceptance:
        - command: "cargo build --all-targets"
          timeout_secs: 1800
        - "cargo test --lib language::"
        - "cargo test --lib skills::"
        - "cargo test --lib skills::project::tests::file_only_scope_selects_the_table_skill"
        - "cargo test --lib fs::locking::tests::locked_update_creates_an_absent_file"
        - "cargo test --lib fs::locking::tests::failed_modifier_leaves_the_old_bytes"
        - command: "cargo test --lib fs::"
          timeout_secs: 1200
        - command: "cargo test --lib orchestrator::signals::"
          timeout_secs: 1200
        - "cargo test --lib plan::amendment"
        - command: "cargo test --lib commands::stage::"
          timeout_secs: 1200
        - command: "cargo test --lib orchestrator::adjudication::"
          timeout_secs: 1200
        - command: "cargo test --lib daemon::server::"
          timeout_secs: 1200
        - "cargo test --lib verify::review::"
        - command: "cargo test --lib plan_session::"
          timeout_secs: 1200
        - "cargo test --lib stage_cache::"
        - command: "cargo test --lib orchestrator::core::inbox_drain"
          timeout_secs: 900
        - "cargo test --lib orchestrator::merge_lifecycle"
        - "cargo test --lib plan::schema::validation::v2_lints"
        - "cargo test --lib tokens::"
        - "cargo test --lib models::forward_receipt"
        - "cargo test --lib pressure::record"
        - command: "cargo test --lib commands::hook::"
          timeout_secs: 900
        - "cargo test --lib os_confine::"
        - "cargo test --lib verify::criteria::cache"
        - "cargo test --test maintainability"
        - command: "cargo clippy --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps"
          timeout_secs: 1800
      before_stage:
        - command: "rg -q 'const CRATES' src/plan/schema/validation/v2_lints/registry_domains.rs"
          description: "the plan lint still owns its registry domain constants"
        - command: "rg -q 'fn create_journal' src/fs/memory/storage.rs"
          description: "the journal creator that has no production caller is still present"
      after_stage:
        - command: "! rg -q 'crates[.]io|pypi[.]org|npmjs[.]org|proxy[.]golang[.]org|maven[.]apache|gradle[.]org|nuget[.]org|packagist[.]org|rubygems[.]org' src/language.rs src/plan/schema/validation/v2_lints/registry_domains.rs"
          description: "registry hosts live only in the language table"
        - command: "! rg -q 'fn open_no_follow|fn read_opened' src/fs/locking.rs"
          description: "locking reads through the shared bounded read"
        - command: "! rg -q 'custom_flags' src/fs/jsonl_spool.rs src/verify/review/gate.rs src/plan_session/owner_watch.rs src/tokens/tail.rs src/commands/hook/blocks.rs src/verify/criteria/cache_fingerprint.rs src/models/forward_receipt/load.rs"
          description: "the moved opens call the shared opener"
        - command: "! rg -q 'create_journal' src"
          description: "the unused journal creator and its re-export are gone"
        - command: "! rg -q 'fs::read_to_string' src/commands/stage/adjudicate.rs"
          description: "the relay reads the verdict draft through the bounded no-follow read"
      artifacts:
        - "src/language/registry.rs"
      wiring:
        - source: "src/language.rs"
          pattern: "registry::by_extension"
          literal: true
          description: "extension lookup reads the language table"
        - source: "src/language/evidence.rs"
          pattern: "registry::by_id"
          literal: true
          description: "manifest evidence reads the language table"
        - source: "src/plan/schema/validation/v2_lints/registry_domains.rs"
          pattern: "registry::by_id"
          literal: true
          description: "the plan lint reads its registry domains from the language table"
        - source: "src/fs/locking.rs"
          pattern: "read_to_string_no_follow"
          literal: true
          description: "locked_read and locked_update use the bounded no-follow read"
        - source: "src/skills/project/scope.rs"
          pattern: "crate::language::skill_for_path"
          literal: true
          description: "the file-scope skill selector reads the language table's skill field"
        - source: "src/orchestrator/signals/crud.rs"
          pattern: "safe_locked_write_in_workdir"
          literal: true
          description: "signal updates write through the no-follow locked writer"
        - source: "src/orchestrator/adjudication/record.rs"
          pattern: "read_to_string_no_follow"
          literal: true
          description: "the verdict file is read bounded and without following a link"
        - source: "src/commands/stage/adjudicate.rs"
          pattern: "read_to_string_no_follow"
          literal: true
          description: "the relayed verdict draft is read bounded and without following a link"
        - source: "src/commands/stage/dispute_criteria.rs"
          pattern: "open_read_no_follow"
          literal: true
          description: "the failure-output file is opened without following a link"
        - source: "src/fs/jsonl_spool.rs"
          pattern: "read_bounded_no_follow"
          literal: true
          description: "the spool reader calls the shared bounded read"
        - source: "src/tokens/tail.rs"
          pattern: "open_read_no_follow"
          literal: true
          description: "the tail readers call the shared opener"
      contracts:
        - id: kotlin-source-has-a-language
          file: src/language/registry_contract_tests.rs
          test: language::registry_contract_tests::kotlin_source_has_a_language
          scenario: "by_extension for kt, scala, swift, ex and dart, and by_id for each returned id; the manifests and skill of each"
          rejects: "a table copied from the old tuples, where these five languages have manifests and test profiles and no extension entry"
        - id: file-scope-selects-the-table-skill
          file: src/language/registry_contract_tests.rs
          test: language::registry_contract_tests::file_scope_selects_the_table_skill
          scenario: "crate::skills::project::ProjectProfile { root: <TempDir>, types: vec![], packages: vec![], truncated: false }.for_files on each of src/Main.kt, src/App.scala, Sources/App.swift, lib/app.ex and lib/main.dart returns one ProjectType whose kind is kotlin, scala, swift, elixir and dart; on src/**/*.rs it returns kind rust; and language::skill_for_path(\"Makefile\") is None"
          rejects: "a table whose new rows are converted to None on the way to DetectedLanguage, so a stage scoped to a Kotlin file with no manifest gets no Kotlin skill while kotlin-source-has-a-language passes"
        - id: rust-registry-domains-match-the-lint
          file: src/language/registry_contract_tests.rs
          test: language::registry_contract_tests::rust_registry_domains_match_the_lint
          scenario: "registry_domains of the rust and python entries"
          rejects: "a suggestion list without index.crates.io or files.pythonhosted.org, which the plan lint then reports as missing"
        - id: bounded-read-refuses-a-symlink
          file: src/fs/safe_io_contract_tests.rs
          test: fs::safe_io_contract_tests::bounded_read_refuses_a_symlink
          scenario: "a TempDir with a regular file and a symlink to it; read_bounded_no_follow on each"
          rejects: "std::fs::read on an agent-chosen path, which follows the link to any file the daemon can read"
        - id: bounded-read-refuses-an-oversized-file
          file: src/fs/safe_io_contract_tests.rs
          test: fs::safe_io_contract_tests::bounded_read_refuses_an_oversized_file
          scenario: "a 5,000-byte file read with max_bytes 4,096 (the error downcasts to crate::fs::safe_read::OverLimit) and with max_bytes 5,000; and, gated #[cfg(target_os = \"linux\")], read_bounded_no_follow(Path::new(\"/proc/self/status\"), 16), a regular file whose size reads 0, returns Err"
          rejects: "a read that trusts the file size and then reads to the end"

    - id: file-shape
      name: "Ledger rows, fragments and argument lists"
      summary: "Every production row of the size ledger is retired by splitting along responsibilities, seventeen files that exist only to dodge the line cap are merged back, and sixteen long argument lists become parameter structs, with signal text unchanged byte for byte."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "loom"
      dependencies: ["registry-safe-io"]
      description: |
        Build stage 9 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read its Decision 1, doc/plans/briefs/code-quality-remediation/common.md and doc/plans/briefs/code-quality-remediation/file-shape/shape.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is loom/; brief paths are repo-relative.
        THREE JOBS, done by each worker inside the directories it owns: (a) retire every production row of maintainability-baseline.txt found there (file rows by moving inline tests out and splitting at the seams the brief names; function rows by extracting named helpers); (b) merge each single-caller fragment the brief lists into its parent or its one caller, and where that file then passes 400 lines split it at the seam the brief names; (c) remove each clippy::too_many_arguments allow: sixteen functions take 8 or more arguments and get a parameter struct (reusing the struct the brief names where one exists); six take exactly 7, where the lint does not fire, and lose the attribute only.
        PUBLIC SURFACE (the contract session writes tests/file_shape_contracts.rs, src/orchestrator/signals/format/sections_contract_tests.rs and src/plan/schema/validation/order_contract_tests.rs from this text, and adds #[cfg(test)] mod sections_contract_tests; to src/orchestrator/signals/format/mod.rs and #[cfg(test)] mod order_contract_tests; to src/plan/schema/validation.rs):
        - tests/file_shape_contracts.rs reads text through env!("CARGO_MANIFEST_DIR"). After this stage: no line of maintainability-baseline.txt names a production path (a test path is one the scanner's is_test_path accepts: some path component, with a file extension removed, is tests, or starts with tests_ or test_, or ends with _tests, and is not impact_tests, wiring_tests or zero_tests); no file under src/ contains clippy::too_many_arguments, and neither Cargo.toml nor a clippy.toml or .clippy.toml (when one exists) names too_many_arguments or too-many-arguments-threshold; and these files do not exist: src/commands/stage/complete_cache.rs, src/commands/stage/complete_impact.rs, src/commands/stage/complete_resolved.rs, src/commands/stage/complete_verification.rs, src/commands/stage/skip_retry_report.rs, src/commands/usage/forward_join_native.rs, src/commands/subagents/render_forward.rs, src/cli/types_target.rs, src/cli/types_project.rs, src/cli/types_status_web.rs, src/cli/types_stage_review.rs, src/cli/types_stage_contracts.rs, src/native_worker/supervisor/teardown_mac.rs, src/relay/payload_native.rs, src/orchestrator/core/loop_recovery/child_disposition.rs, src/fs/memory/export_suggestions.rs, src/fs/knowledge/catalog/prose_walk.rs.
        - crate::orchestrator::signals::format::sections is a directory module with semi_stable.rs, dynamic.rs and recitation.rs. format_semi_stable_section, format_dynamic_section and format_recitation_section keep their names, signatures, visibility and output bytes. sections::semi_stable::STAGE_MEMORY_TABLE: &str, visible as pub(in crate::orchestrator::signals::format), is the whole static Stage Memory block, from its heading to the auto-memory warning. The contract test builds the three sections for one fixture with create_test_session, create_test_stage and create_test_worktree of src/orchestrator/signals/tests.rs over a worktree path that does not exist (the dynamic section canonicalizes it), and compares each to bytes the contract writer records from the tree as it stands when the contract is written. The fixtures set these EmbeddedContext fields (all others stay at Default): the standard-stage semi-stable call has implementers listing codex and claude, subagent_timeout_secs Some(900), ultracode true, a sandbox_summary and one skill_recommendations entry; the knowledge-distill semi-stable call has knowledge_tree_empty true; one more semi-stable call uses StageType::Knowledge with knowledge_tree_empty false. The dynamic and recitation calls set plan_overview, cross_stage_summary, dependency_findings, model_budget, memory_content, context_tokens and context_ceiling_tokens, and one parsed_handoff (HandoffV2) whose lists are all non-empty with a | inside one decision and one rationale; two more dynamic calls cover the handoff_content branch and the handoff_file branch with git_history Some(..). The test asserts that the worktree path does not exist before it builds the sections. Before the contract is frozen the writer copies the test under a temporary module name, removes the lines that name STAGE_MEMORY_TABLE, runs that copy on the unchanged tree and sees it pass, then deletes the copy; the frozen file keeps those lines. Until the stage's units have created STAGE_MEMORY_TABLE the frozen file does not compile, and shape.md tells each unit what to do meanwhile.
        - crate::plan::schema::validation keeps pub fn validate(metadata: &LoomMetadata) -> Result<(), Vec<ValidationError>> with the same errors in the same order. crate::plan::schema::validation::stage_rules::push_stage_errors(stage: &StageDefinition, stage_ids: &HashSet<&String>, errors: &mut Vec<ValidationError>) -> bool covers the per-stage rules from identity through the truth checks and returns false when the stage id is empty and nothing else was checked; the goal rule (which reads all stages) and the later per-stage rules are separate functions the T1 brief names. The contract test validates one plan with an empty stage name, a duplicate implementer, an unknown dependency and a traversing working_dir, and a second plan whose only defect is a dependency cycle between two stages (the cycle check runs only when no other error exists), and compares each full message list to the list the contract writer records from the tree as it stands when the contract is written. A third plan pins the order between rule groups: version 3 with stages a and b, where a is a standard stage with no acceptance, no artifacts and no goal checks, sets bug_fix true without regression_test and lists skills [""], and b has an empty name and one acceptance criterion that raises no error (an empty skill name is reported the same way whether or not a skill index is installed, which a named skill would not be). Its recorded list shows, in this order: the unsupported-version error, the goal-rule error of a, the bug_fix error of a, the empty-name error of b, then the empty-skill-name error of a; any further message the tree produces is recorded in its place. The test is one function, validation_errors_keep_their_order, over the three plans and the push_stage_errors call. Before the contract is frozen the writer copies the test under a temporary module name, removes the lines that name push_stage_errors, runs that copy on the unchanged tree and sees it pass, then deletes the copy; the frozen file keeps those lines.
        BEFORE THE WAVES, on the untouched tree and after the contract session: from loom/, with cargo run -q -- <args> redirected into one file each under $LOOM_SCRATCH_DIR/file-shape-help-before/, save the output of root.txt (--help), init.txt (init --help), clean.txt (clean --help), handoff.txt (handoff --help), status.txt (status --help), stage.txt (stage --help), stage-contracts.txt (stage contracts --help), stage-review.txt (stage review --help), project.txt (project --help) and target.txt (target --help); the T9 brief diffs against these files. AFTER THE WAVES, once the tree compiles, save the same ten outputs into $LOOM_SCRATCH_DIR/file-shape-help-after/ and run diff -r between the two directories; any difference goes to the loom-software-engineer with the diff.
        WAVES: one wave of fourteen codex units with no ordering between them. Start them in table order, six at a time, and start the next as each returns; compile the tree once all have returned. Codex units run gpt-6.2-sol at effort high. Territories are DISJOINT. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | T1 | Plan validation split | codex sol | src/plan/schema/**; src/plan/parser/** | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t1-plan-validation.md |
        | T2 | Signal sections and the stable prefixes | codex sol | src/orchestrator/signals/format/**; src/orchestrator/signals/cache.rs; src/orchestrator/signals/cache/**; src/orchestrator/signals/knowledge.rs | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t2-signal-sections.md |
        | T3 | Signal generation and parsing | codex sol | src/orchestrator/signals/generate.rs; src/orchestrator/signals/parse.rs; src/orchestrator/signals/crud.rs; src/orchestrator/signals/recovery.rs; src/orchestrator/signals/recovery_parsing.rs; src/orchestrator/signals/mod.rs; src/orchestrator/signals/types.rs | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t3-signal-generation.md |
        | T4a | Orchestrator core, monitor, retry, merge attribution, spawner | codex sol | src/orchestrator/core/**; src/orchestrator/monitor/**; src/orchestrator/retry.rs; src/orchestrator/merge_attribution.rs; src/orchestrator/merge_attribution/**; src/orchestrator/spawner.rs | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t4a-orchestrator-core.md |
        | T4b | Terminal launch wrapper and its call sites | codex sol | src/orchestrator/terminal/** | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t4b-terminal-and-adjudication.md |
        | T5a | Stage commands | codex sol | src/commands/stage/** | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t5a-stage-commands.md |
        | T5b | Hook, usage, subagent and handoff commands | codex sol | src/commands/hook/**; src/commands/usage/**; src/commands/subagents/**; src/commands/handoff/** | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t5b-usage-and-hook-commands.md |
        | T6 | Sandbox config and stage model files | codex sol | src/sandbox/**; src/git/**; src/models/** | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t6-sandbox-git-models.md |
        | T7 | Init, clean, repair, resume, sessions, graph and knowledge commands | codex sol | src/commands/init/**; src/commands/clean/**; src/commands/repair.rs; src/commands/repair/**; src/commands/resume.rs; src/commands/resume/**; src/commands/sessions.rs; src/commands/graph/**; src/commands/knowledge/** | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t7-workspace-commands.md |
        | T8 | Status commands, the terminal UI, the foreground run config | codex sol | src/commands/status/**; src/commands/status.rs; src/status/**; src/commands/run/foreground.rs | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t8-status.md |
        | T9 | CLI types, daemon server, user config | codex sol | src/cli/**; src/daemon/**; src/user_config/** | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t9-cli-and-daemon.md |
        | T10 | fs outside memory and knowledge, codex, skills | codex sol | src/fs/work_dir.rs; src/fs/work_dir/**; src/fs/permissions/**; src/fs/stage_store/**; src/fs/session_files.rs; src/fs/session_files/**; src/fs/work_integrity.rs; src/fs/work_integrity/**; src/codex.rs; src/codex_backend.rs; src/skills/** | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t10-fs-and-codex.md |
        | T11 | verify, native_worker, handoff, relay, shell setup, memory files | codex sol | src/verify/**; src/native_worker/**; src/handoff/**; src/relay/**; src/completions/**; src/fs/memory/** | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t11-verify-workers-relay.md |
        | T12 | context, planning session, knowledge files, tokens | codex sol | src/context/**; src/plan_session/**; src/fs/knowledge/**; src/tokens/** | shape.md | doc/plans/briefs/code-quality-remediation/file-shape/t12-context-session-knowledge.md |

        When a function that gets a parameter struct is called from another territory, both briefs pin the new signature and each unit edits only the files its own brief lists; a brief lists every file outside its row that it edits, and no two briefs list the same one. Two ledger rows are test functions inside production files: test_parse_plan_with_all_fields (src/plan/parser/mod.rs) moves its fixture literal into the helper all_fields_plan, and test_classify_failure (src/orchestrator/retry.rs), which is eighteen assertions in nine groups and no set-up, splits along its group comments into three tests; every assertion statement stays as written. One fragment merges with a split at a seam by responsibility: forward_join_native.rs folds into forward_join.rs, and the receipt-loading functions leave it as src/commands/usage/forward_join_receipts.rs.
        INTEGRITY: test bodies do not change apart from the all_fields_plan helper and the three-way split of test_classify_failure, plus the argument list of a call and the use line that a parameter struct forces, never an assertion statement. A test that moves out of a production file into a test file moves verbatim, name and attributes included, so the move cancels; a changed assertion is a defect to revert. The size ledger only loses rows.
        AFTER THE WAVES: cargo fmt --all; run LOOM_LEDGER_TIGHTEN=1 cargo test --test maintainability so the ledger rows of code this stage shrank or moved are lowered before the gate, and stage maintainability-baseline.txt with the change; once every wave has returned, run cargo build --all-targets and then cargo test --lib orchestrator::signals::format::sections_contract_tests, cargo test --lib plan::schema::validation::order_contract_tests and cargo test --test file_shape_contracts (the lib contract files are frozen and fail to compile until the last unit that creates what they name has returned); run the macOS cross-clippy recipe of Decision 12 and fix each finding in a macOS-gated file by gating or moving the item; spawn ONE loom-software-engineer with any failing test output and with every clippy::too_many_arguments allow that rg -n clippy::too_many_arguments src still finds (modules earlier stages added, such as src/hooks and src/os_confine, belong to no row: it gives a function of 8 or more parameters a parameter struct and deletes the attribute of one with 7 or fewer; the main agent may instead hand such a module to the unit owning its nearest parent directory); one loom check file-shape beside the review rounds. One reviewer checks that each split follows a responsibility named in its file's module comment, that no function was cut at an arbitrary line, and reads the regrouped Stage::default literal of src/models/stage field by field against the tree before the stage.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too) and a stale-knowledge note per knowledge section that names a split or merged file; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "src/**"
        - "tests/**"
        - "maintainability-baseline.txt"
      acceptance:
        - command: "cargo build --all-targets"
          timeout_secs: 1800
        - command: "cargo test --lib plan::schema::"
          timeout_secs: 900
        - command: "cargo test --lib orchestrator::signals::"
          timeout_secs: 1200
        - command: "cargo test --lib sandbox::"
          timeout_secs: 900
        - command: "cargo test --lib git::worktree::"
          timeout_secs: 900
        - "cargo test --lib models::stage::"
        - command: "cargo test --lib orchestrator::retry"
          timeout_secs: 900
        - command: "cargo test --lib orchestrator::monitor::tests::"
          timeout_secs: 900
        - command: "cargo test --lib commands::stage::skip_retry"
          timeout_secs: 900
        - command: "cargo test --lib commands::stage::dispute"
          timeout_secs: 900
        - command: "cargo test --lib commands::usage::"
          timeout_secs: 900
        - command: "cargo test --lib commands::subagents::render"
          timeout_secs: 900
        - command: "cargo test --lib commands::hook::forward"
          timeout_secs: 900
        - command: "cargo test --lib context::"
          timeout_secs: 1200
        - "cargo test --lib relay::"
        - "cargo test --lib completions::"
        - "cargo test --lib fs::memory::"
        - "cargo test --lib cli::"
        - "cargo test --lib verify::goal_backward::"
        - "cargo test --test maintainability"
        - command: "cargo clippy --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps"
          timeout_secs: 1800
      contracts:
        - id: production-ledger-rows-are-retired
          file: tests/file_shape_contracts.rs
          scenario: "reads maintainability-baseline.txt and lists every row whose path is not a test path"
          rejects: "a stage that splits the named monoliths and leaves the other production file and function rows in the ledger"
        - id: single-caller-fragments-are-merged
          file: tests/file_shape_contracts.rs
          scenario: "checks each fragment path named in the stage description against the file system"
          rejects: "a fragment kept as a private child because merging it would need the parent split at a real seam"
        - id: no-too-many-arguments-allow
          file: tests/file_shape_contracts.rs
          scenario: "walks src/ and lists every file containing clippy::too_many_arguments, then lists Cargo.toml, clippy.toml and .clippy.toml when they name too_many_arguments or too-many-arguments-threshold"
          rejects: "fixing the ten longest signatures and leaving the other twelve allows"
        - id: signal-sections-keep-their-bytes
          file: src/orchestrator/signals/format/sections_contract_tests.rs
          test: orchestrator::signals::format::sections_contract_tests::signal_sections_keep_their_bytes
          scenario: "one standard-stage fixture, one knowledge-distill fixture with the empty-tree box and one knowledge-stage fixture; the semi-stable, dynamic and recitation sections of each compared to recorded bytes, the dynamic and recitation calls covering every handoff branch, and STAGE_MEMORY_TABLE found inside the standard semi-stable section"
          rejects: "a split that corrects a misaligned box border, drops a trailing blank line or reorders two sub-sections or two of the seven structured-handoff parts"
        - id: validation-errors-keep-their-order
          file: src/plan/schema/validation/order_contract_tests.rs
          test: plan::schema::validation::order_contract_tests::validation_errors_keep_their_order
          scenario: "the four-defect plan, the cycle-only plan and the three-group plan of the stage description, each validated once; each message list compared to its recorded list, and push_stage_errors called on a stage with an empty id"
          rejects: "rule groups run in a new order (plan, identity-to-truth, goal, late, declared skills), or a rule that still runs on a stage whose id is empty"

    - id: test-suite
      name: "Shared test support and fewer wording pins"
      summary: "Test files share one executable-writer and the byte-equal fixtures, doctrine tests read their prose from one module, the codex deadline has one constant, and one hook test stops spawning a shell 314 times."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "loom"
      dependencies: ["file-shape"]
      description: |
        Build stage 10 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read doc/plans/briefs/code-quality-remediation/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is loom/; brief paths are repo-relative.
        PUBLIC SURFACE (the contract session writes src/test_support/contract_tests.rs and src/codex/limits_contract_tests.rs from this text):
        - #[cfg(test)] pub(crate) mod test_support, declared in src/lib.rs: write_executable(path: &Path, body: &str) writes the file with mode 0o755 and panics on failure. Repository setup stays in crate::test_git; the plan adds no repository or stage fixture.
        - pub mod crate::codex::limits with pub const UNIT_DEADLINE_MS: u64 = NATIVE_DEADLINE_SECS * 1_000 (crate::native_worker::ids::NATIVE_DEADLINE_SECS) and pub const WRAPPER_WAIT_MS: u64 = UNIT_DEADLINE_MS + 60_000. loom-hooks/codex-forward.sh has exactly two --timeout-ms <n> arguments (the supervisor call and the companion status wait), each <n> equals UNIT_DEADLINE_MS, and every "<n> ms unit deadline" diagnostic equals it; in agents/loom-codex-forwarder.md every backticked number in a sentence naming timeout equals WRAPPER_WAIT_MS (at least one does) and every "waits at most <n> ms" equals UNIT_DEADLINE_MS (both files read through env!("CARGO_MANIFEST_DIR"), one directory up).
        WAVES: (1) codex units C1, C2 and C3 and W1 as loom-software-engineer, together. C1 step 1 (write_executable) and C2 step 1 (crate::codex::limits) come first in their units: until both exist the library's test build fails with errors naming `write_executable` or `limits`, so every worker proves its code with `cargo check --lib` and retries its test filters at the end; the main agent runs any filter that stayed blocked after the wave. Codex units run gpt-6.2-sol at effort high. Territories are DISJOINT. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | C1 | test_support::write_executable, the native-invocation seed helper, exact-copy helpers under src/ | codex sol | src/test_support/**; src/lib.rs; src/tokens/**; src/commands/usage/**; src/commands/status/**; src/status/data/execution_models_native_tests.rs; src/native_worker/testkit/**; src/orchestrator/adjudication/**; src/context/**; src/plan_server/**; src/commands/hook/** | common.md | doc/plans/briefs/code-quality-remediation/test-suite/c1-test-support.md |
        | C2 | Prose sources, codex limits, wording-only pins | codex sol | src/orchestrator/signals/**; src/codex.rs; src/codex/** | common.md | doc/plans/briefs/code-quality-remediation/test-suite/c2-prose-and-limits.md |
        | C3 | Integration-test helpers and the guidance-gate ledger seed | codex sol | tests/** | common.md | doc/plans/briefs/code-quality-remediation/test-suite/c3-integration-helpers.md |
        | W1 | Worktree settings test copy, Perl probes compiled on Linux, stale references | sonnet | src/git/**; src/verify/criteria/**; src/fs/permissions/sync.rs; src/fs/permissions/mod.rs | common.md | doc/plans/briefs/code-quality-remediation/test-suite/w1-probes-and-copies.md |

        Only setup is shared: a helper replaces a local one when their bodies are the same, or differ only in values the caller passes. Assertion statements stay as written. Integration tests share helpers through tests/test_support/mod.rs, which gets its own write_executable because a crate under tests/ cannot reach a cfg(test) module of the library. The native-invocation seed helper is src/native_worker/testkit/seed.rs, declared once in src/lib.rs as #[cfg(test)] crate::test_native_seed through #[path]; src/native_worker/testkit/mod.rs is not edited, because five test files load it by #[path] and nothing declares it as a crate module.
        INTEGRITY: expected events are TI-assert-rust and TI-edit on the doctrine test files whose needles C2's brief removes or rebuilds from the constants, and TI-decl-rust on the three doctrine tests C2's brief deletes or renames (block_f_states_the_refused_commit_rule, block_c_pins_the_owned_wait_contract, orchestration_review_loop_pins_followup_and_edit_exceptions) and on the two tests of the test-only extract_permissions copy. Every other needle and test of those files stays. File them in ONE loom stage dispute-integrity test-suite, reason "wording-only pins are dropped where a cross-surface or numeric invariant covers the same text, and two tests exercised a test-only copy (plan stage 10)". Every cross-surface invariant stays: command names resolve against the CLI tree, the doctrine blocks are equal across surfaces, the byte budgets hold.
        AFTER THE WAVES: cargo fmt --all; run LOOM_LEDGER_TIGHTEN=1 cargo test --test maintainability so the ledger rows of code this stage shrank or moved are lowered before the gate, and stage maintainability-baseline.txt with the change; once every wave has returned, run cargo build --all-targets and then cargo test --lib test_support::contract_tests and cargo test --lib codex::limits_contract_tests (the contract files are frozen and fail to compile until the last unit that creates what they name has returned); run the macOS cross-clippy recipe of Decision 12 and fix each finding in a macOS-gated file by gating or moving the item; spawn ONE loom-software-engineer with any failing test output; one loom check test-suite beside the review rounds. One reviewer compares each removed assertion with the invariant said to cover it.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too) and stale-knowledge notes for the test-fixture topics; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "src/**"
        - "tests/**"
        - "maintainability-baseline.txt"
      acceptance:
        - command: "cargo build --all-targets"
          timeout_secs: 1800
        - command: "cargo test --lib orchestrator::signals::"
          timeout_secs: 1200
        - command: "cargo test --lib git::worktree::"
          timeout_secs: 900
        - "cargo test --lib tokens::"
        - "cargo test --lib verify::criteria::escapees"
        - "cargo test --lib fs::permissions::sync"
        - command: "cargo test --test guidance_gate_contracts"
          timeout_secs: 900
        - "cargo test --test maintainability"
        - command: "cargo clippy --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps"
          timeout_secs: 1800
      before_stage:
        - command: "rg -q -F 'EDITS_PAST_LEDGER_CAP' tests"
          description: "the guidance-gate test still loops past the ledger row cap"
      after_stage:
        - command: "! rg -n -F 'EDITS_PAST_LEDGER_CAP' tests"
          description: "the guidance-gate test seeds its ledger instead of looping past the row cap"
        - command: "! rg -n -F 'fn extract_permissions' src/git"
          description: "the test-only copy of extract_permissions is deleted"
        - command: "! rg -n -F 'fn seed(work: &Path, stage: &str, started: bool)' src"
          description: "the three native-invocation seed copies are replaced by seed_invocation"
        - command: "test $(rg -c -F 'fn frozen_contract_fixture' src | wc -l) -eq 1"
          description: "one frozen_contract_fixture remains"
        - command: "test $(rg -c -F 'fn request(model: &str, resident_input' src | wc -l) -eq 1"
          description: "one usage test request builder remains"
        - command: "! rg -n '1500000|1560000' src/orchestrator/signals src/codex.rs"
          description: "the signal text and its tests read the codex limits constants"
        - command: "! rg -n -F -e '../../../../CLAUDE.md.template' -e '../../../../skills/loom-orchestration/SKILL.md' -e '../../../../skills/loom-plan-writer/SKILL.md' -e '../../../../agents/loom-code-reviewer.md' -e '../../../../loom-hooks/_subagent-preamble.txt' src/orchestrator/signals --glob !test_prose.rs"
          description: "the doctrine tests include their prose only through test_prose.rs"
      contracts:
        - id: write-executable-sets-the-mode
          file: src/test_support/contract_tests.rs
          test: test_support::contract_tests::write_executable_sets_the_mode
          scenario: "write_executable for a shell script in a TempDir; the file's permission bits, then the script run as a child process"
          rejects: "a helper that writes the file and leaves it 0o644, so every spawn fails with permission denied"
        - id: codex-deadline-has-one-source
          file: src/codex/limits_contract_tests.rs
          test: codex::limits_contract_tests::codex_deadline_has_one_source
          scenario: "UNIT_DEADLINE_MS against NATIVE_DEADLINE_SECS * 1000 and against each of the two --timeout-ms arguments and each unit-deadline diagnostic of loom-hooks/codex-forward.sh; WRAPPER_WAIT_MS against UNIT_DEADLINE_MS + 60000 and against each Bash timeout figure of agents/loom-codex-forwarder.md, and UNIT_DEADLINE_MS against its wait figure"
          rejects: "a forwarding script or forwarder agent file where one live timeout argument drifts while the other argument or the diagnostic still carries the constant's text"

    - id: web
      name: "Web client: shared fakes, socket core, bundle manifest"
      summary: "The web tests share two socket fakes, the three socket clients share their transport code with two reconnect defects fixed, streamed frames stop re-rendering the composer, and the bundle check reads a module list in place of searching for interface text."
      stage_type: standard
      skills: ["loom-react", "loom-typescript"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      working_dir: "."
      dependencies: ["removals"]
      description: |
        Build stage 11 of doc/plans/PLAN-code-quality-remediation.md (IN_PROGRESS- once running). Read its Decision 10 and doc/plans/briefs/code-quality-remediation/common.md first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; web commands run through cd web; brief paths are repo-relative. No Rust file changes: the Rust wire types and the shared JSON fixtures stay as they are; the one client schema edit is W1 dropping "baseconflict" from sessionTypeSchema in web/src/api/schema.ts. schema_parity.rs checks only that the client lists every daemon variant, so the retired value is pinned by the after_stage search for base.?conflict in web/src and web/dist; no test may name the retired value, since that search would then fail.
        PUBLIC SURFACE (the contract session writes the three contract files from this text):
        - web/src/test/fake-plan-socket.ts exports fakePlanSocket(options?: { sendResult?: boolean | (() => boolean) }) returning { socket, send, sent, receive(frame), resync(), count(type), resyncCount() }, where send is the vi.fn that socket.send aliases. socket has the type ReturnType<typeof connectPlanSocket> (connectPlanSocket is exported by web/src/plan/api/socket.ts; planSocketAtom in web/src/plan/state/atoms.ts holds that type). socket.send(frame) parses frame with socketCommandSchema (web/src/plan/api/schema.ts), throws on a frame the schema rejects and otherwise appends it to sent. socket.subscribe(type, handler) registers a handler; receive(frame) delivers a server frame to the handlers subscribed to frame.type; count(type) is the number of handlers currently subscribed to type.
        - web/src/test/fake-web-socket.ts exports the class FakeWebSocket (instances, last, reset; open, send, sentJson, receive, receiveJson, close, closeFromServer, fail) as the C1a brief pins it; close() fires no event.
        - web/src/plan/state/atoms.ts exports connectionPhaseAtom, a read-only atom of the phase of the connectionAtom defined in that file. connectPlanSocket(store, { WebSocketImpl }) keeps writing lastMessageAt into connectionAtom on each valid frame; web/src/plan/api/socket.contract.test.ts shows how a test opens it over a fake WebSocket with fetch stubbed for /api/server.
        - web/src/api/ws.ts: connectStatusSocket(store, { WebSocket }) takes its WebSocket constructor as deps.WebSocket. When that constructor throws, the client schedules the next attempt with the same backoff it uses after a close, and connectStatusSocket itself does not throw.
        - The build writes web/dist/.vite/modules.json, a JSON object with sorted keys that maps each chunk file name (the file of Vite's manifest) to the sorted array of web-root-relative ids of the source modules (src/plan/shell.tsx, node_modules/@xterm/xterm/lib/xterm.mjs) that rendered code into it. web/scripts/bundle-check.mjs joins it to the manifest's initial closure of each entry and fails when an id matches a forbidModules glob of web/scripts/bundle-rules.json.
        WAVES: before wave 1 the orchestrator runs, once, cd web && bun add --ignore-scripts --backend=copyfile --config=/dev/null @lezer/common@^1.5.5 (the live-preview type import needs a declared dependency; the flags are those of the provision step; it edits web/package.json and web/bun.lock, which no worker owns, and no worker runs bun). (1) codex units C1a, C2, C3 and C4 together. (2) codex units C1b, C5, C8, C6 and C7 together: they convert test files to the two fakes C1a left in web/src/test, inside directories whose wave-1 owners have returned. (3) W1 as loom-software-engineer (sonnet): formatting, the baseconflict removal, the build and the rebuilt dist. Codex units run gpt-6.2-sol at effort high. Territories within a wave are DISJOINT. Workers NEVER spawn subagents. Each prompt says: Your brief: <path>. Read it in full before anything else.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | C1a | fakePlanSocket and FakeWebSocket; fake call sites in concept and trace | codex sol | web/src/test/**; web/src/plan/concept/**; web/src/plan/trace/** | common.md | doc/plans/briefs/code-quality-remediation/web/c1a-fakes-concept-trace.md |
        | C2 | socket-core, the three clients, the reconnect defects, connectionPhaseAtom and its reader in the connection dialog | codex sol | web/src/api/**; web/src/plan/api/**; web/src/plan/state/**; web/src/plan/connection-dialog.tsx | common.md | doc/plans/briefs/code-quality-remediation/web/c2-socket-core.md |
        | C3 | Module manifest plugin and the bundle check | codex sol | web/vite.config.ts; web/scripts/** | common.md | doc/plans/briefs/code-quality-remediation/web/c3-bundle-manifest.md |
        | C4 | Chat fragment merges, phase readers in chat, the live-preview type import, the unused colour-scheme atom | codex sol | web/src/plan/chat/**; web/src/plan/editor/live-preview.ts; web/src/aurora-ui/shared/atoms/theme.ts; web/src/aurora-ui/README.md | common.md | doc/plans/briefs/code-quality-remediation/web/c4-chat-fragments.md |
        | C1b | Fake call sites in run, feature and new | codex sol | web/src/plan/run/use-run.test.ts; web/src/plan/run/use-run-subscription.test.ts; web/src/plan/run/run-dialog.test.tsx; web/src/plan/run/handoff-mounts.test.tsx; web/src/plan/feature/pages-kit.tsx; web/src/plan/feature/draft-team-panel-stop.test.tsx; web/src/plan/new/kickoff-route-kit.tsx; web/src/plan/new/kickoff-route.test.tsx; web/src/plan/new/taking-shape.test.tsx; web/src/plan/new/draft-view.test.tsx; web/src/plan/new/kickoff-route-leave.test.tsx; web/src/plan/new/review-fixes.contracts.test.tsx; web/src/plan/new/proposal.test.tsx; web/src/plan/new/kickoff-head-background.test.tsx | common.md | doc/plans/briefs/code-quality-remediation/web/c1b-fakes-run-feature-new.md |
        | C5 | Planning-socket fakes in the chat tests | codex sol | web/src/plan/chat/composer-harness.tsx; web/src/plan/chat/start-chat-test-kit.tsx; web/src/plan/chat/permission-card-test-kit.tsx; web/src/plan/chat/suggestion-cards-test-kit.tsx; web/src/plan/chat/suggestion-cards.test.tsx; web/src/plan/chat/model.test.ts; web/src/plan/chat/commands.test.ts; web/src/plan/chat/commands-set-aside.test.ts; web/src/plan/chat/transcript-delivery.test.tsx; web/src/plan/chat/pressure/pressure-test-harness.ts | common.md | doc/plans/briefs/code-quality-remediation/web/c5-fakes-chat-handles.md |
        | C8 | Fake WebSocket classes in the chat tests | codex sol | web/src/plan/chat/replay.test.tsx; web/src/plan/chat/commands.contracts.test.tsx; web/src/plan/chat/viewed-source.test.tsx; web/src/plan/chat/context.contracts.test.tsx; web/src/plan/chat/chat.contracts.test.tsx; web/src/plan/chat/new-chat.contracts.test.tsx; web/src/plan/chat/command-menu.test.tsx; web/src/plan/chat/background-list.test.tsx; web/src/plan/chat/background-line.test.tsx; web/src/plan/chat/background.contracts.test.tsx; web/src/plan/chat/background-feed-kit.ts; web/src/plan/chat/repair-contracts-kit.tsx | common.md | doc/plans/briefs/code-quality-remediation/web/c8-fake-websocket-chat.md |
        | C6 | Fake WebSocket classes in the api, plan/api, plan/state and terminal tests | codex sol | web/src/api/ws.test.ts; web/src/api/ws.contract.test.ts; web/src/api/ws-watchdog.test.ts; web/src/api/ws-bootstrap.test.ts; web/src/api/terminal.test.ts; web/src/api/terminal.contract.test.ts; web/src/plan/api/socket.test.ts; web/src/plan/api/socket.contract.test.ts; web/src/plan/api/socket-commands.test.ts; web/src/plan/api/socket-recovery.test.ts; web/src/plan/api/socket-background.test.ts; web/src/plan/state/commands-atom.test.ts; web/src/components/terminal/terminal-view-test-helpers.tsx; web/src/components/terminal/terminal-view.test.tsx; web/src/components/terminal/terminal-back.test.tsx | common.md | doc/plans/briefs/code-quality-remediation/web/c6-fake-websocket-clients.md |
        | C7 | Both fakes in the summaries, review, files, home, header and plan-root tests | codex sol | web/src/plan/summaries/state.test.tsx; web/src/plan/summaries/summary-status-kit.tsx; web/src/plan/summaries/contracts.test.tsx; web/src/plan/summaries/summary-status.test.tsx; web/src/plan/summaries/summary-status-focus.test.tsx; web/src/plan/review/review.test.tsx; web/src/plan/review/changed-since-test-kit.tsx; web/src/plan/review/changed-since.test.tsx; web/src/plan/review/send-to-author.test.tsx; web/src/plan/review/changes-page.contracts.test.tsx; web/src/plan/review/live.test.ts; web/src/plan/files/api.test.ts; web/src/plan/home/home.test.tsx; web/src/plan/home/drafts-shelf.test.tsx; web/src/plan/header/name-prompt.test.tsx; web/src/plan/connection-dialog.test.tsx; web/src/plan/plan-shell.contracts.test.tsx | common.md | doc/plans/briefs/code-quality-remediation/web/c7-fakes-plan-screens.md |
        | W1 | Format, baseconflict removal, build, bundle-rule repair, rebuilt dist | sonnet | web/dist/**; web/scripts/bundle-rules.json; web/src/api/schema.ts; web/src/lib/format-activity.test.ts; web/src/components/stage-sections.tsx; web/src/** | common.md | doc/plans/briefs/code-quality-remediation/web/w1-check-build-dist.md |

        The fake units change test setup only: a test keeps its assertions and gets its socket from the shared fake; a call site that used close() to stand for a server close switches to closeFromServer(). A wave-2 unit edits no file outside its row. The frozen contract files declare any socket class they need themselves, because they exist before the shared fakes do, and no unit edits them. Three fakes stay hand-rolled because the shared ones cannot stand in for them: ThrowingSocket in web/src/plan/api/socket.test.ts, the inline socket of the first test in web/src/plan/files/api.test.ts, and the constructor stubs under web/src/plan/help. C4 imports connectionPhaseAtom by the name and path pinned above, so it starts beside C2. The chat work is five merges and one deletion: footer-extras.tsx is deleted; empty-chat merges into panel.tsx, command-chip into items.tsx, offer-handlers into offer-flow.ts, spawn-tool and patch-view into tool-row.tsx. end-chat.tsx, run-header.tsx, session-divider.tsx, file-chip.tsx and chip-remove.tsx stay: tests mock the first two by path and the other merges would pass 400 lines.
        INTEGRITY: the fake conversion renames identifiers inside assertion statements of existing tests (FakeSocket to FakeWebSocket, handler maps and resync sets to the fake's count() and resyncCount(), parsed reads of sent to sentJson()), and the detector reads each renamed statement as a lost one. Expect one TI-edit event for each converted test file whose assertion text names a replaced fake, and one for web/scripts/bundle-check.test.mjs, which is rewritten for the manifest. Run loom stage review integrity web; check that every listed file is in a C1a, C1b, C5, C6, C7 or C8 row and that each lost statement differs from its replacement only by the fake's accessor; then name them all in ONE loom stage dispute-integrity web, reason "assertion text names a shared test fake or its accessor, renamed by plan stage 11 with the asserted value unchanged; the bundle check reads a module manifest in place of text searches". An event on a file outside those rows, or on a statement whose asserted value changed, is a defect to fix.
        AFTER THE WAVES: W1 (brief doc/plans/briefs/code-quality-remediation/web/w1-check-build-dist.md) drops the baseconflict session type the removals stage deleted from the daemon (its entry in web/src/api/schema.ts, its row in web/src/lib/format-activity.test.ts and the words "a base-conflict fix, " in the tooltip of web/src/components/stage-sections.tsx), runs node_modules/.bin/oxfmt from web/, then bun run build (tsc, vite build, then node scripts/bundle-check.mjs, which reads the modules.json the build just wrote), corrects web/scripts/bundle-rules.json when a glob matches no module, fixes the fallout of tsc and oxlint, builds a second time and compares the two dist trees, and reports. The vitest run over web/src and web/scripts (every test file of the stage) is the stage's acceptance command, run by the main agent through loom check web. The main agent stages web/dist with the sources, the new web/dist/.vite/modules.json included, and never lets a worker stage it. A fix made after W1 to a file under web/src, web/scripts or web/vite.config.ts needs a fresh W1 spawn to rebuild dist. Then one loom check web beside the review rounds. Rebuild dist before the final review round and never after it, since a rebuild changes the tree.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too) and stale-knowledge notes for conventions/plan-web.md where it describes the bundle check (forbidText) or the test kits; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "web/src/**"
        - "web/scripts/**"
        - "web/dist/**"
        - "web/vite.config.ts"
        - "web/package.json"
        - "web/bun.lock"
      before_stage:
        - command: "test ! -e web/src/api/socket-core.ts"
          description: "the socket clients do not share a transport module yet"
      after_stage:
        - command: "test ! -e web/src/plan/chat/footer-extras.tsx && test ! -e web/src/plan/chat/empty-chat.tsx && test ! -e web/src/plan/chat/command-chip.tsx && test ! -e web/src/plan/chat/offer-handlers.ts && test ! -e web/src/plan/chat/spawn-tool.ts && test ! -e web/src/plan/chat/patch-view.tsx"
          description: "the six chat fragments are merged or deleted"
        - command: "! rg -qi 'colorSchemeAtom|base.?conflict' web/src"
          description: "the unused colour-scheme alias and the removed session type have no reference left"
        - command: "rg -q 'src/api/socket-core.ts' web/dist/.vite/modules.json && ! rg -qi baseconflict web/dist"
          description: "the committed bundle was rebuilt after the shared transport module and the session type removal"
      acceptance:
        - "cd web && node_modules/.bin/tsc -b --noEmit"
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src scripts"
          timeout_secs: 1800
        - "cd web && node scripts/bundle-check.mjs"
      artifacts:
        - "web/src/test/fake-plan-socket.ts"
        - "web/src/api/socket-core.ts"
      wiring:
        - source: "web/src/plan/chat/*.tsx"
          pattern: "connectionPhaseAtom"
          literal: true
          description: "chat components that need only the phase read the phase atom"
        - source: "web/src/plan/chat/resend-control.tsx"
          pattern: "connectionPhaseAtom"
          literal: true
          description: "the resend control reads the phase atom, not the per-frame connection atom"
        - source: "web/src/api/ws.ts"
          pattern: "socket-core"
          literal: true
          description: "the dashboard socket client uses the shared transport helpers"
      contracts:
        - id: frames-do-not-notify-phase-subscribers
          file: web/src/plan/api/connection-phase.contract.test.ts
          cwd: "web"
          scenario: "a jotai store with one subscriber on connectionPhaseAtom and one on connectionAtom; connectPlanSocket(store, { WebSocketImpl }) over a fake WebSocket with fetch stubbed for /api/server is opened and three valid frames are delivered"
          rejects: "a phase read through connectionAtom, which notifies its readers on every frame because lastMessageAt changes"
        - id: throwing-socket-constructor-is-retried
          file: web/src/api/ws-reconnect.contract.test.ts
          cwd: "web"
          scenario: "connectStatusSocket(store, { WebSocket }) with a constructor that throws on its first call and succeeds on its second, under fake timers advanced past the first backoff delay"
          rejects: "a constructor call outside try and catch, which ends the reconnect loop on the first throw"
        - id: retry-delay-resets-on-first-applied-frame
          file: web/src/api/ws-backoff.contract.test.ts
          cwd: "web"
          scenario: "connectStatusSocket(store, { WebSocket, setTimeout, clearTimeout }) with a socket class declared in the contract file and a recording setTimeout: the first socket opens and closes with no frame (the retry delay is 1000), the second opens and closes with no frame (2000), the third opens, delivers one valid full frame and closes (1000 again)"
          rejects: "an attempt counter reset in onopen, which gives 1000 after the second open-and-close"
        - id: fake-plan-socket-refuses-an-invalid-frame
          file: web/src/test/fake-plan-socket.contract.test.ts
          cwd: "web"
          scenario: "socket.send with a valid set_name frame, then with an object whose type no client frame has; sent has one entry after both, the second call throws; count('presence') is 0, then 1 after socket.subscribe('presence', handler)"
          rejects: "a type-blind fake that records any object, so a test passes while sending a frame the real socket refuses"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Confirms on the merged tree that the full Rust suite, the web checks and the hook corpus pass, that the guards, services and moved modules are reached from the running program, and that reviewers found nothing open."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-security-audit", "loom-concurrency"]
      working_dir: "."
      dependencies: ["test-suite", "web"]
      description: |
        Final verification of doc/plans/IN_PROGRESS-PLAN-code-quality-remediation.md. Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        CONTEXT: read the plan (its Decisions, the audit verdict table and the defect table), doc/plans/briefs/code-quality-remediation/common.md, loom memory show --all, and the knowledge sections the plan cites. This stage runs at the repository root.
        BUILD AND TEST (zero tolerance; nothing is pre-existing): every acceptance command below, through one loom check integration-verify. A pass in the host job covers less than CI: tests that skip without LOOM_TEST_REQUIRE_SANDBOX_FREE=1, bun run test:browser (it needs Chrome at /usr/bin/google-chrome and a Vite server on 127.0.0.1) and the macOS jobs run only in CI. Name each in the completion memory as not run here, with the commit SHA this stage reviewed; the ci.yml jobs "Web dashboard" (browser regressions and the dist rebuild), "Hook syntax" (both hook corpus runs), "Lint (macos)" and "Hook tests (macos)", and the nightly.yml job "Test (macos, ...)" started by workflow_dispatch on that SHA, must be green on that exact SHA before the plan branch merges.
        CODE REVIEW: parallel loom-code-reviewer subagents. (1) Security, with the loom-security-audit skill: the Rust guards against every bypass in the plan's defect table and against the shell corpus; fail-closed behaviour; os_confine against the launchers it replaced (deny rules, mount order, credential paths) with every macOS-gated hunk listed in loom memory read line by line (Decision 12); the bounded and no-follow reads; the removed .work layout leaving no reader. (2) Architecture: no re-export or alias left at an old path; no production import of commands outside cli; each row of the audit verdict table has its named change in the tree; no split made at an arbitrary line. (3) Test integrity and concurrency, with the loom-concurrency skill: every accepted integrity event against the invariant said to replace it; the service installation order and worker shutdown order in the planning server; the orchestrator tick order after TickStates. Fix or dispute every finding; never defer one.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>; leave the rest pending.
        FUNCTIONAL (one Bash invocation, from a shell without LOOM_ variables): build the binary (cargo build --manifest-path loom/Cargo.toml) and with bin=$PWD/loom/target/debug/loom: printf a Bash payload running git add -A into "$bin" hook run git-add-guard and confirm exit 2 with the rule line; "$bin" hook run no-such-guard exits 0 with the warning; "$bin" plan verify on a small valid plan under the scratch directory passes; "$bin" check --help describes --no-cache as a refresh; the macOS cross-clippy recipe of Decision 12 exits 0, or loom memory records that aarch64-apple-darwin is not installed. The web dist freshness check, the dashboard smoke, the hook syntax check and the hook corpus, plain and under BSD tool shims (LOOM_HOOK_TEST_REQUIRE_BINARY=1 [LOOM_HOOK_TEST_BSD=1] bash loom-hooks/tests/run-all.sh), are acceptance entries, not repeated here. Record the transcript summary in loom memory.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file contradicted by the tree: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run"
          timeout_secs: 1800
        - command: 'cd web && node_modules/.bin/tsc -b && node_modules/.bin/vite build && node scripts/bundle-check.mjs && test -z "$(git status --short --untracked-files=all dist)"'
          timeout_secs: 900
        - command: "cargo build --manifest-path loom/Cargo.toml --bin loom && ./scripts/smoke-web-dashboard.sh loom/target/debug/loom"
          timeout_secs: 1200
        - "bash scripts/check-hook-syntax.sh"
        - command: "cargo build --manifest-path loom/Cargo.toml --bin loom && LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/run-all.sh"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml --bin loom && LOOM_HOOK_TEST_REQUIRE_BINARY=1 LOOM_HOOK_TEST_BSD=1 bash loom-hooks/tests/run-all.sh"
          timeout_secs: 1800
      wiring:
        - source: "loom/src/fs/permissions/hooks/config.rs"
          pattern: "hook run commit-filter"
          literal: true
          description: "the project settings register the ported guards as loom subcommands"
        - source: "loom/src/plan_server/chat/message.rs"
          pattern: ".services()"
          literal: true
          description: "the planning chat reaches its services through the typed struct"
        - source: "loom/src/native_worker/boundary/linux.rs"
          pattern: "os_confine::"
          literal: true
          description: "the worker boundary builds its sandbox through the shared owner"
        - source: "loom/src/commands/stage/complete.rs"
          pattern: "CompletionFailure::find("
          literal: true
          description: "operator guidance is chosen from the typed completion error"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Corrects every knowledge section that names a moved, merged or deleted path and records what this plan learned about the size gate, module layering, the hook engine and the confinement owner."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; update user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; keep code spot-reads narrow.
        START with loom memory pending --group (corrections, mistakes, decisions, other); read the plan's Overview, Decisions and the stage sections a memory concerns, by line range, and the knowledge sections it touches.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; read each command's output to confirm the heading matched. This plan moved or deleted many paths the knowledge files name: after the memories are applied, run loom knowledge check and correct each unresolved runtime reference it reports for a path this plan changed.
        Then curate, current truth only outside the mistakes files: the size rule and what counts as a test file (conventions/code-style-and-structure.md, conventions/git-and-build-workflow.md, concerns/code-quality-and-hook-debt.md); where stage persistence, tool artifacts, the shell lexer and the dispute payload types live and the layering contract that keeps them there (architecture.md and its topics); the planning server's Services (architecture/plan-server.md); TickStates and the tick's work (architecture/orchestrator-loop.md); os_confine (the confinement topics); the hook engine, its fail-closed rules and the settings registration (the hook topics); the stage-id rule and lower_hex, the token types, the language table and the safe-IO primitives; test_support. Record as mistakes, with prevention: the tokenizer bypasses, the never-cleared suppressions, the environment variable used as a parameter. Rewrite the items of concerns/code-quality-and-hook-debt.md and concerns/consolidation-followups.md this plan closed to what holds now. In concerns/code-quality-and-hook-debt.md record that macOS-gated code was type-checked from Linux only (Decision 12), naming the files loom memory lists, and that the macOS CI jobs must pass on the merged branch before a release is cut from it. TIER ROUTING: findings ~40 lines or fewer go inline in the tier-1 file; larger ones via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link and loom knowledge annotate --blurb for a new topic. Prefer folding a finding into an existing topic.
        DOCS: README.md and CONTRIBUTING.md where they describe the size limits, the hooks, loom hook, --no-cache and the removed commands or flags. Also correct the installed skills and the method document that the removals stage left stale. The legacy `.work` directory is no longer a state location: delete every mention of it as one, so only `.loom/work` remains, in skills/loom-usage/SKILL.md (the legacy-layout paragraph and the legacy workspace link), skills/loom-git-workflow/SKILL.md, skills/loom-rust/SKILL.md, skills/loom-plan-writer/references/verification-rules.md, skills/loom-plan-writer/references/sandbox.md, skills/loom-plan-writer/references/codex-implementers.md and CONTRIBUTING.md, and rewrite doc/RETRIEVAL-AB-METHOD.md where it describes the empty `.work/` marker that scripts/retrieval-ab no longer creates and the WorkDir::new upward search that tried `.work` first. The one-time flat-to-hierarchical knowledge upgrade no longer exists: delete the clause that describes it in README.md, skills/loom-usage/SKILL.md (the `loom knowledge sync` description and the comment above its example), skills/loom-plan-writer/references/plan-template.md and skills/loom-plan-writer/references/bookend-stages.md. Before and after, run rg --pcre2 '(?<![A-Za-z_])\.work(?!trees|space|flow|er|s\b)(?![A-Za-z0-9_-])' skills doc/RETRIEVAL-AB-METHOD.md README.md CONTRIBUTING.md and rg 'flat-to-hierarchical|legacy flat' skills README.md; each remaining hit must be current behaviour. Also act on the loom memory notes the removals stage left about these files. Lint with web/node_modules/.bin/markdownlint-cli2 README.md CONTRIBUTING.md WITHOUT --fix; a non-zero exit with no "markdownlint-cli2 v" banner means the tool never ran.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "web/node_modules/.bin/markdownlint-cli2 README.md CONTRIBUTING.md"
        - "web/node_modules/.bin/markdownlint-cli2 README.md 2>&1 | rg -q 'markdownlint-cli2 v'"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md", "skills/**", "doc/RETRIEVAL-AB-METHOD.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-02: Claude fable, Codex gpt-6.2-astra; 1 round, review addressed
