# hook-engine / C1c: worktree-isolation

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

The shell guard `worktree-isolation.sh` runs inside the binary as `loom hook run worktree-isolation`, with the rules, messages, exit codes and block-ledger rows it has today. The shell script stays until a later worker deletes it; `_worktree_policy.sh` and `worktree-policy.json` stay for `worktree-file-guard.sh`. Read them all as the specification. Do not run the shell corpus under `loom-hooks/tests`; port its cases as Rust unit tests. The containment rules (where each command runs, path resolution, path classes) were written by unit C0 and are already on disk; you call them.

## Files owned

All under `loom/src/hooks/guard/isolation/`. A module with children is a directory with `mod.rs`.

- `mod.rs` (the registry file the foundation worker left with an empty `GUARDS` slice): add `pub(crate) mod worktree_isolation;` and one `Guard` row.
- Create `worktree_isolation/**`.
- Never edit any file directly under `loom/src/hooks/guard/`, `loom/src/hooks/guard/paths/`, `loom-hooks/`, or another group.

## Read only

Finished by the foundation worker (S1) and by unit C0, pinned. Ignore compile errors in files you do not own: other units write them at the same time.

```text
crate::hooks::guard::registry::{Guard, OnBadPayload}   Guard { name, check, on_bad_payload, requires_env }
crate::hooks::guard::verdict::{Block, Verdict, Unparsed, GuardFn}
  Block::new(rule, msg), .with_subject(s); Verdict::{Allow, Warn(String), Block(Block)}
crate::hooks::guard::context::Context
  var(name) -> Option<String>, tool_name(), command() -> Option<&str>, cwd() -> Option<&str>,
  process_dir() -> Option<&Path>, parse() -> Result<&Parsed, Unparsed>
  tests: Context::for_test(env: &[(&str, &str)], payload: Value), with_live_session(bool), with_process_dir(path)
crate::parser::shell_lex::{Parsed, Command, Redirect, Word}
  Parsed { commands, literal_dollar }; Command { words, redirects, terminator, depth, heredocs, groups }
  Redirect { op, fd: Option<u32>, target: Option<Word>, glued }; Word { raw, value, quoted, expands, substitutions }
  Command::{effective, program, invokes, args}, Word::is_plain, Parsed::has_plain_word(pred)
crate::hooks::guard::paths::containment                         (unit C0)
  enum PathClass { State, Sibling, Worktree, Scratch, Outside }
  fn current_worktree(ctx: &Context) -> Option<PathBuf>       decided on ctx.process_dir(), never the payload cwd
  fn track(ctx: &Context, parsed: &Parsed) -> Tracked
  struct Tracked { pub dirs: Vec<Option<PathBuf>>, pub scratch_expand: bool }; Tracked::dir(&self, command: usize) -> Option<&Path>
  struct Resolver<'a>; Resolver::new(ctx: &'a Context, scratch_expand: bool) -> Resolver<'a>
    .normalize_path(&self, base: &Path, path: &str) -> Option<PathBuf>
    .normalize_word(&self, base: &Path, word: &str) -> Option<PathBuf>
    .path_class(&self, abs: &Path) -> PathClass
    .path_in_main_checkout(&self, abs: &Path) -> bool
```

`Tracked::dir(i)` is the directory `parsed.commands[i]` runs in, and the same directory resolves that command's redirect targets. The entry prints `[<name>/<rule>]` then `message` verbatim: a message that continues line 1 starts with a space, one that starts a second line starts with `\n`. It writes the block-ledger row for every `Block`. `OnBadPayload::Block` is the value for your row. `loom/src/hooks/guard/git/git_add.rs` shows the shape of a guard and its tests.

## Start from

- `loom-hooks/worktree-isolation.sh` (401 lines): activity gate (lines 42-65), the four block messages (69-155), the four checks (156-325), dispatch (383-398). `loom-hooks/_worktree_policy.sh` (205): `loom_worktree_policy_records` (the validation), `loom_load_worktree_policy`, `loom_worktree_policy_patterns_valid`, `_loom_git_value_option`, `_loom_git_target_ok`, `_loom_git_global_overrides`, `_loom_git_segment_retargets`, `loom_policy_git_tokens`. Not ported: `loom_policy_git_fallback` (the regex fallback) and `loom_policy_shared_write_allowed` (only `worktree-file-guard.sh`, which stays shell, calls it). `loom-hooks/worktree-policy.json` (19 lines).
- Cases to port: `loom-hooks/tests/worktree-isolation-git-target.sh`, `-main-checkout.sh`, `-quoted-payload.sh`, `-traversal-resolve.sh`, the guard rows of `worktree-guards-inherited-env.sh` and `worktree-shared-policy.sh`, `loom/tests/hook_main_checkout_contracts.rs`, `loom/tests/hook_false_positive_contracts.rs` (the worktree-isolation cases). These are read only; another worker retargets them.

## Steps

1. **`worktree_isolation/policy.rs`**: `include_str!("../../../../../../loom-hooks/worktree-policy.json")` (six `..` reach the repository root from this directory; the file stays where it is and the shell guards read it too, so embed it, never copy it). `Policy::parse(text: &str) -> Result<Policy, PolicyError>` validates as `loom_worktree_policy_records` does (the four patterns are non-empty text without tab, CR or LF and compile as regexes; `git_options` is a non-empty array of `{flag: ^[-A-Za-z]+$, token: exact|equals-or-exact, fallback: value|equals-or-value}`; `git_env` entries match `^[A-Z_]+$`; `opaque_commands` entries match `^[a-z]+$`; `shared_state` keys match `^[A-Za-z0-9_-]+$` with `live_write` of `allow` or `deny`; `defaults.live_write` is `allow` or `deny`). Keep only the fields the guard reads (`parent_pair`, `parent_component`, `worktree_marker` as compiled `regex::Regex`, `git_options`, `git_env`, `opaque_commands`); the rest is validated and dropped. `PolicyError` has a hand-written `Display` and `Error`. Load once per call.
2. **`worktree_isolation/mod.rs`** `pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed>`. Only a Bash call with a non-empty command is judged. Active only when `containment::current_worktree(ctx)` returns a root; location decides, never `LOOM_STAGE_ID`. The stage is the root's final component. Then load the policy: a failure is `Block::new("policy-load", " LOOM: BLOCKED - shared worktree policy is missing or malformed")` (the invalid-pattern failure uses the shell's own text, `shared worktree policy contains an invalid pattern`); the subject is the command and the tool is `Bash`, which `Block` defaults give. Then `ctx.parse()?`, `containment::track`, a `Resolver`, and the four checks in order: a block from any check wins over a traversal warning, which is returned as `Verdict::Warn` when only warnings exist.
3. **`git_override.rs`** (rule `git-override`): `loom_policy_git_tokens` over `Command`. For each command with `program() == Some("git")`, scan `Command::args()` up to the first word that does not start with `-` and is no option's value. A policy flag with exact token mode (`-C`) takes the next word; with `equals-or-exact` (`--work-tree`, `--git-dir`) it takes `flag=value` or the next word; `-c`, `--namespace`, `--config-env`, `--attr-source` and `--super-prefix` skip their value. A policy flag without a value blocks. `-C` values resolve in order, each against the previous one starting at `tracked.dir(i)`; the other policy values resolve against the final `-C` result; every result must be class `Worktree` or `Scratch`, else block; an unknown directory, a failed `normalize_word` or no override at all follows `_loom_git_segment_retargets` (no override is not a retarget). Then: any plain word equal to `NAME=...` for a `git_env` name (`Parsed::has_plain_word`) blocks, and a command that `invokes` an `opaque_commands` entry (`eval`) blocks.
4. **`traversal.rs`** (rule `path-traversal`): `check_path_traversal_resolved` with `traversal_kind` and `traversal_path_part` over every word and redirect target of every command, with the glob guard `[*?\[{\\][^/]*/(.*/)?\.\.(/|$)`. A relative pair candidate whose directory is unknown goes to the warning list; a widened one that cannot resolve stays allowed. The warning text is the shell's `print_traversal_warning` string without its `LOOM_HOOK_WARN: ` prefix (the entry adds it).
5. **`cross_worktree.rs`** (rule `cross-worktree`) as `check_cross_worktree_tokens`, with the own-worktree pattern built from the policy's `worktree_marker` and the stage; **`main_checkout.rs`** (rule `main-checkout`) as `check_main_checkout_tokens`, normalising with base `/` and calling `Resolver::path_in_main_checkout`. Both scan the same token set as the shell's loops over `LOOM_TOKENS`: every word of every command at every depth (assignment words and heredoc delimiter words included) and every redirect target; heredoc bodies are not tokens.
6. **`messages.rs`**: the four block texts byte for byte from the shell's print functions (lines 69-155) as they stand after the removals stage. The shell's heredocs open with a blank line (not `print_main_checkout_block`): drop it so line 1 is the tag. A message that continues the tag line starts with a space (` LOOM: BLOCKED - ...`).
7. **Register** in `isolation/mod.rs`: `pub(crate) mod worktree_isolation;`, `use` of `Guard` and `OnBadPayload`, and in `GUARDS` the row `Guard { name: "worktree-isolation", check: worktree_isolation::check, on_bad_payload: OnBadPayload::Block, requires_env: &[] }`.
8. **Tests** beside the code in `tests.rs` per file: one per blocking rule and per case the shell tests allow, plus the policy cases (`Policy::parse` of a malformed and of a drifted text; the embedded file parses). A test that needs a git repository fixture is compiled, not run. Each file at most 360 lines, each function at most 45.

## Traps

- worktree-isolation inherits `LOOM_*` from the session: never read `LOOM_STAGE_ID` to decide activity. Activity follows the hook process's directory (`current_worktree` reads `ctx.process_dir()`), so a test of an active guard sets `with_process_dir` inside a `.worktrees/<id>` tree; the payload cwd only starts the per-command tracking.
- The regex fallback for an unterminated quote is not ported: `ctx.parse()?` returns `Unparsed` and the entry blocks.
- A whitespace-bearing word (quoted prose) is one token: `Word::is_plain` false. Cross-worktree counts it only when it starts with the marker; the main-checkout check counts it only when it starts with `/`, cut at the first whitespace.
- Mistake on file: a guard that judged relative paths against the hook's own directory blocked `cd web/src && sed ../../doc/x.md`; keep the directory per command through `Tracked::dir`.
- Every `LOOM_*` read goes through `ctx.var`, never `std::env`.
- A missing `tool_name` is `bad-payload` in the entry, not in the guard.

## Done when

The guard is reachable through `loom hook run worktree-isolation`, and every rule above has a unit test that fails when the rule is removed.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::isolation
```
