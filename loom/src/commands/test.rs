//! `loom test`: run one command as a confined test job in a stage worktree. Body from stage `worker-tests`.

/// Entry of `loom test`; the body arrives with stage `worker-tests`.
pub fn run(_timeout_secs: Option<u64>, _command: &[String]) -> anyhow::Result<()> {
    todo!("replaced by stage worker-tests")
}
