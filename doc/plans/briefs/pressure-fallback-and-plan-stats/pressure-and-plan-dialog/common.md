# Common brief: pressure fallback and the plan statistics dialog

Every worker of stage `pressure-and-plan-dialog` reads this file first, then its own brief.
Where a brief and the plan differ, the plan (the file under `doc/plans/` whose name ends
`pressure-fallback-and-plan-stats.md`; loom prefixes the name while the plan runs), its Decisions section above
all, is right.

## Rules for every worker

- Edit only the files your brief lists. A needed edit elsewhere is reported to the orchestrator, never made.
- No git commands that change state, no `loom stage` commands, no full test suite. Compile freely; run your own
  module's tests when the code is ready.
- Never edit a frozen contract file (listed at the end of this file). A contract you believe is wrong is reported.
- Never raise or add a row in `loom/maintainability-baseline.txt`. Limits: 400 lines a file (test files exempt),
  50 lines a function. Extract into a new module when a file would pass 400.
- No backwards compatibility: removed fields, constants and functions go without aliases.
- Report mistakes and surprises in your final message; record them with `loom memory note` as you find them.
- Paths are relative to the repository root. Rust commands run as `cargo <cmd> --manifest-path loom/Cargo.toml`;
  web commands run from `web/` with `node_modules/.bin/<tool>`.

## Pinned interfaces

The workers run in parallel and code against these. The crate builds only once W1's interface and W2's driver are
both in the tree. To make that early, W1's first edit is everything this section pins for `loom/src/pressure/`, and
W2 starts with the wire, the options, the routes and the sandbox rule and takes the driver last. Each runs its test
commands before reporting if the crate builds by then; otherwise it reports the errors that remain and the file
each sits in.

### `loom/src/pressure/availability.rs` (new, W1)

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodexAvailability {
    Ready(std::path::PathBuf),
    Missing(MissingCodex),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingCodex {
    Binary,
    Skill,
}

impl MissingCodex {
    /// Binary: "The codex CLI is not installed."
    /// Skill:  "Codex's pressure skill is not installed under $CODEX_HOME/skills/pressure/."
    pub fn reason(self) -> &'static str;
}

impl CodexAvailability {
    /// `crate::codex::find_codex_path()` and `codex_run::codex_skill_installed()`.
    pub fn detect() -> Self;
    /// A missing binary wins over a missing skill.
    pub fn from_parts(binary: Option<std::path::PathBuf>, skill: bool) -> Self;
    pub fn path(&self) -> Option<&std::path::Path>;
    pub fn missing_reason(&self) -> Option<&'static str>;
}
```

`loom/src/pressure/mod.rs` declares `pub mod availability;` and re-exports both types.

### Shared pipeline (`loom/src/pressure/`, W1)

```rust
pub trait PressureDriver {
    fn delete_report(&mut self, report: &Path) -> Result<()>;
    /// `codex` is None on a Claude-only run: the driver runs Claude `/pressure` alone.
    fn run_pressure(&mut self, round: u32, claude: &str, codex: Option<&str>) -> Result<PressureResult>;
    fn run_address(&mut self, round: u32, slash: &str) -> Result<StepVerdict>;
    /// The round's Codex review is absent or blank, so `/address` does not run. Returns the
    /// verdict the pipeline acts on: the app's returns its stop verdict when a Stop was accepted
    /// (plan Decision D3a), every other implementation `StepVerdict::Continue`.
    fn address_skipped(&mut self, round: u32) -> Result<StepVerdict>;
}

pub struct PipelineInput<'a> {
    // existing fields unchanged, plus:
    /// Whether the Codex review runs. False makes every round Claude `/pressure` alone.
    pub codex: bool,
}

// steps.rs
pub enum Step {
    DeleteReport(PathBuf),
    Pressure { claude: String, codex: Option<String> },
    Address(String),
    Record,
}
pub fn plan_steps(rounds: u32, invocation: &str, report: &Path, codex: bool) -> Vec<Step>;

// record.rs: RecordLine gains
pub codex: bool, // false renders the Claude-only line

// mod.rs: the one test of "Codex wrote a review"
/// True only for a regular file holding at least one non-whitespace byte. Reads in 8 KiB chunks and
/// stops at the first non-whitespace byte or at EOF; no size limit decides the answer.
/// A missing path, a directory and an unreadable file are absent.
pub(crate) fn review_present(report: &Path) -> bool;
```

- `plan_steps` with `codex == false`: per round `DeleteReport` then `Step::Pressure { codex: None }`; then `Record`,
  then the final `DeleteReport`. It is the present sequence without the `Address` steps (plan Decision D2). With
  `codex == true` the sequence is the present one, with `codex: Some(..)`.
- At `Step::Address` the pipeline runs `/address` only when `review_present(report)`. Otherwise it pushes the round
  to `missing_rounds`, calls `driver.address_skipped(round)` and returns its verdict, so a Stop accepted before
  `Step::Record` still ends the run with no record.
- `review_present` replaces every `is_file()` test of the report: `run_step`, the terminal's `report_codex_review`
  (W1) and the app's `classify` in `loom/src/plan_server/pressure/codex.rs` (W2), so a blank file is never
  announced as a written review.
- Record lines:
  - Codex ran: unchanged (`- <date>: Claude <m>, Codex <m>; <n> round(s), review addressed` or
    `..., Codex review missing in round <list>`).
  - Claude-only: `- <date>: Claude <m>; <n> round(s), Claude review only (Codex not installed)`.

### Marker permission (`loom/src/pressure/instruction.rs`, W1)

```rust
/// True only for the exact text `marker_command(marker)` renders, surrounding whitespace aside.
pub fn is_marker_command(command: &str, marker: &Path) -> bool;
```

Plan Decision D11. `marker_command(marker)` (same file, `pub(crate)`, unchanged) is the one renderer of the command.

- Terminal (W1): `loom hook pressure-marker <marker>` decides through `is_marker_command`. The allow is the
  PreToolUse answer `hookSpecificOutput.permissionDecision: "allow"`; anything else gets no output. Never match by
  prefix, substring, first line or pattern. The terminal registers the hook through `claude --settings <json>`:

  ```rust
  // loom/src/commands/pressure/spawn.rs
  pub(super) fn claude_args(slash: &str, marker: &Path, model: &str, effort: &str, loom_bin: &Path) -> Vec<String>;
  ```

  The hook's command is `<escape(loom_bin)> hook pressure-marker <escape(marker)>`, each path escaped with
  `shell_escape::escape`, as `hook_command` in `loom/src/plan_session/sandbox/mod.rs` escapes its paths.
- App (W2): the allow rule of a pressure session's settings becomes
  `format!("Bash({})", crate::pressure::instruction::marker_command(&marker))`
  (`pressure`, `loom/src/plan_session/sandbox/permissions.rs`). `loom/src/plan_session/guard/` is NOT edited: the
  guard never sees a Bash call (`PRE_TOOL_USE_MATCHER`) and never answers allow.

### Terminal lines (`loom/src/commands/pressure/terminal.rs`, W1)

```rust
/// The fallback notes, then, when the candidates are exhausted (whatever their number), the line that
/// names the unavailable model. Empty for an outcome with no notes that is not exhausted.
pub(super) fn fallback_lines(outcome: &CodexOutcome) -> Vec<String>;
```

### Planner wire (`loom/src/plan_server/wire/pressure.rs`, W2) and web schema (W3)

- `PressureOptions` gains `pub codex_missing: Option<String>`: `null` when Codex is ready, otherwise
  `MissingCodex::reason()`. A missing Codex no longer sets `available: false` or `disabled_reason`.
- `disabled_reason::CODEX_MISSING` and `disabled_reason::CODEX_SKILL_MISSING` are deleted.
- `StepState` gains `Skipped` (wire `"skipped"`), used for a `claude_address` step that did not run.
- `PressureRunView` gains `pub codex: bool` (wire `"codex"`): whether the Codex review is part of this run. It is set
  once, when the run is accepted, and is false for a Claude-only run (plan Decision D12).
- `POST` start no longer answers 409 `codex_missing` or `codex_skill_missing`.
- `web/src/plan/api/fixtures/pressure-options.json` gains `"codex_missing": null` and
  `web/src/plan/api/fixtures/pressure-run.json` gains `"codex": true` (W2 edits the fixtures; W3 edits
  `web/src/plan/api/schema-pressure.ts` to match: `codex_missing: z.string().nullable()` on the options,
  `codex: z.boolean()` on the run view and `"skipped"` in the step state enum). Neither field is optional and
  neither is skipped when serialised: the Rust fixture tests compare the fixtures with serde output.

### Dashboard statistics (W4)

- `web/src/components/statistics/plan-dialog.tsx` exports
  `PlanDialog({ id, client, onClose }: { id: string; client: StatisticsClient; onClose: () => void })`.
- `web/src/components/plan-overview/plan-overview-sections.tsx` exports
  `PlanOverviewSections({ record }: { record: PlanStats })`: the `po-body` region named "Plan statistics" (KPIs, token
  mix, timeline, models table) followed by `PlanFooter`. Both dialogs render it.
- `web/src/components/statistics/plan-detail.tsx` and its test are deleted.
- Plan Decision D8 settles three details: `DialogContent` with `showCloseButton={false}` (one button named "Close",
  the header's), focus return through `onCloseAutoFocus`, and a name button without a click handler of its own.

## Design brief

Quoted verbatim into every UI worker's and UI reviewer's prompt. It sets no new direction.

- Planner (pressure dialog and run view): keep the design language of `web/src/plan/ui/DESIGN.md` and
  `web/src/plan/ui/design.css`, and the existing parts in `web/src/plan/chat/pressure/`. A step that will not run is
  drawn with the quiet still glyph and dimmed text the dialog already uses for a step not yet started; no new colour,
  icon set or component library.
- Dashboard (plan statistics dialog): keep the tokens of `web/src/index.css`, the `st-*` classes of
  `web/src/components/statistics/statistics*.css`, the `po-*` classes and the `plan-overview` container of
  `web/src/components/plan-overview/plan-overview*.css`, and the dialog primitive `web/src/components/ui/dialog.tsx`.
  The dialog has the end-of-plan overview's frame (980px maximum width, header, scrolling body, footer) and differs
  from it only in its header and in being closable.
- Words:
  - pressure dialog, Codex missing: the reason sentence from the server, then "This run is the Claude review only:
    no second review and no address step."
  - run view, skipped address step: "Skipped: Codex wrote no review".
  - plans table hint: "Select a plan for its statistics."
  - plan dialog header: eyebrow `<project or Unlabelled> · <finished date> · whole plan`, the plan name as title,
    the plan id in the mono style, the stage-count pill, a "Close" button.
  - plan dialog states: "Loading the plan record…"; "This plan is no longer in the archive"; "The plan record could
    not be read: <detail>" with "Retry".
- States to cover: loading, error with retry, ready, both themes, and the viewport widths `loom-frontend-design`
  names. Focus returns to the plan's name button when the dialog closes. Motion respects `prefers-reduced-motion`.

## Frozen contract files

- `loom/src/pressure/fallback_contract_tests.rs`
- `loom/src/commands/pressure/fallback_contract_tests.rs`
- `loom/src/plan_session/sandbox/fallback_contract_tests.rs`
- `loom/src/plan_server/pressure/options/fallback_contract_tests.rs`
- `web/src/plan/chat/pressure/contracts/codex-missing.contract.test.tsx`
- `web/src/components/statistics/plan-dialog.contract.test.tsx`
