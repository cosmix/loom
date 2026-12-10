//! The authoring pause a pressure run holds (D13), and the sessions crash recovery tears down
//! without a closing write.
//!
//! The pause is set and the live authoring sessions are listed in one hold of the lock that
//! `reserve` checks the pause and inserts a session under, so a start is either in the list
//! `pause_authoring` returns or refused.

use super::session::Inner;
use super::Bridge;
use crate::plan_session::kind::SessionKind;
use crate::plan_session::model::SessionState;

impl Bridge {
    /// Name sessions that crash recovery tears down whatever `closing_write_on_recovery` says.
    /// Call it before `recover`.
    pub fn skip_closing_write(&self, sessions: Vec<String>) {
        self.lock().skip_closing.extend(sessions);
    }

    /// Set the pause and return the ids of every `Authoring` session that is neither ended nor
    /// failed, one still preparing included. While it is set an `Authoring` start answers
    /// `BridgeError::Busy(reason)`; `Pressure`, `Summary` and `FindingsSort` starts ignore it.
    pub fn pause_authoring(&self, reason: &'static str) -> Vec<String> {
        let mut inner = self.lock();
        inner.authoring_pause = Some(reason);
        live_authoring(&inner)
    }

    /// The ids `pause_authoring` would return, without setting the pause.
    pub fn live_authoring(&self) -> Vec<String> {
        live_authoring(&self.lock())
    }

    /// Clear the pause.
    pub fn resume_authoring(&self) {
        self.lock().authoring_pause = None;
    }
}

fn live_authoring(inner: &Inner) -> Vec<String> {
    let live = inner.sessions.values().filter(|session| {
        session.kind == SessionKind::Authoring
            && session.active()
            && !matches!(session.state(), SessionState::Ended | SessionState::Failed)
    });
    live.map(|session| session.id.clone()).collect()
}
