use crate::plan_server::{
    context::{BindInfo, PlanContext},
    context_hosted::Hosted,
    hosted::{config::HostedConfig, identity::IdentityGate},
    prereq::ReadOnly,
    records::{schema, Records},
    tests::support::project,
};
use crate::plan_session::{
    bridge::{
        host::{LaunchSpec, SessionHost, Spawned},
        Bridge, BridgeConfig, LaunchGuidance, StartRequest,
    },
    kind::SessionKind,
    model::SessionState,
    spool::append_event,
};
use crate::{
    planning::runtime::{create_runtime_dir, runtime_paths_under, RuntimePaths},
    process::{IdentityStatus, ProcessIdentity},
};
use anyhow::Result;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

use super::{records::*, worker::now};
use crate::plan_server::hosted::identity::PersonId;

pub(crate) fn seed(store: &Records, session: &str, by: &PersonId) -> Result<MessageRow> {
    store.write(|tx| {
        let id = insert_chat(
            tx,
            &NewChat {
                id: "room".into(),
                feature: "alpha".into(),
                plan: None,
                name: "test".into(),
                offer: None,
                started_by: by.clone(),
                started_at: now(),
                start_client_id: None,
            },
        )?;
        set_chat_session(tx, &id, Some(session))?;
        insert_message(
            tx,
            &NewMessage {
                chat: id,
                feature: "alpha".into(),
                author: by.clone(),
                client_id: "one".into(),
                text: "pending".into(),
                attachments_json: "[]".into(),
                to_claude: true,
                mentions_json: "[]".into(),
                note: None,
                state: MessageState::Queued,
                at: now(),
            },
        )
    })
}

#[derive(Default)]
pub(crate) struct Host(pub Mutex<Vec<String>>, AtomicUsize);

impl Host {
    pub(super) fn interrupts(&self) -> usize {
        self.1.load(Ordering::SeqCst)
    }
}

impl SessionHost for Host {
    fn spawn(&self, _: &LaunchSpec) -> Result<Spawned> {
        Ok(Spawned {
            identity: ProcessIdentity {
                pid: 3_800_000,
                start_time: Some(1),
            },
        })
    }
    fn deliver(&self, _: &str, _: &str, text: &str) -> Result<()> {
        self.0.lock().unwrap().push(text.into());
        Ok(())
    }
    fn interrupt(&self, _: &str, _: &str) -> Result<()> {
        self.1.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn teardown(&self, _: &str) -> Result<()> {
        Ok(())
    }
    fn identity(&self, _: ProcessIdentity) -> IdentityStatus {
        IdentityStatus::VerifiedAlive
    }
}

type Fixture = (tempfile::TempDir, Arc<PlanContext>, Arc<Bridge>, Arc<Host>);

pub(crate) fn fixture() -> Result<Fixture> {
    let tmp = project();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("doc/product/alpha"))?;
    std::fs::write(root.join("doc/product/alpha/index.md"), "# Alpha\n")?;
    let runtime = runtime_paths_under(&root.join("runtime"), root)?;
    create_runtime_dir(&runtime)?;
    let config = HostedConfig::for_tests(root.to_owned());
    let ctx = PlanContext::unloaded(
        root.into(),
        runtime.clone(),
        BindInfo::hosted(config.listen, &config),
        Default::default(),
    )?;
    ctx.load_project(ReadOnly::from_problems(Vec::new()))?;
    let records = Records::open(&runtime.dir, &schema::all_parts())?;
    assert!(ctx
        .hosted
        .set(Hosted {
            gate: IdentityGate::new(&config, None),
            config: Arc::new(config),
            records: Arc::new(records),
            leases: Default::default()
        })
        .is_ok());
    let host = Arc::new(Host::default());
    let bridge = Bridge::new(bridge_config(&ctx, runtime), host.clone(), None);
    bridge.enable_rooms(1);
    bridge.recover();
    Ok((tmp, Arc::new(ctx), bridge, host))
}

fn bridge_config(ctx: &PlanContext, runtime: RuntimePaths) -> BridgeConfig {
    let root = ctx.root();
    let timeout = Duration::from_secs(5);
    BridgeConfig {
        runtime,
        project_root: root.into(),
        home: root.into(),
        loom_bin: "loom".into(),
        claude_bin: "claude".into(),
        closing_message: Arc::new(String::new),
        delivery_timeout: timeout,
        final_write_bound: timeout,
        permission_deny_after: timeout,
        identity_interval: timeout,
        tick: Duration::from_millis(10),
        fetch_policy: Default::default(),
        closing_write_on_recovery: !ctx.is_hosted(),
        standing_host_grants: !ctx.is_hosted(),
    }
}

pub(crate) fn until(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for bridge");
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(crate) struct Driver(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
impl Driver {
    pub(crate) fn run(bridge: &Arc<Bridge>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        Self(stop.clone(), Some(bridge.run(stop)))
    }
}
impl Drop for Driver {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
        self.1.take().unwrap().join().unwrap();
    }
}

pub(crate) fn idle(ctx: &PlanContext, bridge: &Arc<Bridge>) -> Result<String> {
    let session = bridge.start_session(StartRequest {
        kind: SessionKind::Authoring,
        opening_origin: None,
        offer: None,
        plan: None,
        feature: Some("alpha".into()),
        extra_env: vec![],
        guidance: Box::new(|d| {
            Ok(LaunchGuidance {
                brief_path: d.brief(),
                plugin_dir: d.plugin(),
                display_name: "test".into(),
                opening_message: "/loom:test doc/plans/demo.md".into(),
                opening_on_argv: true,
                model: "test".into(),
                effort: "medium".into(),
            })
        }),
    })?;
    let dir = ctx.runtime().sessions.join(&session);
    let transcript = ctx.root().join("transcript.jsonl");
    std::fs::write(&transcript, "")?;
    let _driver = Driver::run(bridge);
    append_event(
        &dir,
        "SessionStart",
        &serde_json::json!({"source":"startup","session_id":session,
        "transcript_path":transcript,"hook_event_name":"SessionStart"}),
    )?;
    until(|| {
        bridge
            .sessions()
            .iter()
            .any(|(s, _, state)| s == &session && *state == SessionState::Idle)
    });
    Ok(session)
}
