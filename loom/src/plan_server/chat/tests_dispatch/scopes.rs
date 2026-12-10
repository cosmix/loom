//! Scope setup runs after guidance, keeps a team scope the guidance wrote, and a failed write
//! refuses the whole start.

use crate::fs::docs_root::DocsRoot;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::super::guidance::GuidanceProvider;
use super::super::lock;
use super::super::tests::{browser, wait_for};
use super::kickoff::offer;
use super::ok_result;
use super::recording::RecordingGuidance;
use super::sessions::room_session;
use super::team::team_fixture;
use crate::plan_server::context::PlanContext;
use crate::plan_session::bridge::LaunchGuidance;
use crate::plan_session::kind::SessionDir;
use crate::plan_session::model::SessionState;
use crate::plan_session::scope::{self, SessionScope};

struct ScopeObstacle(RecordingGuidance);

impl GuidanceProvider for ScopeObstacle {
    fn authoring(
        &self,
        ctx: &PlanContext,
        dir: &SessionDir,
        offer: Option<&str>,
        first_message: Option<&str>,
        feature: Option<&str>,
    ) -> anyhow::Result<LaunchGuidance> {
        let guidance = self.0.authoring(ctx, dir, offer, first_message, feature)?;
        std::fs::create_dir(dir.scope())?;
        Ok(guidance)
    }

    fn closing_message(&self) -> String {
        self.0.closing_message()
    }
}

#[test]
fn a_scope_write_failure_refuses_kickoff_and_team_starts() {
    for id in ["kickoff", "draft-all-sections"] {
        let f = team_fixture();
        let tab = f.connect(&browser());
        f.ctx
            .services()
            .chat_state()
            .guidance
            .replace(Arc::new(ScopeObstacle(RecordingGuidance::default())));

        // A team run belongs to a feature, so it launches as a room's session.
        let error = if id == "kickoff" {
            let result = f.command(&tab, offer(id, None));
            assert_eq!(result["ok"], false);
            result["error"].as_str().unwrap().to_owned()
        } else {
            room_session(&f, Some(id)).unwrap_err()
        };

        assert!(error.contains("scope.json"), "{error}");
        assert!(f.bridge.chat_session_id().is_none());
        assert!(f.ctx.authoring().holder().is_none());
        let state = f.ctx.services().chat_state();
        assert!(lock(&state.team).is_none());
    }
}

/// A provider that writes the team scope its opening was rendered with, as the guidance engine
/// does.
struct ScopedGuidance(RecordingGuidance, SessionScope);

impl GuidanceProvider for ScopedGuidance {
    fn authoring(
        &self,
        ctx: &PlanContext,
        dir: &SessionDir,
        offer: Option<&str>,
        first_message: Option<&str>,
        feature: Option<&str>,
    ) -> anyhow::Result<LaunchGuidance> {
        let guidance = self.0.authoring(ctx, dir, offer, first_message, feature)?;
        scope::write(dir, &self.1)?;
        Ok(guidance)
    }

    fn closing_message(&self) -> String {
        self.0.closing_message()
    }
}

// Regression: the server built the team scope again from a later project snapshot than the
// opening's, so the opening could name a document the scope refused. The written scope names the
// section a second build would leave out.
#[test]
fn the_team_scope_the_guidance_wrote_is_kept() {
    let f = team_fixture();
    let documents = vec!["doc/product/demo/section_01.md".into()];
    let written = SessionScope::team(documents, Vec::new(), &DocsRoot::default()).unwrap();
    f.ctx
        .services()
        .chat_state()
        .guidance
        .replace(Arc::new(ScopedGuidance(
            RecordingGuidance::default(),
            written.clone(),
        )));

    let s = room_session(&f, Some("draft-all-sections")).unwrap();
    assert_eq!(scope::load(&s.dir, &DocsRoot::default()).unwrap(), written);
}

struct GatedGuidance {
    entered: mpsc::Sender<SessionDir>,
    release: Mutex<mpsc::Receiver<()>>,
    recording: RecordingGuidance,
}

impl GuidanceProvider for GatedGuidance {
    fn authoring(
        &self,
        ctx: &PlanContext,
        dir: &SessionDir,
        offer: Option<&str>,
        first_message: Option<&str>,
        feature: Option<&str>,
    ) -> anyhow::Result<LaunchGuidance> {
        let guidance = self
            .recording
            .authoring(ctx, dir, offer, first_message, feature)?;
        self.entered.send(dir.clone())?;
        self.release
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))?;
        Ok(guidance)
    }

    fn closing_message(&self) -> String {
        self.recording.closing_message()
    }
}

#[test]
fn scope_creation_waits_for_the_provider_and_precedes_launch() {
    let f = team_fixture();
    let tab = f.connect(&browser());
    let (entered_tx, entered) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let provider = Arc::new(GatedGuidance {
        entered: entered_tx,
        release: Mutex::new(release_rx),
        recording: RecordingGuidance::default(),
    });
    f.ctx
        .services()
        .chat_state()
        .guidance
        .replace(provider.clone());

    thread::scope(|threads| {
        let starting = threads.spawn(|| f.command(&tab, offer("kickoff-small", None)));
        let dir = entered.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!dir.scope().exists());
        let sessions = f.bridge.sessions();
        assert!(sessions.iter().all(|(.., s)| *s == SessionState::Starting));
        release.send(()).unwrap();
        assert_eq!(starting.join().unwrap(), ok_result());
    });

    let id = wait_for("the chat", || f.bridge.chat_session_id());
    let s = f.launched(&id);
    assert!(matches!(
        scope::load(&s.dir, &DocsRoot::default()).unwrap(),
        SessionScope::Kickoff(_)
    ));
    assert_eq!(
        *provider.recording.calls.lock().unwrap(),
        vec![(Some("kickoff-small".into()), None, None)]
    );
}
