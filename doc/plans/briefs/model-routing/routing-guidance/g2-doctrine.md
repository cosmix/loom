# G2: Rule 7 doctrine, agent files and their tests

Agent: `loom-software-engineer`. First read `common.md` in this directory: the routing table,
the byte ceilings and the phrases tests pin. The wording below is settled; your work is to
apply it, fit it under the ceilings and keep the contract tests green.

## Files owned

- `CLAUDE.md.template`
- `skills/loom-orchestration/SKILL.md`
- `agents/loom-software-engineer.md`
- `agents/loom-advisor.md`
- `agents/loom-lead-engineer.md`
- `loom/src/planning/guidance/text/common_brief.md`
- `loom/src/commands/knowledge/bootstrap/prompt.rs` (one sentence, section 4)
- `loom/src/orchestrator/signals/tests_doctrine_blocks.rs`
- `loom/src/orchestrator/signals/session_start_doctrine_contract_tests.rs`
- `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`
- `loom/src/planning/guidance/exploration_contract_tests.rs`
- `loom/src/orchestrator/signals/format/codex_native.rs` and
  `loom/src/orchestrator/signals/format/codex.rs` (section 7)
- `loom/src/orchestrator/signals/format/sections_contract_tests.rs` (the digest rows of the
  Codex-bearing sections only)
- `loom/src/orchestrator/signals/mod.rs` (one `mod` line)

`agents/loom-software-developer.md` is not edited: its frontmatter stays `effort: high`
(`loom/tests/software_developer_contracts.rs` pins it) and it has 141 bytes of headroom.

## 1. `agents/loom-software-engineer.md`

Line 6: `effort: high` becomes `effort: medium`. Nothing else in the file changes.

## 2. `CLAUDE.md.template`, Rule 7 table (lines 113-128)

Start by measuring: `wc -c CLAUDE.md.template` (20,548 at the plan's base; ceiling 21,000).
Replace four rows. The first column stays as it is.

- `loom-software-developer`: model cell `Haiku (effort high; `effort: medium` for mechanical
  edits)`; use cell `The default when the brief settles every decision (files, signatures,
  visibility, check command): wiring, boilerplate, fixtures, renames, doc sync, contained unit
  tests, mechanical review fixes`.
- `loom-software-engineer`: model cell `Sonnet (effort medium; `effort: high` to debug or
  converge failing tests)`; use cell `Work needing open-ended exploration or iteration on
  failing tests, stateful verification, behavioural review fixes; refactors to spec`.
- `Explore`: model cell `Haiku; `model: sonnet` to read behaviour`; use cell `Codebase
  exploration past one lookup, at `effort: medium` (`effort: high` only to trace concurrency
  or a state machine); an omitted `model` locates on haiku; a main session on opus or fable
  never sweeps the codebase itself`.
- Native Codex worker: model cell `gpt-6.1-terra; gpt-6.2-sol for substantial units;
  gpt-6.2-astra or gpt-6-luna only on explicit request`; in the use cell, `--effort high`
  (`xhigh` only for a unit the plan marks algorithmically hard)` becomes `--effort high`
  (`medium` for boilerplate and wiring; `xhigh` only for a unit the plan marks algorithmically
  hard)`. Keep `--model <tier>` and "1500 s deadline" on the row.

These add about 430 bytes against 452 of headroom. If the file ends above 20,990 bytes, cut
in this order until it fits: "contained " in the developer row; "(files, signatures,
visibility, check command)" down to "(files, visibility, check)"; ", stateful verification"
in the engineer row. Cut nothing else and nothing outside these four rows.

## 3. `skills/loom-orchestration/SKILL.md`

Start by measuring: `wc -c` (25,394 at the plan's base; ceiling 25,600). Rule 7 points 1-5
(the text between the `## Rule 7 — Model allocation` heading and the paragraph that begins
"A signal's") must stay byte-identical to `BLOCK_B` in
`loom/src/orchestrator/signals/tests_doctrine_blocks.rs`, hard wraps and indentation included:
make every edit in both files. Keep the existing wrap width when you re-wrap a changed
sentence. `BLOCK_B` must keep its opening `const BLOCK_B: &str = r#"` and closing `"#;`.

Inside Rule 7 point 3 (and `BLOCK_B`):

a. The HAIKU sentence pair becomes: "HAIKU (loom-software-developer, effort high; pass
   `effort: medium` for mechanical edits): the default for a piece whose brief settles every
   decision — files, visibility, exact change, check command. Never haiku: an open decision, a
   bug of unknown cause, concurrency, security-sensitive code, a data-loss path, stateful git
   or server verification."
b. The sentence that begins "Exploration beyond one graph lookup or one ranged read goes to
   `Explore` at" and ends "when the answer requires reading behavior." becomes: "Exploration
   beyond one graph lookup or one ranged read goes to `Explore` as Session start says, never
   to a main session on opus or fable." This removes about 190 bytes and pays for the rest.
c. "a unit the plan marks algorithmically hard runs at xhigh." becomes "a unit the plan marks
   algorithmically hard runs at xhigh, boilerplate and wiring at medium."
d. "gpt-6-luna only when the user or the plan asks" becomes "gpt-6.2-astra or gpt-6-luna only
   when the user or the plan asks".
e. "SONNET (loom-software-engineer):" becomes "SONNET (loom-software-engineer, effort medium;
   pass `effort: high` to debug or converge failing tests):".
f. "The orchestrator passes no `effort` on a first attempt." becomes "The orchestrator passes
   no `effort` to opus on a first attempt."

Outside Rule 7:

g. Session start (lines 41-44): "`model: haiku` to locate, the default sonnet when the answer
   needs reading behavior, both at `effort: high`." becomes "`model: haiku` to locate (an
   omitted `model` gets haiku), `model: sonnet` when the answer needs reading behavior, both at
   `effort: medium`; `effort: high` only to trace concurrency or a state machine."
h. Coordinator preamble (line 128): "(`model: haiku` to locate, sonnet to read behaviour,
   `effort: high`)" becomes "(`model: haiku` to locate, `model: sonnet` to read behaviour,
   `effort: medium`)".

If the file ends above 25,590 bytes, shorten (a) by dropping ", stateful git or server
verification" and then (g) by dropping "(an omitted `model` gets haiku)". Cut nothing else.

## 4. Agent files and the planning brief

- `agents/loom-advisor.md:39`: "at `effort: high`" becomes "at `effort: medium`". The line
  still starts "- Spawn only `Explore`".
- `agents/loom-lead-engineer.md:58`: "`model: haiku` to locate and the default sonnet to read
  behaviour, both at `effort: high`." becomes "`model: haiku` to locate and `model: sonnet` to
  read behaviour, both at `effort: medium`." Line 80: "(`model: haiku` to locate, the default
  sonnet to read behaviour, `effort: high`)" becomes "(`model: haiku` to locate, `model:
  sonnet` to read behaviour, `effort: medium`)". Line 56 already sends "a fully specified
  piece" to `loom-software-developer` (haiku); change those words to "a piece whose brief
  settles every decision" and add no second sentence.
- `loom/src/planning/guidance/text/common_brief.md:41`: "Pass `effort: high` with every
  `Explore` spawn" becomes "Pass `effort: medium` with every `Explore` spawn". The rest of the
  sentence (`model: haiku` for a location, `model: sonnet` for behaviour) stays.
- `loom/src/commands/knowledge/bootstrap/prompt.rs:35`: the knowledge-bootstrap prompt spawns
  `Explore` subagents that read behaviour and return semantic knowledge entries, with no
  model, so after G1 they would run on haiku. "Spawn one `Explore` subagent per assignment,
  all in one message." becomes "Spawn one `Explore` subagent per assignment with
  `model: sonnet` and `effort: medium`, all in one message." The stage's wiring check matches
  the literal "`Explore` subagent per assignment with `model: sonnet`". No test pins this
  line; keep the rest of the prompt and its `format!` placeholders unchanged, and run
  `cargo test --manifest-path loom/Cargo.toml --lib commands::knowledge::bootstrap`.

## 5. Tests that pin the old wording

Each of these asserts the phrase `effort: high` for `Explore`. Change the pinned phrase to
`effort: medium` and change nothing else in the assertion:

- `loom/src/orchestrator/signals/session_start_doctrine_contract_tests.rs:14`
  (``"`effort: high`"`` in `REQUIRED`).
- `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs:109-110` (the advisor
  spawn line and its message).
- `loom/src/planning/guidance/exploration_contract_tests.rs:66` (the planning brief) and `:81`
  (the plan-writer's `### Explore first`; unit G3 writes that section with `effort: medium`
  and `model: haiku`).

The `assert!` edit at `delegation_doctrine_contract_tests.rs:109-110` raises a test-integrity
event (`TI-edit-<path>`); the array-literal edits at `session_start_doctrine_contract_tests.rs:14`
and `exploration_contract_tests.rs:66,81` keep their `assert!` statements and may raise none.
The stage's main agent disputes whatever `loom stage review integrity` lists; list each changed
assertion in your report with its file and line.

## 6. Verify

```bash
wc -c CLAUDE.md.template skills/loom-orchestration/SKILL.md
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::
cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::
cargo test --manifest-path loom/Cargo.toml --test software_developer_contracts
web/node_modules/.bin/markdownlint-cli2 skills/loom-orchestration/SKILL.md agents/loom-software-engineer.md agents/loom-advisor.md agents/loom-lead-engineer.md
```

`planning::guidance::exploration_contract_tests` fails on the plan-writer assertion until G3
has returned; report that state instead of editing the plan-writer skill.

## 7. Codex signal text

Follow `common.md` "Codex signal text": one sentence for the terra `--effort medium` case and
one astra tier line in `codex_native.rs`, "luna and astra" in the mixed-lane paragraph of
`format/codex.rs`, and the `#[cfg(test)] mod routing_signal_contract_tests;` line in
`signals/mod.rs`. Then run
`cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::sections_contract_tests`
and update only the rows whose section text you changed to the length and SHA-256 the
failure prints. If that test also fails at the stage base for an unrelated row (see the plan's
Operator follow-up 1), report it and leave that row alone. Run
`cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::` afterwards:
`effort_doctrine_contract_tests` and `routing_signal_contract_tests` must pass.

## Report

Files changed, both byte counts, which cuts from sections 2 and 3 you used, the list of
changed assertions, each command with its result.
