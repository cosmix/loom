---
---

# Guidance Channels And Plugin Scope

>

## Vendored Agent Assets Live at Repo Root

Loom maintains agent assets under the repository-root `agents/`, `commands/`, `codex/`, `agy/`, `command-skills/`, and `skills/` directories. The compiled binary embeds the managed assets; `install.sh` delegates their installation to `loom install-assets` rather than copying those directories itself. The installer writes agents and slash commands to the Claude directories and installs skills according to the selected mode, for Claude, Codex and agy.

Every client gets every `skills/loom-*` directory. `codex/skills/` and `agy/skills/` hold what one client needs in its own form (its `loom-skills` loader, its pressure skill). `command-skills/` holds the slash commands of `commands/` as `loom-<command>` skills for Codex and agy, which get no loom slash commands: a change to `commands/address.md`, `changelog.md` or `distill.md` is repeated in its `command-skills/` twin, and a new command needs a twin (`assets/tests/agy.rs::every_slash_command_reaches_codex_and_agy_as_a_skill`). New skills take the `loom-` prefix because bare names belong to the operator; Codex's `pressure` keeps its bare name because `loom pressure` invokes `$pressure`. The `plan-plugin/` skills are loaded by planning sessions only and installed nowhere.

The installer prunes stale managed agent entries: it backs up regular files before removing them and unlinks stale symlinks without following them. Unmanaged agent entries are preserved.

## Guidance Delivery Channels Convention

Agent guidance lives in the channel that delivers it closest to the decision point, cheapest:

- **Hooks** (`loom-hooks/*.sh`) — rules that must never be violated (plans path, all-files staging, commit/complete, worktree isolation, subagent verification). Deterministic; the exit-2 message re-injects the rule at the exact moment of violation.
- **Stage signals** (`orchestrator/signals/`) — stage-execution mechanics (completion checklist, adversarial review dimensions). Delivered per-stage at execution time.
- **Skills** (`skills/*/SKILL.md`) — task-scoped expertise loaded on demand (`loom-plan-writer` owns ALL plan-authoring mechanics: YAML, working_dir, acceptance design, model selection, parallelization).
- **CLAUDE.md.template** — only cross-cutting rules a session obeys, loaded whole by every session and every subagent. The six numbered hard stops stand first, followed by a paragraph naming four more a worker can break and the two git prohibitions, and a closing block restates them (the middle of a long file is a retrieval dead zone). Rules 4 to 7 are one section, `### 4-7.`, that points at the orchestration skill, says who spawns (only a session's main agent, or a lead engineer or advisor it spawned) and keeps the git prohibitions. Rule numbers and headings stay, because hook messages and skills cite them. Do not restate what a hook, signal, or skill already delivers — duplicated guidance drifts and dilutes.

What tells a session how to orchestrate or curate lives elsewhere:

| Rule | Home |
| --- | --- |
| Commit and completion (4), commit-message convention | the stage signal's exit block and `skills/loom-orchestration/SKILL.md` Rule 4 |
| What a subagent may run (5) | `loom-hooks/_subagent-preamble.txt`, which reaches every typed subagent, and the skill |
| Subagents, model choice (6, 7), cheapest capable agent | the skill, under `## Outside a daemon-run stage` for sessions the daemon does not schedule; which native model takes which unit is in the plan-writer skill |
| Knowledge tiers, write steps, current-truth rule, receipts (12) | `commands/distill.md` and its `command-skills/loom-distill` twin |
| Disputing and blocking in a stage (13) | the stage signal's exit block and the skill |

A session outside a loom plan has no daemon: it reaches the delegation doctrine through the orchestration skill, which the spawn guard's first-spawn advisory names.

When adding new guidance, pick the channel first; the template is the channel of last resort.

**Hook versus prose — how to choose.** Prose is advice an agent may reason its way
around; a hook is a wall. Escalate a rule to a hook when _all_ of these hold:

1. The violation is **cheap to detect mechanically** — a command shape, a path, a file state.
2. The violation is **expensive or irreversible** once it happens (lost work, corrupted state,
   a security relaxation granted wrongly).
3. Prose has **already failed**, or the rule contradicts a stronger instinct the agent has.

The plans-path rule is the worked example: it was the one hard rule with no hook enforcement and
it kept being violated, because "write the plan where you were told" loses to the harness's own
suggestion. Adding `plans-path-guard.sh` ended it.

Two obligations come with choosing the hook channel:

- **The prose does not go away — it must AGREE.** An enforcement layer landed without updating
  the guidance layer produces surfaces that actively instruct the blocked behaviour, and the
  agent obeys the instruction and hits a wall it was told to walk into. After adding a hook,
  sweep every prose surface for wording the hook now retires.
- **The refusal message is the guidance.** It is read at the exact moment of the mistake, so it
  must state the rule, the allowed alternative, and the carve-out — not just "blocked".

Corollary for exceptions: an exception must live in **every block that gets copied into a
subagent prompt**, not only in the prose that explains the rule.

## Claude Code Plugin Scope in Loom Repos

Enable Claude Code plugins at **user or project scope**: `claude plugin install codex@openai-codex --scope user`.
Scope decides the file: user is `~/.claude/settings.json`, project is `.claude/settings.json`, local is
`.claude/settings.local.json`.

**Why.** Every loom-spawned session, whatever its kind, launches with `--settings <work_dir>/capsules/<session-id>.settings.json --setting-sources user,project`
(`session_capsule` and `capsule_from` in `loom/src/orchestrator/terminal/launch/capsule.rs`; the flags
are emitted when the installed claude advertises them). Claude Code therefore loads the user and
project files and never the local one, so a plugin enabled at user or project scope loads in every
session with no further condition. A plugin folder `~/.claude/skills/<name>/` that holds
`.claude-plugin/plugin.json` is auto-enabled at user scope as `<name>@skills-dir`.

**What loom writes per spawn.** `write_session_capsule` (`launch/session_settings.rs`) writes the
capsule, file mode 0600 in a 0700 directory, and `cleanup_session_settings` removes it when the
session ends. `capsule_settings` (`launch/session_settings/contents.rs`) builds it over
`sandbox::build_settings` (`loom/src/sandbox/settings.rs`), which only builds a document and writes
nothing. Spawning writes no `.claude/settings.local.json`: `install_required_hooks`
(`orchestrator/core/stage_executor.rs`) only refuses a spawn that has no hooks directory.

The capsule merges the main checkout's existing permission denies through `merge_existing_permissions`. Plugin keys such as `enabledPlugins` and `extraKnownMarketplaces` are read from user and project settings. Licensing Codex adds no plugin settings to the capsule.

**What still touches `.claude/settings.local.json`.** `loom init` (`ensure_loom_permissions`) and
`loom repair --fix` (`fix_hooks_local`, which calls `ensure_loom_hooks_local`) merge loom hooks, the
agent-teams env var and `worktree.bgIsolation: "none"` into the main checkout's file for interactive
sessions there, leaving other keys, `enabledPlugins` included, alone. `loom repair --fix` also strips
the keys every capsule carries (`loom_written_keys_issue` in `commands/repair/settings_checks.rs`
detects them, `strip_settings_local_loom_keys` in `sandbox/config/preflight/local_settings.rs` strips them). No loom-spawned session loads the file.

## Keep one contribution guide at the project root

The root CONTRIBUTING.md is the canonical contribution guide. The former nested guide was folded into it and removed at the user’s direction. Preserve its useful release, signing, verification, security, and contributor instructions while resolving duplicates against current tooling. During consolidation, correct the stale test-filter advice: cargo test accepts one positional filter and rejects additional filters; a wrong single filter can still match zero tests.

## Cumulative series changelog coverage

The user requested all substantial user-facing 0.8.x work in the cumulative series section, including post-tag changes. Keep post-tag changes explicitly marked unreleased and preserve the last release date rather than inventing a release. Verify release membership with tag ancestry before labeling an entry unreleased: the changelog command commit d4078f31 is already in v0.8.7. Verify claims against focused source ranges: initialization recovery removes specific stale Git lock files and backs up unreadable configuration; it does not delete arbitrary .git files or directories.

## Small complete changes across executors

The engineering sections in `CLAUDE.md.template` and `AGENTS.md.template` prioritize complete behavior and affected consumers, then reuse of project code, standard/platform facilities, installed dependencies and clear new code. Required validation, data-loss handling, security and accessibility remain constraints. Native Codex worker prompts carry the implementation contract from `native_worker/prompt.rs`. Claude worker agents apply it in their approach sections.

`skills/loom-plan-writer/SKILL.md` grounds scope and reuse before decomposition, groups exploration, and defaults the canonical example to one implementation stage. The full example is in `references/plan-template.md`, read when authoring YAML; sandbox configuration/provisioning detail stays in `references/sandbox.md`. Pinned model-allocation text and stage verification/ownership boundaries remain intact.

`skills/loom-code-review/SKILL.md`, `agents/loom-code-reviewer.md` and `signals/cache/blocks.rs` require evidence from affected flows and expected load. Review recommendations name a concrete defect or rule and the smallest adequate repair. Loom stage findings block except one marked exactly `minor`, which is recorded as a `[minor]` suggestion at parse time (`verify/review/report.rs`); suggestions do not block. Known limitations carry a revisit condition in existing comments or memory, without a new debt subsystem.

Design reference: [Ponytail core and review skills](https://github.com/DietrichGebert/ponytail/tree/6f1c2bfff0c837d268929a7c4e490918eb4fab29/skills), MIT, Copyright (c) 2026 DietrichGebert. Loom adapts the decision rules in its existing delivery channels; it does not install Ponytail hooks, modes or telemetry. Upstream benchmark percentages are not evidence of Loom or Codex savings. Compare prompt bytes separately from measured cost per accepted change.

## Loom Assets Outside ~/.claude Need a Plugin

Loom installs its Claude assets (agents, skills, commands, hook scripts, the global `CLAUDE.md`) into `~/.claude`, its Codex assets into `~/.codex` and its agy assets into `~/.gemini`, nowhere else (`loom install-assets`, `loom/src/assets/install.rs`). Claude Code discovers agents, skills and the global `CLAUDE.md` only under its config dir (`CLAUDE_CONFIG_DIR`, else `~/.claude`), the project `.claude/`, plugins and per-launch flags. A loom-chosen directory elsewhere reaches no session (see "A relocated Claude root never reached stage sessions" in [computed-values-and-hidden-couplings](../mistakes/computed-values-and-hidden-couplings.md)). Per-launch bridges rejected for agents and skills: a symlinked `--add-dir` directory, inline `--agents` JSON per session, and `CLAUDE_CONFIG_DIR`.

Hook scripts are the exception: loom registers them by absolute path in the project `.claude/settings.local.json` and in each session capsule, and writes no hooks into `~/.claude/settings.json`. Their location is a loom choice bounded only by loom code that assumes `hooks/loom` under the client root (`fs/permissions/hooks/ownership.rs`, `hooks/generator.rs`, spawn preflight drift checks, and shell hooks that derive the root from their own path or hardcode `$HOME/.claude/skills`).

### Claude Code plugin facts

From the Claude Code docs (<https://code.claude.com/docs/en/plugins-reference>, /hooks, /sub-agents, /skills, /memory) and a probe on 2.1.337 (`claude -p --plugin-dir <dir> --setting-sources user,project`):

- A plugin bundles skills, commands, agents, hooks (`hooks/hooks.json`), MCP and LSP servers, output styles, workflows, `bin/`. It carries no permissions, env or statusLine settings.
- Loading with nothing written under `~/.claude`: `--plugin-dir <dir>` (repeatable, one session, id `<name>@inline`) or the `CLAUDE_CODE_PLUGIN_DIRS` env var (2.1.280+). The planner launches this way (`plan_session/launch/script.rs`, plugin `loom-plan`).
- A marketplace install writes `extraKnownMarketplaces` and `enabledPlugins` into the chosen scope settings file and always records under `~/.claude/plugins/` (`known_marketplaces.json`, `installed_plugins.json`, `cache/`), project scope included. A directory marketplace loads a relative-path plugin in place with no cache copy. `claude plugin uninstall` removes the entry and data.
- Probe-verified: plugin skills and agents are addressed as `<plugin>:<name>` in the Skill tool, in the Agent tool `subagent_type`, and in `SubagentStart` `agent_type`; plugin `SessionStart`, `PreToolUse` and `SubagentStart` hooks fire in a headless `--plugin-dir` session under `--setting-sources user,project`.
- Plugin agents honour `name`, `description`, `tools`, `model`, `effort`, `maxTurns`, `skills`; they ignore `hooks`, `mcpServers`, `permissionMode`. Loom agents use only honoured keys.
- Agent precedence on a name clash: managed settings > `--agents` > `.claude/agents/` > `~/.claude/agents/` > plugin agents.
- A `CLAUDE.md` at the plugin root is NOT loaded and no plugin mechanism replaces it. Channels and their limits: a `SessionStart` hook `additionalContext` is capped at 10,000 characters (`CLAUDE.md.template` is about 13,000) and, probe-verified, does not reach subagents; `--append-system-prompt-file` reaches the main session only (probe-verified); an output style with `force-for-plugin: true` enters the system prompt of the main session only and overrides the user output style; subagents do receive `~/.claude/CLAUDE.md`; a `SubagentStart` hook `additionalContext` or the agent body reaches a subagent. `--add-dir <dir>` with `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD=1` did not load that directory `CLAUDE.md` in the headless probe.
- A plugin folder at `~/.claude/skills/<name>/` or `<project>/.claude/skills/<name>/` holding `.claude-plugin/plugin.json` loads as `<name>@skills-dir`.

### Codex plugin facts

From `codex-cli 0.174.0` help output and the openai/codex source and docs:

- A Codex plugin bundles skills, MCP servers, apps and hooks (`hooks/hooks.json`). It cannot ship custom agents, prompts or standing instructions.
- There is no per-launch load from a path. `codex plugin marketplace add <local dir|git>` writes `[marketplaces.<name>]` into `$CODEX_HOME/config.toml`; `codex plugin add <plugin>@<marketplace>` copies the plugin into `$CODEX_HOME/plugins/cache/` and writes `[plugins."<plugin>@<marketplace>"] enabled = true`. Installs are user scope only.
- Plugin skills are namespaced `<plugin>:<skill>`. Plugin hooks need user trust, pinned to a hash of the bundle, so each changed hook script needs approval again.
- Standing instructions come only from `$CODEX_HOME/AGENTS.md`, `<project>/AGENTS.md`, or per launch `-c developer_instructions=...` (adds a developer message). Skills are also discovered in `~/.agents/skills` and a repository `.agents/skills`; custom agents in `~/.codex/agents/` and project `.codex/agents/`.
- Native Codex workers run with a private or masked `CODEX_HOME` that exposes only auth and `$CODEX_HOME/AGENTS.md`, and receive `developerInstructions` over the app-server wire, so they use none of the installed Codex skills or hooks.

### What a plugin would cost

Every exact match on a bare agent or skill name changes, and since every name already starts with `loom-`, a plugin named `loom` yields `loom:loom-rust` unless the assets are renamed. Sites: `REVIEWER_AGENT_TYPE` in `loom/src/verify/review/gate.rs`, `KNOWN_AGENT_TYPES` in `usage/sections/agents.rs`, `TYPED_AGENTS` in `loom-hooks/spawn-guard.sh`, `loom-hooks/subagent-stop.sh`, `loom-hooks/_spawn_policy.sh` (its type charset excludes `:` and it reads model and effort from `agents/<type>.md` under `.claude/agents` or `~/.claude/agents`), signal text in `orchestrator/signals/` (`Skill(skill="loom-skills", ...)`, spawn-by-type lines), `CLAUDE.md.template`, and several hundred cross-references in the skills and agents. `codex:*` types are already handled in the spawn guard as a namespaced precedent. The global rules need one of the channels above. A launch-level test must prove a loom-spawned session lists the namespaced agents and records a review round from one.

## Implementers Do Not Verify; the Gate Is loom check

In an orchestrated Loom stage, a subagent compiles the files it wrote as often as needed, with the project's own build command scoped to those files (examples from several languages: `cargo check`, `cargo build`, `cargo test --no-run`, `tsc --noEmit` without a watch flag, `<pm> run build`), and runs tests for its code and module with `loom test -- <command>` when confident the code or fix is ready; targeted runs have no count limit. It formats those files with the project's own formatter, scoped to them; linters, formatter runs over the whole project and full test suites belong to the stage's gate. The rule is in `loom-hooks/_subagent-preamble.txt` and the standard stable prefix, pinned by `block_a_agrees_across_every_surface`; no hook enforces it, and `loom test` refuses the full suite in a `standard` stage.

The standard-stage orchestrator runs `loom check <stage-id>` and can recheck a criterion with `--criterion <n>`. Integration-verify's orchestrator runs `loom check integration-verify` for the complete suite; reviewers independently run the same command, optionally selecting criteria, and may add targeted discriminating checks. Full runs in Loom stages go through `loom check`, not a bare shell runner. Outside an orchestrated stage, operators and contributors use appropriate native checks without creating a Loom stage. Check summaries and evidence pointers support the review; a missing receipt requires a check.

The preamble carries the integration-verify exception for typed subagents; the stage guidance is `orchestrator/signals/cache.rs::INTEGRATION_VERIFY_OVERRIDE`.
