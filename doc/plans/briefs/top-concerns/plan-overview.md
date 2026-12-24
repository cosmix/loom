# plan-overview: put the plan overview back into signals

Read `common.md` beside this file first.

**Defect.** `read_plan_overview` in `loom/src/orchestrator/signals/generate/context.rs` runs `config_content.parse::<toml::Value>()`. In toml 1.x that parses a single value, so any `config.toml` with a `[plan]` table fails, `.ok()?` hides it, and no signal ever carries the overview.

**Owns:** `loom/src/orchestrator/signals/generate/context.rs`.

**Change.** Replace the body of `read_plan_overview(work_dir: &Path) -> Option<String>`:

- Call `crate::fs::resolve_source(work_dir)` (`loom/src/fs/mod.rs`), which returns `Result<Option<(PathBuf, PathBuf)>>` as (configured, resolved). It reads the config correctly, joins the main project root and follows the worktree's work-directory link.
- Read the resolved path, then call the existing `extract_plan_overview_from(&content, &configured.display().to_string())`. The configured path stays the label.
- A read or parse error must not stop the signal: return `None`, but log it with `tracing::warn!` naming the path. A missing plan source stays a silent `None`.
- Keep the opt-out (`plan_overview == Some(false)`), the 4096-byte cap and `truncate_overview` as they are. Drop imports that become unused.

**Tests**, in the file's own test module: a temp work directory whose `config.toml` holds `[plan]` with `source_path = "doc/plans/PLAN-x.md"` and a plan with `## Overview` / `This plan does X.` gives an overview containing that sentence; a stage with `plan_overview: Some(false)` gives `None`; an unparsable config gives `None`.

**Contract file (never write):** `loom/src/orchestrator/signals/generate/overview_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::` passes. If a signal test now sees an overview where it saw none, fix the expectation only when the test is in your file; otherwise report it.
