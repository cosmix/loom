# Brief: help-exempt

Worker for stage `doctrine`. Tier: `loom-software-developer` (haiku). Decision D11 of
`doc/plans/briefs/stage-throughput/common.md`. This brief settles every decision; do not choose anything it does not name.

## Goal

The relay guard refuses `loom check --help 2>&1 | head -30` because `loom check` is classified as a relaying command and
the pipe filters its output. A help call prints no relay line, so it must pass. `relay_guard::kind::invocation` returns
`None` when the arguments contain `--help` or `-h` and no argument before it starts with `-`.

The second exemption, D11 extended: `loom check <stage-id> --static` (added by the `early-gates` stage) reads the worktree locally,
sends no host job and prints no relay line, so `invocation` also returns `None` for a `check` call whose arguments contain
`--static`. `loom check s1 --static 2>&1 | tail -20` already passes the guard (a closing `tail -N` is allowed); `| head`, `| rg`
and `> log` after it are refused today and must pass. No other PreToolUse guard classifies `loom check`: the gate-once guard
(`loom/src/hooks/guard/verify/subagent_verify/mod.rs`) matches test-runner commands through `check_command` and never sees the
`loom` binary, and the poll guard counts only read-only commands.

## Files owned (write)

- `loom/src/hooks/guard/relay/relay_guard/kind.rs`
- `loom/src/hooks/guard/relay/relay_guard/mod.rs` (one added line, step 3, beside the contract session's own `mod` line)
- `loom/src/hooks/guard/relay/relay_guard/help_tests.rs` (new)

## Files read-only

- `loom/src/hooks/guard/relay/relay_guard/tests.rs`, `mod.rs` except the one line, `stdout.rs`, `marker.rs`
- `loom/src/hooks/guard/relay/relay_guard/help_exempt_contract_tests.rs`: frozen contract file, written before you start (the
  contract session also adds its plain `mod` line to `mod.rs`). Never edit it. It must pass after your change.
- `loom/src/parser/shell_lex/command.rs` (`Command::args`, `Word::value`)
- `loom-hooks/_relay_kinds.sh`: it needs no change. It lists the kinds a command may relay for the PostToolUse helper, a help call
  or a `--static` check leaves neither a relay line nor a ticket (the hook exits at its fast path), and
  `loom-hooks/tests/loom-relay-kinds.sh` already expects `memory` for `loom memory note --help` and `check` for `loom check s1`.

## Steps

1. Run `loom map --outline loom/src/hooks/guard/relay/relay_guard/kind.rs` and confirm `invocation` is the first function
   (about lines 6 to 36) and `guards_stdout` follows it.
2. In `kind.rs` change the import, the head of `invocation` and its `check` arm, and add `is_help_request` directly below `invocation`.
   Signature of `invocation` does not change.

   Import line, current: `use crate::parser::shell_lex::Command;` replacement: `use crate::parser::shell_lex::{Command, Word};`

   Head of `invocation`, current:

   ```rust
       if !command.invokes("loom") {
           return None;
       }
   ```

   Replacement:

   ```rust
       if !command.invokes("loom") || is_help_request(command.args()) {
           return None;
       }
   ```

   In the `match (arg(0), arg(1))` of `invocation`, directly above the existing arm `("check", _) => "check",` add:

   ```rust
           // `loom check <stage-id> --static` reads the tree locally and writes no relay request.
           ("check", _) if command.has_arg("--static") => return None,
   ```

   (`has_arg` is the `Command` method the `("stage", "merge")` arm already calls.)

   New function, after the closing brace of `invocation`:

   ```rust
   /// A call that asks for help relays nothing: `--help` or `-h` with no option word before it.
   /// A flag first (`loom stage commit s1 -m -h`) makes the `-h` a value, so that call still relays.
   fn is_help_request(args: &[Word]) -> bool {
       args.iter()
           .position(|word| matches!(word.value.as_str(), "--help" | "-h"))
           .is_some_and(|at| args[..at].iter().all(|word| !word.value.starts_with('-')))
   }
   ```

   Check: `cargo build --manifest-path loom/Cargo.toml` compiles. `kind.rs` stays under 70 lines.
3. In `mod.rs`, after the existing `#[cfg(test)] mod tests;` pair, add:

   ```rust
   #[cfg(test)]
   mod help_tests;
   ```

4. Create `help_tests.rs` with exactly these tests. Helpers, copied from `tests.rs` (they are private there):

   ```rust
   use serde_json::{json, Value};

   use super::*;

   fn payload(command: &str) -> Value {
       json!({"tool_name": "Bash", "tool_input": {"command": command}})
   }

   fn evaluate(command: &str) -> Verdict {
       check(&Context::for_test(&[], payload(command))).unwrap()
   }
   ```

   | Test | Setup | Assertion | The wrong implementation it fails on |
   | --- | --- | --- | --- |
   | `help_calls_are_allowed` | for each of `loom check --help 2>&1 \| head -30`, `loom check -h`, `loom stage commit --help \| head -3`, `loom stage block --help > out`, `loom memory note --help \| rg x`, `loom subagents start --help \| head`, `loom stage commit s1 --help \| head` | `evaluate(command) == Verdict::Allow` | the current code, which classifies every `loom check` and `loom stage commit` word as relaying |
   | `a_flag_before_help_keeps_the_call_relaying` | for each of `loom stage commit s1 -m -h > log`, `loom stage commit s1 -m x --help > log`, `loom check s1 --criterion 1 -h \| head` | the verdict is `Verdict::Block(block)` with `block.rule == "relay-stdout"` | an exemption that fires whenever `-h` or `--help` appears anywhere |
   | `a_call_without_help_still_relays` | `loom check s1 > log`, `loom stage commit s1 \| head -3` | `Verdict::Block` with rule `relay-stdout` | an exemption that allows every `loom` call |
   | `static_checks_are_allowed` | for each of `loom check s1 --static 2>&1 \| head -30`, `loom check s1 --static > log`, `loom check s1 --static \| rg gap`, `loom check s1 --static` | `evaluate(command) == Verdict::Allow` | the current code, which classifies every `loom check` as relaying |
   | `a_check_without_static_still_relays` | for each of `loom check s1 --criterion 1 > log`, `loom check s1 2>&1 \| head -30` | `Verdict::Block` with rule `relay-stdout` | an exemption that allows every `loom check` |
   | `static_exempts_only_check` | `loom stage commit s1 -m x --static > log` | `Verdict::Block` with rule `relay-stdout` | an exemption keyed on the flag alone |

   Expected result: `cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::relay::relay_guard` passes: the existing tests in
   `tests.rs` (their commands carry no `--help`, `-h` or `--static`), the six new ones and the frozen contract file, which holds
   `a_piped_help_call_is_allowed`, `a_flag_before_help_keeps_the_call_relaying` and `a_piped_static_check_is_allowed`
   (`doc/plans/briefs/stage-throughput/doctrine/contract-surface.md`).

## Traps

- `--static` is matched as a whole argument (`Command::has_arg`), so `--static-x` and a quoted prose mention do not exempt.
- `loom stage block s1 -h` is exempt by the D11 rule even when `-h` was meant as message text. Do not add a special case.
- A word before `--help` that starts with `-` is any option, including `-m` and `--criterion`. The check reads the words before the
  first help flag only; a later flag does not matter.
- `Word::value` holds the unquoted text. A quoted `"-h"` after a positional word is therefore exempt too; leave it.
- Do not touch `guards_stdout`, `mod.rs::check` or the shell hooks.
- Run `cargo fmt --manifest-path loom/Cargo.toml` over your files. No other test suite runs in this brief.

## Done

`cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::relay` passes, and `rg -n 'is_help_request' loom/src` shows the
definition and its one call, and `rg -n -- '--static' loom/src/hooks/guard/relay/relay_guard/kind.rs` shows the one `check` arm.
