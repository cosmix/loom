use std::{path::PathBuf, sync::Arc, time::Duration};

use super::{ChatState, TextPins};
use crate::plan_server::context::PlanContext;
use crate::plan_session::bridge::{BridgeConfig, TurnPins};

pub(super) fn bridge_config(
    ctx: &PlanContext,
    state: &Arc<ChatState>,
    turn_cap: u32,
) -> BridgeConfig {
    let loom_bin = std::env::current_exe().and_then(|exe| exe.canonicalize());
    let loom_bin = loom_bin.unwrap_or_else(|error| {
        tracing::warn!("chat sessions cannot run their hooks: no loom binary path: {error}");
        PathBuf::new()
    });
    let state = Arc::clone(state);
    BridgeConfig {
        turn_cap,
        project_root: ctx.root().to_path_buf(),
        runtime: ctx.runtime().clone(),
        loom_bin,
        claude_bin: PathBuf::new(),
        // Unset or empty: the bridge refuses every start with "HOME is not set".
        home: std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default(),
        closing_message: Arc::new(move || {
            state
                .guidance
                .get()
                .map(|provider| provider.closing_message())
                .unwrap_or_default()
        }),
        delivery_timeout: Duration::from_secs(10),
        final_write_bound: Duration::from_secs(600),
        permission_deny_after: Duration::from_secs(3590),
        identity_interval: Duration::from_secs(2),
        tick: Duration::from_millis(200),
        fetch_policy: crate::plan_server::web_fetch::policy(ctx),
        closing_write_on_recovery: !ctx.is_hosted(),
        standing_host_grants: !ctx.is_hosted(),
    }
}

/// Turn diffs need plan 3's text store; without it turns carry no changed files.
pub(super) fn turn_pins(ctx: &Arc<PlanContext>) -> Option<Arc<dyn TurnPins>> {
    let store = ctx.services().text_store()?;
    let pins = &ctx.services().chat_state().text_pins;
    Some(pins.get_or_init(|| Arc::new(TextPins::new(store, Arc::downgrade(ctx)))))
}
