//! The pinned doctrine literals `tests_doctrine.rs` checks every guidance
//! surface against, plus the phrase table its retirement-regression test
//! sweeps for. Split out purely to keep `tests_doctrine.rs` itself readable
//! and under its line budget - these are DATA the parent's `#[test]`
//! functions assert against, not test logic of their own. Transitively
//! `#[cfg(test)]`: the parent module is gated in `signals/mod.rs`.

/// BLOCK-A - the no-verify rule, verbatim. Every surface except the
/// integration-verify prefix must carry this text byte for byte.
pub(super) const BLOCK_A: &str = "VERIFICATION IS THE MAIN AGENT'S JOB - NOT YOURS:
- Compile the files YOU wrote as often as you need, and format them,
  with the project's own build and formatter commands scoped to those
  files. No linter and no formatter run over the whole project.
- Run the tests of the code YOU wrote with `loom test -- <command>`: it
  runs where the gate runs and prints what the gate reads. Never the
  whole suite (refused). On `pending`, run it again.
- Report instead: files changed, assumptions made, anything unresolved.
  The stage's gate compiles, tests, and lints; the MAIN AGENT fixes.";

/// BLOCK-B - the model playbook, verbatim.
///
/// Keep the raw literal delimiters for the doctrine contract's source extraction.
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
3. EVERYTHING BEYOND POINT 1 IS DELEGATED, one worker per independent piece,
   at the CHEAPEST tier that can do the piece. Pieces that can run at the same
   time each get a worker; two pieces share a worker only when they must run
   in order, edit one file, or one is the mechanical companion of the other.
   A spawn costs about 28,000 tokens of boot and a brief: small beside a
   stage, and never the reason to make one worker do two independent pieces in
   turn. Split a worker expected to run past about 30 minutes; keep each under
   about 400,000 tokens. Pick PER SUBAGENT by what that piece needs, never once
   for the whole stage, and
   default downward. HAIKU (loom-software-developer, effort high; pass
   `effort: medium` for mechanical edits): the default for a piece whose brief
   settles every decision — files, visibility, exact change, check command.
   Never haiku: an open decision, a bug of unknown cause, concurrency,
   security-sensitive code, a data-loss path, stateful git or server
   verification. Exploration beyond one graph lookup or one ranged read goes to
   `Explore` as Session start says, never to a main session on opus or fable.
   CODEX and AGY units are the daemon's: it starts each on the lane its unit
   names, and you never start one or pick its model, effort or number. The floor
   lanes are gpt-6.1-terra and gemini-helium, and
   gpt-6-luna for mechanical work only (an unmarked one starts on terra). No lane is first or default;
   list order means nothing.
   SONNET (loom-software-engineer, effort medium; pass
   `effort: high` to debug or converge failing tests): pieces that need
   open-ended exploration across modules, debugging, or the initial iteration
   on failing tests, or are too large to brief in that detail. A piece between
   sonnet and opus goes to sonnet.
   OPUS (loom-senior-software-engineer, effort medium)
   implements architecture across modules, new algorithms, concurrency,
   distributed systems, security-sensitive code, bugs of unknown cause. It
   takes no visual or CSS fixes, no fixes for review findings in code sonnet,
   haiku, codex or agy wrote (a fix request starts on sonnet, haiku with
   `--mechanical`; other fixes return to sonnet or haiku, whichever wrote the
   piece; escalate only on a failed fix, never to a native lane), and no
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
   stage the GATE is the gate the daemon starts when your last worker returns;
   an integration-verify stage's gate starts with the session. Either way the
   orchestrator reads the result, owns fixes and the commit. Spawn BY AGENT TYPE.
4. FAILURE MOVES THE WORK UP ONE TIER. A failure misses clear acceptance:
   a failing test, a correctness finding. A vague brief, or a worker that
   stopped on an open decision, is an orchestrator failure: complete the
   brief and respawn the same tier.
   Settle every decision one lookup would answer before choosing a tier; one
   left open is no reason to pick sonnet over haiku. A real failure moves up
   one tier with every attempt and its evidence in the new brief: haiku,
   sonnet, opus at effort medium, opus at `effort: high`.
   Never skip a tier or rerun one on the same failure.
   The daemon applies the ladder. It starts every unit on its lane, and no
   provider has a count bound by default: every ready unit starts. A unit
   whose own attempt fails its check is queued again one rung up on its own provider
   (Claude: haiku, sonnet, opus; Codex: luna, terra, sol, astra; agy:
   helium, neon, carbon), with every attempt and its evidence in the new
   brief. A first attempt moves to another licensed provider when its own has no
   room, shows the shift signal or is unavailable; a retried one waits, or goes
   to Claude if its lane is unavailable, at the equivalent rung,
   never at codex astra. A top-rung failure queues
   an opus exception; a check naming another unit's file, a lead. A fix of returned work goes to Claude.
   The daemon holds work back only on a signal of the provider itself: a
   rate-limit, quota or overload response backs that provider off, and it
   grows back with clean ends and quiet periods. A unit
   whose attempt a provider throttle ended is started again after 60 s, and
   after 120 s when a throttle ends it a second time. A quota window past
   `ceilings.shift_percent` (default 75) moves new eligible units to another
   licensed provider with headroom and stops nothing. A ceiling on a
   provider's running workers is the user's to set (`ceilings.claude_workers`,
   `ceilings.codex_workers`, `ceilings.agy_workers`; 0 is none). Loom sets no
   bound for the machine.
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
/// trips over its own checklist is worse than no checker. Split new entries
/// inside a word and keep any shorter retired phrase split as well.
pub(super) const RETIRED_PHRASES: &[&str] = &[
    concat!("verify your ", "subtree"),
    concat!("verifies its ", "subtree"),
    concat!("Test as ", "you go"),
    concat!("Zero IDE ", "diagnostics"),
    concat!("haiku stays rare", " and trivial"),
    concat!("haiku (rare, trivial ", "mechanical edits)"),
    // Retired: haiku was limited to renames and config values; it takes
    // extremely simple or highly detailed pieces.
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
    // Retired by tail-and-shape doctrine (decisions E1-E7).
    concat!("as FEW ", "subagents"),
    concat!("AS FEW ", "SUBAGENTS AS POSSIBLE"),
    concat!("STAGES ARE ", "EXPENSIVE"),
    concat!("Never run a ", "second full"),
    concat!("run `loom check` ", "once beside"),
    concat!("Ending your turn ", "gets you replaced"),
    concat!("A session that ends its turn ", "instead is replaced"),
    concat!("gpt-6.3-astra or ", "gpt-6-luna only"),
    concat!("Group small tasks ", "into one member"),
    concat!("Native workers write ", "first implementations only"),
    concat!("before the first review ", "and the one"),
    concat!("runs again only ", "what a change can affect"),
    // Retired with loom test: a worker runs its tests through the gate's own runner.
    concat!("Run the tests for the code ", "YOU wrote"),
    concat!("test their code and ", "module"),
    concat!("Test workers' code and ", "module"),
    // Stage doctrine retired after the daemon took over unit staffing and gate timing.
    concat!("≤~6 work", "er tasks"),
    concat!("Mix lanes under O", "NE ownership table"),
    concat!("After each wave o", "f workers returns"),
    concat!(
        "While other units are being written, a f",
        "inished unit may get a scoped review"
    ),
    concat!(
        "In the first round, spawn the reviewer",
        "s in the same message as the logic probe"
    ),
    concat!("A worker proves i", "ts work with its"),
    concat!("Delegate exploration t", "o `Explore` subagents"),
    concat!("Spawn only `Explo", "re`, by agent type"),
    concat!("Never spawn an i", "mplementer type"),
    concat!("Brief each o", "ne narrowly"),
    concat!("and Agent only for read-o", "nly `Explore` subagents"),
    concat!(
        "A plan states a subagent effort only in a s",
        "tage description that pins worker tiers"
    ),
    concat!("brief and res", "pawn at haiku"),
    concat!("and the wait", "ing protocol:"),
    concat!("tier its hardes", "t finding needs"),
    concat!(
        "the stage agent still runs the ga",
        "te, the review loop and the commit"
    ),
    concat!("Direct the stage agent t", "o a `loom-lead-engineer`"),
    concat!("keeps the gate, the rev", "iew loop and the commit"),
    concat!("that stays long (3600) so o", "ne background watch covers"),
    concat!("spawn a Claude-only wav", "e as foreground parallel"),
    concat!(
        "ESCALATION RULE: a failure against clea",
        "r acceptance moves the task up one tier"
    ),
    concat!("it now feeds the orche", "strator's decomposition"),
    concat!("Spawn ONE loom-software-d", "eveloper (haiku) subagent"),
    concat!("Foreground parallel `Age", "nt` calls in one message"),
    concat!("Spawn workers BY AGEN", "T TYPE: inside a stage"),
    concat!("it is read onc", "e review is clean"),
    concat!(
        "then read the gate (`loom check <stage-i",
        "d>` and `--static`), commit and complete"
    ),
    concat!("A Claude-only wave run", "s as foreground parallel"),
    concat!(
        "The orchestrator decomposes the wor",
        "k, hands each subagent full context"
    ),
    concat!(
        "Everything larger goes to the cheapest sub",
        "agent that can do it, spawned by agent type"
    ),
    concat!(
        "Route visual or CSS fixes and mainstream feature code to a cheaper tie",
        "r. Review fixes return to the Sonnet or Haiku tier that wrote the code"
    ),
    concat!(
        "Respawn a failed Opus attempt at `effor",
        "t: high` with every attempt in the brief"
    ),
    concat!(
        "It is also the coordinator of a 2-leve",
        "l hierarchy (spawned with `model: sonnet`"
    ),
    concat!("push_mod", "el_budget"),
    concat!("EmbeddedContex", "t::model_budget"),
    concat!("tests_mod", "el_budget"),
    concat!("loom/src/orchestrator/signals/tests_model_", "budget.rs"),
    concat!("write_fr", "esh_quota"),
    concat!("assert_befor", "e_assignment"),
    concat!("stage_signal_gates_b", "udget_on_fresh_cache"),
    concat!("recovery_signal_gate", "s_budget_on_fresh_cache"),
    concat!("knowledge_and_contract_sig", "nals_never_carry_the_budget"),
    concat!("agy_quota_reache", "s_the_stage_signal"),
    concat!("Contracts for the `## Mod", "el Budget` signal section"),
    concat!(
        "The gate waits until review i",
        "s clean and no one is editing"
    ),
    concat!("The gate then passe", "d on the complete tree"),
    concat!("for the stage diff, wi", "th the model and effort"),
    concat!(
        "While other units are still being writte",
        "n, a finished unit may get a scoped review"
    ),
    concat!("Start your units now; d", "o not wait for the writer."),
    concat!("Start your work now; do n", "ot wait for the writer."),
    concat!("runs the contracts o", "nce review is clean"),
    concat!("In a stage whose signal li", "sts units, the queue watch"),
    concat!("run again aft", "er each batch"),
    concat!(
        "for the large fan-out this stage was des",
        "igned for; scale agent count to the work."
    ),
    concat!("ceiling nobody reported, a", "nd a main-agent handoff"),
    concat!(
        "A signal's `## Model Budget` section shows each provider's fresh quota win",
        "dows and directs nothing."
    ),
    concat!("A stage signal's `## Model Bud", "get` section shows"),
    concat!(
        "which stays the stage's main agent's job (full comp",
        "ile/test/lint)"
    ),
    concat!("comment-only and blank ", "lines need none"),
];
