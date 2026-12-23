# Doctrine Cross Surface

> Pins

## Doctrine Block Cross-Surface Pinning

A **doctrine block** is a fixed chunk of agent guidance that must appear byte-identically on several surfaces at once: a runtime signal prefix, a signal section, a skill, a hook's preamble text. loom has six named, positively pinned blocks; the constants live in `orchestrator/signals/tests_doctrine_blocks.rs` (`BLOCK_A`, `BLOCK_B`, `BLOCK_D`), `tests_doctrine_waiting.rs` (`BLOCK_C`) and `tests_doctrine_v2.rs` (`BLOCK_E`, `BLOCK_F`).

| Block | Content | Surfaces pinned (test) |
| --- | --- | --- |
| `BLOCK_A` | Subagent no-verify rule | standard stable prefix, `loom-hooks/_subagent-preamble.txt`; absent from the integration-verify prefix (`block_a_agrees_across_every_surface`) |
| `BLOCK_B` | Model allocation and delegation ladder, with the codex tier constants | `skills/loom-orchestration/SKILL.md` only (`block_b_agrees_across_every_surface`, which also asserts each codex identifier constant) |
| `BLOCK_C` | Subagent wait doctrine ("Checking on subagents...") | the orchestration skill only, absent from every stable prefix (`block_c_*`) |
| `BLOCK_D` | Subagent context-ceiling rule | standard and integration-verify prefixes and `_subagent-preamble.txt` (`block_d_agrees_across_every_surface`) |
| `BLOCK_E` | Plan-v2 review order: review until clean, then the gate; only failed checks run again | the `## Review Gate` section of a v2 stage signal and the orchestration skill (`block_e_agrees_across_every_surface`) |
| `BLOCK_F` | Stage exits: file every dispute, then one `loom stage verdict <stage-id> --wait 540`; contract disputes name files with `--replacement`; the refused-commit rule | standard, integration-verify and knowledge-distill prefixes only (`block_f_agrees_across_every_surface`; `exit_doctrine_contract_tests.rs` also holds the standard prefix to `STANDARD_PREFIX_CEILING`) |

`BLOCK_D` exists because a subagent that never sees the PostToolUse hook's literal `SUBAGENT CEILING REACHED` line has no way to know it has not reached its ceiling. The preamble file is a pinned surface because `loom-hooks/subagent-start.sh` delivers it to every typed subagent; the template's section 4-7 only says Rule 5 reaches a subagent there.

`CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md` are `include_str!`'d into the doctrine tests (`tests_doctrine_prefixes.rs` separately pins what each stable-prefix generator carries; see [signal-generation](../architecture/signal-generation.md)), so moving either file is a compile error and a change to either is checked against every block. `loom/src/orchestrator/signals/tests_size.rs` caps the template at `CLAUDE_MD_TEMPLATE_MAX_BYTES`, the orchestration skill at `ORCHESTRATION_SKILL_MAX_BYTES`, the stable prefix at `STABLE_PREFIX_MAX_BYTES` and the standard boilerplate floor at `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES`; read the values there. The template and skill ceilings equal the measured sizes, as do the prefix and floor ceilings at the time they are set, so an addition needs a trim or a plan-authorized raise of the constant. `delegation_doctrine_contract_tests.rs` holds its own copies of the two caps (`CLAUDE_MD_TEMPLATE_CAP`, `ORCHESTRATION_SKILL_CAP`).

`tests_guidance_manifest.rs` is the relocation manifest for text moved out of the template or the skill. It lists each relocated item with its new home and a literal needle (`RELOCATIONS`) and freezes the template's `###` headings and rule bullets (`FROZEN_LINES`). Move or reword a relocated item and its needle changes with it; a needle must occur only in its home.

Drift is invisible to ordinary acceptance criteria: a search for an anchor phrase on each surface proves a substring exists, never that the surfaces agree.

**The pattern:**

1. **One authority, written first by the orchestrator.** `skills/loom-orchestration/SKILL.md` for an orchestrator rule, `CLAUDE.md.template` for a hard stop, or the stage's brief for a stage-scoped change. When a new rule contradicts a pinned block, reword the block and every pinning needle; never leave the block frozen against live doctrine, and never let a subagent write new foundation text.
2. **Pin with equality.** One test `include_str!`s each static surface, calls the generator for each runtime surface and asserts byte equality (containment of identifiers for `BLOCK_B`).
3. **Exceptions travel with the copied block.** A carve-out must survive a paste into a subagent prompt.
4. **Frame outside the block.** Surface-specific framing sits outside the pinned bytes.
5. **Retired phrasing gets a negative pin.** `RETIRED_PHRASES` in `tests_doctrine_blocks.rs` is asserted absent (`tests_doctrine/verify_guidance.rs`) from `guidance_surfaces()` (template, plan-writer and orchestration skills, preamble, `agents/*.md`, the generated stable prefix). `loom-hooks/` scripts are not covered, so also search them by hand.

**The table is itself a drift surface:** adding or retiring a block includes updating it.

**Known tradeoff:** byte-identical blocks cannot carry per-language examples. `BLOCK_A` carries one Rust example; append other languages after the block as surface-local text.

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
| `orchestrator/signals/delegation_doctrine_contract_tests.rs` | the lead rule (`share a design decision`, retired wordings absent), a lead delegating its reading, `effort: medium` on the advisor's `Explore`, `waves of at most three`, both byte caps | `CLAUDE.md.template`, the orchestration and plan-writer skills, `authoring-detail.md`, `parallelization.md`, `loom-lead-engineer.md`, `loom-advisor.md`, README |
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

## The Preamble Test Block Has a Byte Cap

The test-rule block of the subagent preamble, from the first test bullet through the full-gate bullet, is capped at 765 bytes (`verification_core_doctrine_contract_tests.rs::worker_test_runs_use_loom_test_on_every_surface`). Add a caveat after the last bullet.

## Moving a Doctrine Sentence Between Surfaces

A sentence that leaves one surface takes its pins with it, in the same change:

- The test that asserts its needle reads the new home; a needle whose sentence is deleted leaves the test.
- `tests_guidance_manifest.rs` names the new home in `RELOCATIONS`; its `FROZEN_LINES` and counts follow the headings and rule bullets that moved.
- A retired sentence, name or path gets a sentinel in `RETIRED_PHRASES` (`tests_doctrine_blocks.rs`). A sentinel is at least 12 characters, a flag appears only as the whole `loom <command path> --flag` pair, and no sentinel may sit inside a kept sentence. A string added to a plan's retired list after review needs its ledger entry too, or no test rejects its return.
- A test that asserts a retired string is absent builds it from two halves so it does not match itself.
- When a doctrine sentence is corrected, compare every clause of it with the code that decides it ([mistake](../mistakes/review-integration-verification.md)).

## Orphan Classes for a Deletion Plan

A plan that deletes what earlier work orphaned lists classes of member, each with a listing rule and a proof that none remains, and derives the members at stage time on the tree the stage runs on:

| Class | Member | Decided by |
| --- | --- | --- |
| Removed commands and flags | doctrine naming a command or flag the CLI lacks | resolving each against `--help` of the worktree's own build |
| Removed names | a deleted path or environment name still named | `git diff --diff-filter=D` against the pre-plan tree, then `rg -F` |
| Retired phrases | a retired sentence surviving on a surface its stage did not own | each plan's retired list, searched over the tracked tree |
| Unread doctrine | a sentence telling a session to take a decision the daemon takes | reading |
| Dead hooks and record kinds | no producer of the trigger, or no constructor outside tests | registration tables, `loom map --impact` |
| Unread code | the last reader outside tests is gone | `loom map --impact` and `rg -w` |
| Pins | a test asserting deleted text or calling deleted code | follows its member |
| Stale knowledge | a knowledge page outside the mistakes files naming what was deleted | the path rule over `doc/loom/knowledge` |

A class a command can decide is proved by that command from git and the tree alone, because a worker-written list proves nothing about a member the worker did not list. A class that needs judgement is run again over the whole tree by a reader with no file set. A hook is dead only by its trigger: a hook that still fires in a session outside a loom plan is alive.
