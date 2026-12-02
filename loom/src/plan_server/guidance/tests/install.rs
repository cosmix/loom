//! Chat and the session brief route share one planning guidance provider.

use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use super::{brief_response, project_files, HomeGuard};
use crate::plan_server::chat::install_with;
use crate::plan_server::context::PlanContext;
use crate::plan_server::guidance::{provider, PlanGuidance, SessionBriefView};
use crate::plan_session::bridge::host::{LaunchSpec, SessionHost, Spawned};
use crate::plan_session::kind::SessionDir;
use crate::planning::runtime::create_runtime_dir;
use crate::process::{IdentityStatus, ProcessIdentity};

/// Starts nothing: this test renders guidance and never launches a session.
struct IdleHost;

impl SessionHost for IdleHost {
    fn spawn(&self, _spec: &LaunchSpec) -> anyhow::Result<Spawned> {
        anyhow::bail!("this test starts no sessions")
    }

    fn deliver(&self, _socket: &str, _target: &str, _text: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn interrupt(&self, _socket: &str, _target: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn teardown(&self, _socket: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn identity(&self, _identity: ProcessIdentity) -> IdentityStatus {
        IdentityStatus::Dead
    }
}

/// Install chat over `IdleHost` and wait for recovery.
fn chat_installed(temp: &tempfile::TempDir) -> (Arc<PlanContext>, Arc<PlanGuidance>) {
    let root = temp.path().join("project");
    project_files(&root);
    let ctx = PlanContext::for_test(&root);
    create_runtime_dir(ctx.runtime()).unwrap();
    let home = temp.path().join("claude-home");
    let provider = provider(&ctx);
    install_with(&ctx, Arc::new(IdleHost), provider.clone(), move |config| {
        config.home = home;
        config.tick = Duration::from_millis(20);
    });
    let bridge = ctx.services().bridge().unwrap();
    let (tx, rx) = mpsc::channel();
    bridge.on_recovered(Box::new(move |_| tx.send(()).unwrap_or_default()));
    rx.recv_timeout(Duration::from_secs(5)).expect("recovery");
    (ctx, provider)
}

fn session_dir(temp: &tempfile::TempDir, name: &str) -> SessionDir {
    let path = temp.path().join(name);
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    SessionDir::new(path)
}

#[test]
#[serial_test::serial]
fn provider_is_the_one_chat_and_the_brief_route_share() {
    let temp = tempfile::tempdir().unwrap();
    let _home = HomeGuard::set(&temp.path().join("home"));
    let (ctx, provider) = chat_installed(&temp);
    let route_provider = ctx.services().guidance().unwrap();
    let chat_provider = ctx.services().chat_state().guidance.get().unwrap();
    assert_eq!(Arc::as_ptr(&provider), Arc::as_ptr(&route_provider));
    assert_eq!(
        Arc::as_ptr(&provider).cast::<()>(),
        Arc::as_ptr(&chat_provider).cast::<()>()
    );

    let session = session_dir(&temp, "after-install");
    let offer = Some("refine:plans/demo/index.md");
    let guidance = chat_provider
        .authoring(&ctx, &session, offer, None, None)
        .unwrap();
    let brief = fs::read_to_string(&guidance.brief_path).unwrap();
    assert!(brief.contains("## Starting point"), "{brief}");
    let response = brief_response(&ctx, "after-install");
    assert_eq!(
        response.status,
        200,
        "{}",
        String::from_utf8_lossy(&response.body)
    );
    let view: SessionBriefView = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(view.brief, brief);
    assert_eq!(view.model, guidance.model);
}
