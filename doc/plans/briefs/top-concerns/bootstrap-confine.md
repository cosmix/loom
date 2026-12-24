# bootstrap-confine: run knowledge bootstrap under the capsule

Read `common.md` beside this file first. `operator-capsule` has finished: `prepare_operator_capsule` and `run_foreground_isolated` exist, with the signatures in `operator-capsule.md`.

**Owns:** `loom/src/commands/knowledge/bootstrap/mod.rs`, `loom/src/commands/knowledge/bootstrap/confine.rs` (new), `loom/src/commands/knowledge/bootstrap/prompt.rs`, `loom/src/commands/knowledge/bootstrap/tests.rs`.

**Why this is above the floor.** The capsule denies writes to `.loom/`, where the completion marker lives today, so the session's completion protocol moves with it.

1. In `launch()`, find the `claude` binary first, so its "not found" message stays unwrapped (the capsule preparation looks it up too). Then prepare the capsule before the brief is written, so a refusal leaves nothing behind. Wrap its error: `bootstrap runs Claude only under a loom capsule; this host cannot supply one; nothing was started (--structural-only runs without a model)`. There is no unconfined fallback.
2. The marker moves to `<scratch_dir>/bootstrap.done`, which the capsule lets the session write. The brief stays where it is: it is only read. Rewrite `completion_instruction`, which says the marker is inside `.loom/work/`, and add one line to the prompt naming the paths the session cannot write.
3. Put `capsule.args` first in the argument list, then today's arguments, and start through `run_foreground_isolated` with `capsule.env`.
4. After the session, on every path, remove the capsule file with `cleanup_session_settings` and the scratch directory. The receipt is still written only when the marker exists: read the outcome before removing anything.
5. `--dry-run` prepares the same capsule, keeps the files and prints `brief:`, `capsule:` and the shell-quoted command with `env -i` and its variables. Print the names of variables whose value could be a secret, never the value.
6. `--structural-only` and the "knowledge is current" path never reach any of this.

`loom knowledge update` inside the session writes directly and is allowed: a knowledge session has write access to the knowledge directory. The source-graph cache falls back to memory, and `finalize` saves it afterwards.

Bootstrap must run for someone who has only an API key: `prepare_operator_capsule` supplies it, and nothing here may drop it.

**Tests.** The arguments start with `--settings`; the marker is under the scratch directory and the prompt names that path; a failed preparation leaves no brief and starts nothing; the dry run prints no value of a planted `GITHUB_TOKEN`; cleanup runs when the session ends without its marker.

The integration tests with a fake `claude` belong to `bootstrap-fixtures`, which runs after you: they fail until then.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib commands::knowledge::bootstrap::` passes.
