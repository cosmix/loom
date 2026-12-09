# D: built-in defaults and the README

Lane: codex, `gpt-6.2-sol`, effort high. Mechanical: every value is given. First read `common.md`
in this directory. You run beside K1, which owns `loom/src/claude.rs` and the tests under
`loom/src/user_config/tests.rs` and
`loom/src/fs/work_dir/config_sections/models_config/tests.rs`; K1 updates the literals there.

## Files owned

- `loom/src/models/stage/defaults.rs`
- `loom/src/codex.rs`
- `loom/src/user_config/plan.rs`
- `loom/src/user_config/plan_authoring.rs`
- `loom/src/user_config/plan/tests.rs`
- `loom/src/user_config/overview_default_contract_tests.rs`
- `loom/src/commands/status/web/config_api/tests/updates.rs`
- `loom/src/cli/types_pressure.rs` (the two `--help` doc comments only)
- `README.md`

## Rust changes

1. `loom/src/models/stage/defaults.rs`, `default_model` and `default_reasoning_effort`:
   Standard sonnet / medium; Knowledge sonnet / medium; KnowledgeDistill sonnet / medium;
   IntegrationVerify sonnet / high. Rewrite each arm's comment to the reason that now holds, in
   one or two sentences: a standard stage's main session decomposes, briefs and runs the gate,
   and its subagents carry their own effort; knowledge bootstrap delegates reading to `Explore`
   and writes through the CLI; distillation is a linear pass over compact memories;
   integration-verify coordinates, and its prober and first-round reviewers stay on opus through
   their own settings. The comment near line 77 that says "Explore/sonnet subagents" becomes
   "`Explore` subagents".
2. `loom/src/codex.rs`: `DEFAULT_PRESSURE_CODEX_EFFORT` is `"high"`. `CODEX_IMPLEMENTER_EFFORT`
   stays `"high"`.
3. `loom/src/user_config/plan_authoring.rs`: the plan authoring effort default is `"medium"`
   (spec authoring stays opus / medium, plan authoring model stays opus).
4. `loom/src/user_config/plan.rs`: `DEFAULT_PLAN_OVERVIEW_MODEL` is `"haiku"`.
5. Tests in your files that pin the old values:
   `loom/src/user_config/plan/tests.rs` (`plan_toml_lists_all_resolved_keys` pins the rendered
   `[plan]` block), `loom/src/user_config/plan_authoring.rs` (inline `authoring_defaults`,
   near line 41: `plan_plan_authoring_effort()` becomes `"medium"`),
   `loom/src/user_config/overview_default_contract_tests.rs`
   (`overview_model_defaults_to_sonnet`: rename to `overview_model_defaults_to_haiku`, expect
   `haiku` when unset, and make the "explicit value wins" case set `sonnet`),
   `loom/src/commands/status/web/config_api/tests/updates.rs` near line 323 (`old == "high"` for
   `standard_effort` becomes `"medium"`). Change a literal only to the value `common.md` gives;
   never delete an assertion.
6. `loom/src/cli/types_pressure.rs:36` and `:44`: the doc comments that clap shows as `--help`
   say "(default: xhigh, or pressure.claude_effort)" and the same for codex; `xhigh` becomes
   `high` in both.

Then run `rg -n '"xhigh"|"opus"|"high"|"sonnet"' loom/src loom/tests --glob '*.rs'` and list in
your report every test that asserts a built-in default this brief or K1 changed and that sits
in a file no unit owns. Do not edit those files: the stage's main agent routes them to one fix
worker. The known ones: `loom/src/pressure/models.rs:139,141` (inline
`all_defaults_when_nothing_set`), `loom/src/commands/pressure/tests.rs:153,157,168`,
`loom/src/planning/summary/config/tests.rs:15`,
`loom/src/planning/guidance/models/tests.rs:18-21`,
`loom/tests/summary_engine_contracts.rs:32`,
`loom/tests/planning_summary_cli_contracts.rs:242`.

## README.md

Rewrite to the new truth; no "was", "previously" or change-log phrasing.

1. The configuration key table (near lines 908-950): set the default column for every key in
   `common.md` "Changed built-in defaults". Add a row for each of the seven new keys with its
   default and the help text K1 uses (see `k1-registry.md` item 3); for
   `models.standard_code_reviewer_model` the default cell reads "unset (uses
   `models.code_reviewer_model`)". Put the `docs.root` row, which sits between the two contract
   writer rows, after the last `models.*` row.
2. The pressure defaults (near lines 672 and 681-683): Claude effort high, Codex effort high.
3. `## Model Allocation` (near line 1369): the stage-type table becomes standard sonnet /
   medium, knowledge sonnet / medium, knowledge-distill sonnet / medium, integration-verify
   sonnet / high. The TOML sample shows the new defaults and adds the seven keys. The prose
   after it (near lines 1386 and 1411) says: merge resolvers start on `models.merge_model` /
   `models.merge_effort` and a later attempt on the same merge runs on at least opus at high;
   adjudication runs on `models.adjudication_model` / `models.adjudication_effort`, except an
   integrity dispute made only of assertion edits, which runs on `models.adjudication_edit_*`;
   the first review round of a standard stage uses `models.standard_code_reviewer_model` when
   set; a conflict confined to the knowledge `INDEX.md` is merged by loom itself, which
   regenerates the index, and starts no resolver session. Remove the sentence that says merge
   and adjudication are not configurable through `[models]`.
4. The delegation bullet near line 549: where it describes the tiers, say
   `loom-software-engineer` runs at effort medium and takes `effort: high` to debug or to
   converge failing tests; `loom-software-developer` is the default for a brief that settles
   every decision and takes `effort: medium` for mechanical edits; `Explore` runs at
   `effort: medium`, on haiku to locate (the default when no model is passed) and on
   `model: sonnet` to read behaviour. Keep the phrase "share a design decision" wherever the
   README uses it: a test pins it.
5. The agent table after `## Model Allocation` (near lines 1390-1394):
   `loom-software-engineer` becomes `Sonnet (effort medium)`, its use text adding "takes
   `effort: high` to debug or converge failing tests"; `loom-software-developer` stays
   `Haiku (effort high)` with the use text "the default for a brief that settles every
   decision; callers pass `effort: medium` for mechanical edits". The integration-verify rows
   and the TOML sample line `integration_verify_effort = "xhigh"` (near lines 1365 and 1379)
   follow `common.md`. Check the lead-engineer row's `Explore` mention (near line 1405)
   against the routing above.
6. The settings paragraphs near lines 1024 and 1035: "thirty-six base configuration keys" and
   "the thirteen `models.*`" and "Thirty-three of the thirty-five keys have a project tier"
   are counts. Seven keys join, each with a project tier, so each count rises by seven:
   "forty-three base configuration keys", "the twenty `models.*`", "Forty of the forty-two
   keys have a project tier". The stage's main agent checks them against the `KEYS` length
   once K1 has returned.

## Done

`cargo check --manifest-path loom/Cargo.toml --all-targets` shows no error in a file you own.
`rg -n 'xhigh' README.md` lists only lines about a Codex unit the plan marks algorithmically
hard or about values a user may set. The stage acceptance runs
`rg -n -e 'integration_verify_effort = .xhigh' -e 'Sonnet .effort high' -e 'thirteen .models' -e 'thirty-five keys' -e 'default: xhigh' README.md loom/src/cli/types_pressure.rs`
and expects no match.
