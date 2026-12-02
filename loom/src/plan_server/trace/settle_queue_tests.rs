//! Tests for the settle queue's install.

use super::settle_queue::install;
use crate::plan_server::context::PlanContext;

#[test]
fn a_refused_install_registers_no_shutdown_hook() {
    let temp = tempfile::tempdir().unwrap();
    let ctx = PlanContext::for_test(temp.path());
    install(&ctx);
    install(&ctx);
    let waiting = ctx.drain_hooks();
    assert_eq!(waiting.matches("settle commits").count(), 1, "{waiting}");
}
