//! The pinned doctrine literals `tests_doctrine.rs` checks every guidance
//! surface against, plus the phrase table its retirement-regression test
//! sweeps for. Split out purely to keep `tests_doctrine.rs` itself readable
//! and under its line budget - these are DATA the parent's `#[test]`
//! functions assert against, not test logic of their own. Transitively
//! `#[cfg(test)]`: the parent module is gated in `signals/mod.rs`.

/// BLOCK-A - the no-verify rule, verbatim. Every surface except the
/// integration-verify prefix must carry this text byte for byte;
/// `loom hook run subagent-verify-guard` prefixes it with a hook-only
/// "BLOCKED" framing line, which is deliberately not part of the block.
pub(super) const BLOCK_A: &str = "VERIFICATION IS THE MAIN AGENT'S JOB - NOT YOURS:
- Compile the files YOU wrote as often as you need, and format them,
  with the project's own build and formatter commands scoped to those
  files. No linter and no formatter run over the whole project.
- Run the tests for the code YOU wrote, and its module, when you are
  confident your code is ready or your fix is correct. Never the whole
  test suite: the stage's gate runs it.
- Report instead: files changed, assumptions made, anything unresolved.
  The stage's gate compiles, tests, and lints; the MAIN AGENT fixes.";

/// BLOCK-B - the model playbook, verbatim.
///
/// A raw literal: point 4 quotes the phrase an orchestrator uses to talk
/// itself into escalating ("This feels subtle"), so it carries `"` inside.
pub(super) const BLOCK_B: &str = r#"1. DELEGATION IS A COST DECISION: TOKENS TIMES MODEL TIER (hard stop 6). A
   stage's main agent decomposes the work, briefs subagents, owns the gate and
   commits. A spawn costs a written brief, the subagent's boot (about 28,000
   tokens before it reads anything) and a harvest turn. The main agent makes a
   change itself only when ALL of these hold: at most 20 changed lines, in at
   most 2 files it has already read this session, no further exploration, and
   one command proves it. Anything larger is delegated. A main session running
   FABLE delegates even those: a cheaper tier can do them, and every fable turn
   costs more than the spawn.
2. INVESTIGATION ENDS IN A BRIEF OR IN A SMALL CHANGE. The moment you finish
   reading the code and know what the fix is, apply point 1's test. If it
   fails, you are at the delegation boundary: write the understanding down
   (file:line, root cause, the change to make, signatures, patterns to match,
   acceptance) and spawn. The diagnosis being yours does not make a large
   change yours.
3. EVERYTHING BEYOND POINT 1 IS DELEGATED, to as FEW subagents as the work
   allows, at the CHEAPEST tier that can do the piece. Size each assignment so
   the subagent typically finishes under about 400,000 tokens, and never split
   below what that needs: every extra spawn pays the boot cost again. Pick PER
   SUBAGENT by what that piece needs, never once for the whole stage, and
   default downward. HAIKU (loom-software-developer, effort high; pass
   `effort: medium` for mechanical edits): the default for a piece whose brief
   settles every decision — files, visibility, exact change, check command.
   Never haiku: an open decision, a bug of unknown cause, concurrency,
   security-sensitive code, a data-loss path, stateful git or server
   verification. Exploration beyond one graph lookup or one ranged read goes to
   `Explore` as Session start says, never to a main session on opus or fable.
   CODEX (effort high)
   takes straightforward, well-specified implementation (one concern, pinned
   interfaces, mechanical acceptance, no git, no `.loom/`) when the stage lists
   codex in implementers, the lane is available and quota has
   room; a unit the plan marks algorithmically hard runs at xhigh, boilerplate
   and wiring at medium. No lane is
   first or default; list order means nothing. Codex may take a
   bounded exploratory piece: one that explores an unfamiliar path inside the
   files it owns, using the navigation kit, with pinned interfaces, an equivalent
   sandbox and mechanical acceptance. Open-ended exploration across modules,
   unknown-cause debugging, failing-test convergence, verification, review and
   planning stay with Claude. gpt-6.1-terra: implementation, integration tests,
   boilerplate, scaffolding and simple unit tests; gpt-6.2-sol: a substantial
   well-specified unit (about 4 to 6 file-sized changes) or a terra unit that
   failed once; gpt-6.3-astra or gpt-6-luna only when the user or the plan
   asks. AGY (effort high) takes the same pieces under the same rules when
   the stage lists agy: gemini-helium where codex runs terra, gemini-4-neon
   at effort medium where it runs sol, gemini-4-carbon only on request.
   Otherwise terra-, sol-, helium- and neon-tier work goes to sonnet, and
   boilerplate and simple unit tests to haiku. SONNET (loom-software-engineer, effort medium; pass
   `effort: high` to debug or converge failing tests): pieces that need
   open-ended exploration across modules, debugging, or the initial iteration
   on failing tests, or are too large to brief in that detail. A piece between
   sonnet and opus goes to sonnet.
   OPUS (loom-senior-software-engineer, effort medium)
   implements architecture across modules, new algorithms, concurrency,
   distributed systems, security-sensitive code, bugs of unknown cause. It
   takes no visual or CSS fixes, no fixes for review findings in code sonnet,
   haiku, codex or agy wrote (those return to sonnet or haiku, whichever wrote
   the piece, and escalate only on a failed fix; code a native worker wrote
   goes to `loom-software-engineer` and never back to its lane), and no
   mainstream feature
   code. The
   orchestrator passes no `effort` to opus on a first attempt. LEAD
   (loom-lead-engineer, opus, effort medium) owns one self-contained
   sub-system whose 2-3 narrow pieces span files and share a design decision
   not yet settled: it designs it, briefs at most 3 typed subagents and
   validates their work; never a small or single-file change, one hard piece,
   pieces whose interfaces are already pinned (workers directly) or reading
   alone (`Explore`). FABLE implements only
   visual/UI design and extremely challenging algorithmic design. In a standard
   stage the GATE is the orchestrator's single `loom check` (a fix round
   re-checks with `--criterion <n>`); an integration-verify stage runs the
   gate its own signal names. Either way the orchestrator owns fixes and the
   commit. Spawn BY AGENT TYPE.
4. FAILURE MOVES THE WORK UP ONE TIER. A failure misses clear acceptance:
   a failing test, a correctness finding. A vague brief, or a worker that
   stopped on an open decision, is an orchestrator failure: complete the
   brief and respawn the same tier.
   Settle every decision one lookup would answer before choosing a tier; one
   left open is no reason to pick sonnet over haiku. A real failure moves up
   one tier with every attempt and its evidence in the new brief: haiku,
   sonnet, opus at effort medium, opus at `effort: high`. Native workers write
   first implementations only: a failing test, failed criterion or finding in
   code codex or agy wrote starts at sonnet and never returns to that lane.
   Codex terra then sol, or agy helium then neon, then Claude at the tier the
   piece needs applies only to a job that returned no usable work. Never skip a tier or rerun one on the same failure.
5. THE LADDER ENDS AT `loom-advisor` (fable, read-only), RARELY: spawn it
   only after an opus implementer failed at effort high, typically a stubborn
   bug, with every attempt. Its diagnosis goes to an opus implementer at
   `effort: high`."#;

/// BLOCK-D - the subagent context-ceiling rule, verbatim. Pinned against BOTH
/// the subagent preamble (`loom-hooks/_subagent-preamble.txt`, which
/// `subagent-start.sh` delivers to a subagent) and the emitted signal
/// prefixes (`cache.rs::append_subagent_ceiling_block`) in the SAME test,
/// because a subagent's route to it cannot rely on either alone: an untyped
/// spawn never gets the preamble, so the signal-side copy the orchestrator
/// pastes is the fallback that reaches it anyway.
pub(super) const BLOCK_D: &str = "CONTEXT CEILING - HOOK-REPORTED ONLY:
- Your ceiling is roughly 800,000 tokens, the same number your orchestrator gets - reading a handful of files never gets you close.
- The hook line beginning `SUBAGENT CEILING REACHED:` in your own tool output is the sole evidence you reached it. Never estimate, infer, or assume one.
- A turn that ends with zero files written, on a task that asked for files, counts as a FAILED unit of work even if the report reads well. If genuinely blocked, name the real blocker - the hook line above is the only thing that counts as a context blocker.";

/// Phrasing RETIRED doctrines used, across the no-verify rule (BLOCK-A), the
/// model playbook (BLOCK-B) and the subagent-waiting rule (BLOCK-C). Acceptance criteria only grep for the
/// wording a doctrine INTRODUCES, so they cannot catch a surface that still
/// carries the instruction it replaced - which is exactly how the enforcement
/// layer once landed while three guidance files still told subagents to run
/// the suite. Grep for what was retired, not only for what was added.
///
/// Each phrase is assembled with `concat!` so this file never contains one as a
/// contiguous literal. The plan's own acceptance criteria grep this very
/// directory for the retired wording and must find nothing; a checker that
/// trips over its own checklist is worse than no checker. Keep them split, and
/// keep the split out of the middle of a word so the phrase stays readable.
pub(super) const RETIRED_PHRASES: &[&str] = &[
    concat!("verify your ", "subtree"),
    concat!("verifies its ", "subtree"),
    concat!("Test as ", "you go"),
    concat!("Zero IDE ", "diagnostics"),
    concat!("haiku stays rare", " and trivial"),
    concat!("haiku (rare, trivial ", "mechanical edits)"),
    // Retired: haiku was limited to renames and config values; it takes
    // extremely simple or highly detailed pieces, and luna runs only on request.
    concat!("mechanical edits such as a rename", " or a config value"),
    concat!("take the work ", "over"),
    concat!("report back ", "within"),
    concat!("hard ceiling on any", " single check"),
    // Retired with the full-suite-at-the-gate rule: a subagent runs the tests
    // for its own code and module, with no count limit.
    concat!("AT MOST ONE ", "narrowly-scoped"),
    concat!("never a repeated or ", "looping check"),
    // BLOCK-C: superseded by `loom subagents watch`'s own deadline/state.
    concat!("a check firing is NOT", " a deadline"),
    concat!("MUST carry a liveness", " signal"),
    // Retired: CLAUDE.md is already in the subagent's context, so ordering it
    // to re-read the file spends a read on text the agent already has.
    concat!("READ CLAUDE.md ", "IMMEDIATELY"),
    // Retired with the token ceiling: the trigger is the PostToolUse hook's
    // message, not a percentage the session watches for itself.
    concat!("if context ", "exceeds 75%"),
    // Retired with the one-background-watch rule: re-arming a foreground watch
    // is a poll loop with extra steps.
    concat!("Re-arm `watch` and keep", " waiting"),
    // Retired with the ceiling raise (both main and subagent now 800,000,
    // one fraction of the shared 1M window): the old fixed 150k figure must
    // never return to doctrine text - the ceiling is model-derived, reported
    // by the hook, never a hardcoded number a session compares itself
    // against.
    concat!("150,", "000"),
    // Retired along with the differentiated-ceiling framing this doctrine
    // briefly carried: a subagent's ceiling is NOT smaller than its parent's
    // - both are 800,000, told apart only by which hook line reports them.
    // Guards against the split creeping back in.
    concat!("600,", "000"),
    // BLOCK-B point 1's old heading, retired when delegation became a cost
    // decision: the main agent now makes a small change itself, so a surface
    // still forbidding every edit contradicts the playbook.
    concat!("THE MAIN AGENT NEVER ", "IMPLEMENTS"),
    // BLOCK-F: a needed block or a wrong check now names its command
    // (`loom stage block`, `loom stage dispute-*`); "report it as a blocker"
    // named none, and a dispute no longer "ends your turn" for adjudication.
    concat!("report a needed sandbox block", " as a blocker"),
    concat!("STOP and report it as", " a blocker"),
    concat!(
        "ends your turn and sends the stage to ",
        "adjudication; loom retires"
    ),
    // Retired when a standard stage's gate moved off the orchestrator's own
    // shell: the orchestrator owns fixes and the commit, and runs the gate
    // only as `loom check`.
    concat!("Verification NEVER ", "delegates"),
    concat!("verification never ", "delegates"),
    // Retired: opus runs at effort medium by default and `high` after a failed
    // attempt; `xhigh` is no longer a subagent setting (`agents/loom-advisor.md`
    // keeps its own frontmatter line, written without backticks).
    concat!("`effort: ", "xhigh`"),
    // Retired: luna-tier work no longer falls back to haiku; terra- and
    // sol-tier work goes to sonnet when codex is unavailable.
    concat!("luna-tier work to", " haiku"),
    concat!("luna-tier work will fall back to", " haiku"),
    // Retired: `loom stage complete` verifies every criterion on the final tree, so
    // no gate is "green again" and no check re-verifies before it.
    concat!("gate green ", "again"),
    concat!("gate is green ", "AGAIN"),
    concat!("defect fixed and ", "re-verified"),
    // Retired with the fix lane: a fix for code codex wrote goes to a Claude fix
    // worker, never to the author tier.
    concat!("return to the tier that ", "wrote the piece"),
    // Retired with effort high: codex implementers run at high; xhigh is for a unit
    // the plan marks algorithmically hard.
    concat!("always at effort ", "xhigh"),
    concat!("always effort ", "xhigh"),
    concat!("twice the time at ", "xhigh"),
    concat!("CODEX (effort ", "xhigh)"),
    // Retired with `loom stage verdict`: filing a dispute no longer ends the session.
    concat!("Filing ends your ", "session"),
    concat!("Filing ends the ", "session"),
    concat!("ends this session ", "by design"),
    concat!("ends the stage session ", "by design"),
];
