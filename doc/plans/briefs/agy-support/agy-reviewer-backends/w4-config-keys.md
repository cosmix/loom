# w4-config-keys: pressure.agy_model and pressure.agy_effort

Read doc/plans/briefs/agy-support/common.md first; this brief repeats nothing from it. Record
every mistake and decision with loom memory note / loom memory decision; never edit
doc/loom/knowledge. Locate before reading: loom map --outline <file>, loom map --find-all
<symbol>, loom map --impact <symbol>.

UI WORK: this brief edits one settings caption (web/src/components/settings-model.ts); load the
loom-frontend-design skill before touching it (Skill(skill="loom-skills",
args="loom-frontend-design")).

## Design brief

DESIGN BRIEF (agy review in the pressure UI; quoted verbatim in every UI brief of this stage).
Keep the planner visual system of web/src/plan/ui/DESIGN.md: the rail grammar of
pressure-timeline.tsx and rail-step.tsx, the dot and arrow rules of its Status section, the
existing tokens (--tone-completed, --muted-foreground, --border, --type-ui, --type-title); add no
colour, font, surface, card or tile. Agy is a second reviewer drawn exactly as Codex is: its own
stop on the rail, named "Agy", in the round's split beside Codex, with its model id and outcome as
the muted line under its name; a running agy review turns one arrow; a written agy review shows
the quotation and the report chip a written Codex review shows. The line splits for every review
that runs and joins before the address step. A run without agy draws no agy stop. In the dialog,
an unavailable agy draws its review node as a step that will not run, with the server's reason
beside it, as a missing Codex is drawn, and an available agy adds one Agy row (model and effort
pickers) after the Codex row, whose effort list follows the chosen model. The activity pill
lists "Agy reviewing" with the LED Codex uses. Words that exist today for a Codex-only run stay
as they are.

## Goal

Add two configuration keys, pressure.agy_model (one of crate::agy::AGY_MODELS, default
crate::agy::DEFAULT_PRESSURE_AGY_MODEL, "gemini-4-carbon") and pressure.agy_effort (one of
crate::agy::AGY_EFFORTS, default crate::agy::DEFAULT_PRESSURE_AGY_EFFORT, "high"), at user and
project scope, through every surface the Codex pair reaches, plus completion of --agy-model.
Whether the effort suits the model is checked when a run starts (worker w1), never here. These two
keys are the only agy settings in the plan: loom ask --backend agy has a fixed effort and an
overridable --model and no key (w5). A non-default pair reaching the pressure launch is proven by w1's
models and dispatch tests; this worker proves the keys resolve and are refused when invalid.

## Files you own

- loom/src/user_config/keys.rs, pressure.rs, workspace.rs, tests.rs, tests/**
- loom/src/fs/work_dir/config_sections/pressure_config.rs
- loom/src/completions/dynamic/mod.rs, commands.rs, tests/tests_commands.rs
- loom/src/commands/status/web/config_api/tests/pressure_matrix.rs
- loom/src/commands/config/** tests only if a count or row list there pins the key set
- web/src/api/fixtures/config.json, web/src/components/settings-model.ts and its test

Read-only: loom/src/agy/mod.rs (the constants), loom/src/cli/types_pressure.rs (w1 adds the
flags), loom/src/pressure/models.rs (w1 calls your getters).

## Interfaces you provide (w1 calls them)

```rust
impl UserConfig {
    pub fn pressure_agy_model(&self) -> &str;   // the set value or DEFAULT_PRESSURE_AGY_MODEL
    pub fn pressure_agy_effort(&self) -> &str;  // the set value or DEFAULT_PRESSURE_AGY_EFFORT
}
impl PressureConfig {
    pub fn agy_model(&self) -> Option<&str>;    // only a value in AGY_MODELS
    pub fn agy_effort(&self) -> Option<&str>;   // only a value in AGY_EFFORTS
}
```

## Steps (copy the Codex pair each time)

1. keys.rs:110-123: two KeySpec entries after pressure.codex_effort, kind
   ValueKind::Enum(crate::agy::AGY_MODELS) and ValueKind::Enum(crate::agy::AGY_EFFORTS), help
   "agy model loom pressure uses for the agy review" and "agy reasoning effort loom pressure
   uses for the agy review". keys.rs is 293 lines.
2. user_config/pressure.rs: fields agy_model and agy_effort parsed with parse::get_enum (lines
   38-44 pattern; agy needs no superseded-id resolution), the two getters (lines 81-97 pattern),
   the value_of arms (lines 147-154), and the two keys in the rendered section (line 180).
3. pressure_config.rs: the two fields and getters with allowed::allowed_value (lines 62-69
   pattern) for both.
4. workspace.rs:242-256 pressure_key: "agy_model" and "agy_effort" arms.
5. completions: commands.rs:127-130 gains complete_agy_model_names over AGY_MODELS; mod.rs:225
   gains the "--agy-model" arm; a test beside tests_commands.rs:193.
6. config_api/tests/pressure_matrix.rs: the two rows.
7. web/src/api/fixtures/config.json: regenerate as loom/src/commands/status/web/config_api/tests.rs
   lines 209-219 say (REGEN_FIXTURE=<path>, then node_modules/.bin/oxfmt from web/).
8. settings-model.ts:170-173 ROW_CAPTIONS: "pressure.agy": "agy review".
9. user_config/tests.rs: the default and set-value assertions at lines 104-105, 140-154 and
   365-368 gain the agy keys; add a test that "max" is refused for pressure.agy_effort.

## Traps

- doc/loom/knowledge says nothing specific here; follow the Codex pair exactly, including
  doc comments that name the default constant.
- A project value that is not in the list is ignored with a warning (pressure_config.rs pattern);
  never fail the whole section.

## Check before reporting

```bash
rustfmt --edition 2021 --check <each .rs file you changed>
cargo test --manifest-path loom/Cargo.toml --lib user_config
cargo test --manifest-path loom/Cargo.toml --lib fs::work_dir::config_sections
cargo test --manifest-path loom/Cargo.toml --lib completions::dynamic
cargo test --manifest-path loom/Cargo.toml --lib config_api
cd web && bun run typecheck && bun run format:check && bun run test src/components/settings-model.test.ts
```

## Report

Files changed; the regenerated fixture's new entries; any test that pinned the key count.
