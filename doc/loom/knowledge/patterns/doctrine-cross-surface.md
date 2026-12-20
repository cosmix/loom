# Doctrine Cross Surface

> Pins

## Doctrine Block Cross-Surface Pinning

A **doctrine block** is a fixed chunk of agent guidance that must appear byte-identically on
several surfaces at once — a runtime signal prefix, a signal section, a skill, a hook's preamble
text. loom carries **six** named, positively-pinned blocks; the constants live in
`orchestrator/signals/tests_doctrine_blocks.rs` (`BLOCK_A`, `BLOCK_B`, `BLOCK_D`),
`tests_doctrine_waiting.rs` (`BLOCK_C`) and `tests_doctrine_v2.rs` (`BLOCK_E`, `BLOCK_F`), and the
surface lists below are the ones the tests assert.

| Block     | Content                                                                                                                                      | Const location                                            | Surfaces pinned (test)                                                                                                                                                                                                                |
| --------- | -------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `BLOCK_A` | "VERIFICATION IS THE MAIN AGENT'S JOB - NOT YOURS" (subagent no-verify rule)                                                                 | `orchestrator/signals/tests_doctrine_blocks.rs::BLOCK_A`  | standard stable prefix, `loom-hooks/_subagent-preamble.txt`, `subagent-verify-guard`; absent from the integration-verify prefix (`block_a_agrees_across_every_surface`)                                                                   |
| `BLOCK_B` | Model allocation / delegation ladder, incl. `CODEX_IMPLEMENTER_MODEL_TERRA`/`_SOL`/`_LUNA`/`_ASTRA`/`_EFFORT`. Point 1 is "DELEGATION IS A COST DECISION"    | `orchestrator/signals/tests_doctrine_blocks.rs::BLOCK_B`  | `skills/loom-orchestration/SKILL.md` only; plan writer links to it (`block_b_agrees_across_every_surface`); also asserts `BLOCK_B.contains(..)` for each codex identifier constant, so a renamed codex tier fails here first |
| `BLOCK_C` | Subagent one-background-watch / bounded-wait doctrine ("Checking on subagents...")                                                           | `orchestrator/signals/tests_doctrine_waiting.rs::BLOCK_C` | `skills/loom-orchestration/SKILL.md` ONLY, and absent from every stable prefix (`block_c_lives_in_the_orchestration_skill`, `block_c_absent_from_every_stable_prefix`, `block_c_pins_the_owned_wait_contract`)                        |
| `BLOCK_D` | Subagent context-ceiling rule ("CONTEXT CEILING - HOOK-REPORTED ONLY")                                                                       | `orchestrator/signals/tests_doctrine_blocks.rs::BLOCK_D`  | standard and integration-verify stable prefixes and `loom-hooks/_subagent-preamble.txt` (`block_d_agrees_across_every_surface`)                                                                                                       |
| `BLOCK_E` | Plan-v2 review order ("**Review order (plan v2):** fix every finding, run the gate alongside the final review, then fix and re-review...") | `orchestrator/signals/tests_doctrine_v2.rs::BLOCK_E`      | the `## Review Gate` section a v2 stage signal renders (`v2_section.rs::append_v2_section`) and `skills/loom-orchestration/SKILL.md` (`block_e_agrees_across_every_surface`)                                                          |
| `BLOCK_F` | Stage exits ("**When the stage cannot finish.**": disputes, `loom stage block`, each dispute kind filed with its own command and then `loom stage verdict <stage-id> --wait 540` in the foreground, and the refused-commit rule: fix what the hook names, the hook outranks a plan instruction, a ratchet entry may be lowered or removed, a refused commit never stops a filing) | `orchestrator/signals/tests_doctrine_v2.rs::BLOCK_F`        | standard, integration-verify and knowledge-distill stable prefixes only; the orchestration skill carries no copy (`block_f_agrees_across_every_surface`, `block_f_states_the_refused_commit_rule`; `exit_doctrine_contract_tests.rs` asserts the rule phrases in all three prefixes and holds the standard prefix to 8219 bytes, `STANDARD_PREFIX_CEILING` at `exit_doctrine_contract_tests.rs:16`). The commit-at-exit text (`append_commit_timing_rules`) names the exception that agrees with it: commit before filing a block or dispute when the stage cannot finish. Recovery signals reach `BLOCK_F` through `stable_prefix_for` with no test of their own ([open item](../concerns/stage-exits-and-guards-followups.md))                                                                              |

`BLOCK_D` exists because a subagent that never sees the PostToolUse hook's literal `SUBAGENT CEILING
REACHED` line has no falsifiable way to know it has NOT reached its ceiling, and confabulates one
from CLAUDE.md prose alone. The preamble file is a pinned surface because
`loom-hooks/subagent-start.sh` delivers it to every typed subagent as SubagentStart `additionalContext`; the template's Rule 5 only tells the
orchestrator not to paste it.

`CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md` are `include_str!`'d into `tests_doctrine.rs`
and `tests_doctrine_waiting.rs`, and the skill also into `tests_doctrine_v2.rs` (and
`tests_doctrine_prefixes.rs` separately pins the doctrine each stable-prefix generator must carry — see
[signal-generation.md](../architecture/signal-generation.md); the prefix byte ceilings sit in `tests_size.rs` and `exit_doctrine_contract_tests.rs`), so moving either file is a COMPILE
error and a change to either is checked against every block in one pass.
`loom/src/orchestrator/signals/tests_size.rs` caps the template at `CLAUDE_MD_TEMPLATE_MAX_BYTES`, the orchestration skill at `ORCHESTRATION_SKILL_MAX_BYTES`, the stable prefix at `STABLE_PREFIX_MAX_BYTES` and the standard signal boilerplate floor at `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES`; read the current values there, they change with the doctrine. The template and skill ceilings are budgets with headroom: an addition that fits needs no offsetting trim, and raising a ceiling is an operator decision, never a worker's edit. The prefix and floor ceilings equal the current sizes, so any addition there needs a trim or a plan-authorized raise.

`tests_guidance_manifest.rs` is the relocation manifest for text moved out of the template or the skill. It lists each relocated item with its new home and a literal needle (`RELOCATIONS`, homes loaded with `include_str!` or the stable-prefix generator) and freezes the template's `###` headings and rule bullets (`FROZEN_LINES`): every frozen line stays in the template or appears in the manifest, so deleting guidance fails a test instead of passing silently. Move or reword a relocated item and the manifest needle changes with it. A needle must occur only in its home, or the test passes after the home loses the text.

The failure mode is drift, and it is invisible to ordinary acceptance criteria: greping each
surface for an anchor phrase proves only that a substring exists on each, never that the
surfaces agree. Two independently-worded copies both pass.

**The pattern:**

1. **One authority, and the orchestrator writes the foundation text first.** Exactly one surface
   is canonical — `skills/loom-orchestration/SKILL.md` for an orchestrator rule, `CLAUDE.md.template` for a hard stop, or the stage's own brief for a stage-scoped
   change. When a new mandated rule directly contradicts an existing pinned block (for example, a
   stage brief that mandates ONE background `loom subagents watch --timeout 3600` against a block
   that still advises a short deadline and re-arming), the fix is to REWORD the pinned block to
   agree with the new rule — never to leave the block byte-frozen and let it contradict live
   doctrine, and never to have a subagent freelance new foundation text. Reconcile _toward_ the
   authoritative source, and update every pinning test's asserted needles to match the reworded
   block, keeping only the substrings that must survive.
2. **Pin with equality, not greps.** A single test `include_str!`s each static surface, calls
   the generator for each runtime surface, and asserts byte equality (or, for `BLOCK_B`,
   substring containment of the identifiers it must carry) against the canonical block. See
   `loom/src/orchestrator/signals/tests_doctrine.rs`, `tests_doctrine_waiting.rs` and
   `tests_doctrine_v2.rs`.
3. **Exceptions travel with the copied block.** For every rule ask: _which surface is pasted
   verbatim into a subagent prompt?_ Any carve-out must survive that paste. A carve-out that
   lives only in the prose explaining the rule never reaches the agent that needs it.
4. **Frame outside the block.** Surface-specific framing (a hook's `BLOCKED:` header line,
   language-specific examples) sits _outside_ the pinned block so the block itself stays
   byte-identical everywhere.
5. **Sweep for retired phrasing with a NEGATIVE pin, not a memory of the grep.** `RETIRED_PHRASES`
   in `tests_doctrine.rs` is asserted absent from `guidance_surfaces()` — CLAUDE.md.template +
   `skills/loom-plan-writer/SKILL.md` + `skills/loom-orchestration/SKILL.md` +
   `loom-hooks/_subagent-preamble.txt` + every `agents/*.md` + `generate_stable_prefix()`'s
   generated text — so retiring a phrase from the canonical block is checked, not just remembered.
   `loom-hooks/` is NOT covered by `guidance_surfaces()` — a retired phrase can still live on in a hook's
   own prose (e.g. the denial text `loom-hooks/spawn-guard.sh` prints), so a doctrine
   retirement must ALSO `rg` `loom-hooks/` by hand.

**Counting the blocks is itself a drift surface.** This section is where an agent checks how many
there are, so an added block that is not added HERE reads as "does not exist" to the next reader.
When you add or retire a doctrine block, the table above is part of the change.

**Known tradeoff:** because the blocks must stay byte-identical, per-language examples cannot
live inside them. `BLOCK_A` carries one Rust example, so a blocked Python or Go subagent reads a
`cargo` example. The fix is to append language examples _after_ the block as explicitly
surface-local guidance.

## Ambiguity = Fail Safe (Privilege Lookups From State Files)

Any hook or gate that grants a **relaxation** by reading a `.loom/work/` state file must treat more
than one candidate match as ambiguous and refuse. Concretely: resolve by glob, count the
matches, and consult the file **only when exactly one exists**.

`glob | head -1` is not a lookup — it is a silent tie-break, and the tie is attacker-chosen when
filenames carry a sortable prefix. Cross-checking a field _inside_ the file (`id:`) does not
help: whoever plants the decoy writes that field too. Only the count is trustworthy.

The matching test obligation: a fail-safe relaxation must be pinned by tests that assert the
**unsafe inputs are refused** (decoy present, wrong stage type, file missing). A test of the
granted direction alone leaves the relaxation free to regress silently.

## Token-Based Shell Command Classification

For a hook that must decide "does this Bash command run a project-wide build/test?", raw
substring matching is wrong (it blocks `rg "cargo test" doc/`) and naive word-splitting is
bypassable. The working shape:

1. Strip embedded content (heredoc bodies, `-m` message text) so a _mention_ is not a match.
2. Normalise newlines to `;`, then pad separators — `;`, `|`, `(`, `)`, and the pair `&&`.
   Never pad a lone `&`: it would split `2>&1` and reopen a redirection bypass.
3. Split with `set -f` plus array splitting so quotes stay attached to their token.
4. Walk tokens tracking **command position** (line start, or after a separator, or after a
   prefix such as `env`/`time`/`xargs`) and **quote state**; only a runner in command position
   counts.
5. Skip redirection tokens when scanning for a positional argument — otherwise `2>&1` is read
   as a scope-narrowing filter.
6. **Allow unmatched commands.** A false block strands a subagent mid-task with no recourse;
   the gate is a guardrail, not a whitelist.

## Advisory Preflight: Do the Work, Report the Failure, Never Bail

`advisory_source_graph_preflight` (`commands/run/checks.rs::advisory_source_graph_preflight`) is the second
instance of a shape worth copying, after `advisory_native_lane_preflight` (`commands/run/checks.rs`), which runs the Codex lane check and then the agy lane check. The contract
is three rules and no more:

- it returns `()`, never a `Result`, so no caller can accidentally make it fatal;
- on failure it prints ONE `eprintln!` line with a stable prefix and swallows the error;
- `advisory_source_graph_preflight` stays silent when the base snapshot check returns
  `SnapshotAction::Reused`.

Use it for derived state that IMPROVES a run but must never block one. The signature is
the enforcement: a function that cannot return an error cannot be made load-bearing by a
later caller who forgets it was optional.

## Fail-Safe Direction for Destructive Sweeps

Any sweep that kills or deletes must resolve _uncertainty_ toward inaction:

- **Cannot read the evidence ⇒ do not destroy.** `tmux/socket.rs`'s `socket_session_is_alive` returns
  `false` for an absent session file but **`true`** for one that exists and cannot be parsed — a file
  caught mid-write must not be read as "dead".
- **Cannot positively attribute ⇒ do not destroy.** Reap only resources provably owned by _this_ work
  dir. Shared per-user namespaces (the tmux socket dir) make "no matching state file" match other
  checkouts' live resources.
- **Report what you skipped.** Unattributable resources are surfaced to the user, never silently
  killed and never silently ignored.

## One Source for Text a Plugin Shares With a Command

The `loom-plan` plugin never keeps a second copy of a command: `commands/pressure.md` and `commands/address.md` are rendered from `CLAUDE_COMMANDS` per session, and the `knowledge` skill quotes `commands/distill.md`'s routing bullets. Only the quote is pinned, by position: `knowledge_skill_preserves_every_distill_routing_line` reads distill.md lines 14-19 and asserts each appears in the skill, so inserting a line above the list shifts the window and an edit to the list fails the test (a blank line in the window passes vacuously; see [follow-ups](../concerns/planner-follow-ups-followups.md#planning-guidance-follow-ups)). Agent frontmatter is the other pinned surface: `rewrite_agent` fails unless exactly one `model:` and one `effort:` line exists, and `agent_frontmatter_follows_non_default_config` proves a non-default pair reaches the rendered files. Details: [Planning Session Guidance](../architecture/planning-document-model.md).

## Delegation Doctrine Contracts

Rules stated in the same meaning (not the same bytes) on several surfaces are pinned by literal phrases:

| Test file | Pins | Surfaces |
| --- | --- | --- |
| `orchestrator/signals/delegation_doctrine_contract_tests.rs` | the lead rule (`share a design decision`, retired wordings absent), a lead delegating its reading, `effort: high` on the advisor's `Explore`, `waves of at most three`, both byte caps | `CLAUDE.md.template`, the orchestration and plan-writer skills, `authoring-detail.md`, `parallelization.md`, `loom-lead-engineer.md`, `loom-advisor.md`, README |
| `planning/guidance/exploration_contract_tests.rs` | planners delegate exploration | `common_brief.md`, the plan-writer skill, `plan-plugin/skills/plan/SKILL.md` |
| `planning/guidance/ending_contract_tests.rs` | when a chat ends, the dependents check, the write-scope rule | the session brief and the plan plugin |
| `plan_session/sandbox/knowledge_context_contract_tests.rs` | `loom knowledge context` allowed and every other subcommand asked, in each authoring scope | the generated settings |

The literals must sit on one line, so rewrapping a pinned file can split one: `rg` each literal after a reflow. The
orchestration skill's coordinator preamble names agent types only as `name = tier` pairs, because `loom usage`'s
`agent_type` infers a transcript's type from bare names in its prompt and skips that form.

## Contracts for a Field That Does Not Exist Yet

A frozen contract for a new serialized field reads it through `serde_json::to_value(value).get("<field>")` and fails
when the key is missing, so the test target compiles before the field exists and names no implementation symbol. A web
contract builds rows through `Omit<Fixture, "<field>"> & { <field>: ... }`, so `tsc` passes before and after the
fixture gains the field.
