use std::path::Path;

use crate::hooks::guard::verdict::Block;

pub(super) fn git_override() -> Block {
    Block::new(
        "git-override",
        r#" LOOM: BLOCKED - Git directory override detected
============================================================

You tried to: Retarget git at another directory (-C / --work-tree /
--git-dir / GIT_DIR= / GIT_WORK_TREE=) or reach git via eval

This is FORBIDDEN in loom worktrees because:
  - Each worktree has its own isolated git state
  - Cross-worktree git operations corrupt state
  - eval hides the real command from isolation checks

Instead, you should:
  - For eval: run the command directly, or loop in plain shell without eval
  - For -C: run git from inside this worktree, or point -C at a scratch repo
    under $LOOM_SCRATCH_DIR, written as "$LOOM_SCRATCH_DIR/<repo>" or as
    the literal path
  - Stay confined to your assigned worktree

Git commands should operate on the current directory.
============================================================

"#,
    )
}

pub(super) fn path_traversal(target: &str) -> Block {
    Block::new(
        "path-traversal",
        format!(
            r#" LOOM: BLOCKED - Path traversal detected
============================================================

You tried to: Reach {target}, outside this worktree

This is FORBIDDEN in loom worktrees because:
  - You are CONFINED to this worktree
  - Accessing parent directories breaks isolation
  - Other worktrees/stages may be affected

Instead, you should:
  - Use relative paths WITHIN this worktree
  - All files you need are in the worktree
  - Context is in your signal file (.loom/work/signals/)

Stay within your worktree boundaries.
============================================================

"#
        ),
    )
}

pub(super) fn cross_worktree(stage: &str) -> Block {
    Block::new(
        "cross-worktree",
        format!(
            r#" LOOM: BLOCKED - Cross-worktree access detected
============================================================

You tried to: Access .worktrees/ directory (another stage's worktree)

This is FORBIDDEN because:
  - Each stage has its own isolated worktree
  - Accessing other stages' worktrees breaks isolation
  - You may corrupt another stage's work

Instead, you should:
  - Stay in YOUR worktree: .worktrees/{stage}/
  - Your files and context are all here
  - Communicate via .loom/work/ (shared state symlink)

You can only access your own worktree.
============================================================

"#
        ),
    )
}

pub(super) fn main_checkout(target: &Path) -> Block {
    Block::new(
        "main-checkout",
        format!(
            r#" LOOM: BLOCKED - Main checkout access detected
============================================================

You tried to reach {} in the main checkout.
Use your assigned worktree. It holds the same files at your stage's own revision.
Loom's shared state under .loom/work/ stays readable.
============================================================
"#,
            target.display()
        ),
    )
}

pub(super) fn traversal_warning(tokens: &[&str]) -> String {
    let list = tokens.join(", ");
    format!(
        "worktree-isolation cannot tell which directory runs {list} (a subshell, pipe, sh -c or a cd that may fail comes first), so its traversal was not checked. Use an absolute path inside your worktree instead."
    )
}
