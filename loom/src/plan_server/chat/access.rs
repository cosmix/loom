//! Ownership of chat sessions used by hosted command, route and frame checks.

use std::path::PathBuf;

use crate::plan_server::ids::PublicId;
use crate::plan_session::kind::SessionDir;

use super::{lock, starter_of, ChatState};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{AccessDenied, Action, FrameScope, Target};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::hosted::membership::creation;
use crate::plan_session::model::SessionView;

#[derive(Clone, Default)]
pub(crate) struct SessionAccess {
    pub feature: Option<String>,
    pub plan: Option<String>,
    pub starter: Option<PersonId>,
    pub(super) room: Option<String>,
}

enum SessionTarget {
    Starter,
    Feature(String),
    Plan(PathBuf),
}

/// Live chats with their own catalogues, drafts and controls.
pub(in crate::plan_server) fn running_ids(ctx: &PlanContext) -> Vec<String> {
    use crate::plan_session::{kind::SessionKind, model::SessionState};
    let Some(bridge) = ctx.services().bridge() else {
        return Vec::new();
    };
    if !ctx.is_hosted() {
        return bridge.chat_session_id().into_iter().collect();
    }
    bridge
        .sessions()
        .into_iter()
        .filter(|(_, kind, state)| {
            *kind != SessionKind::Summary
                && !matches!(state, SessionState::Ended | SessionState::Failed)
        })
        .map(|(id, _, _)| id)
        .collect()
}

impl SessionAccess {
    /// Resolve a hosted control against the sessions this caller may operate.
    /// A starter-only command passes no role. Rooms always require an explicit chat id.
    pub(crate) fn running(
        ctx: &PlanContext,
        person: &Person,
        role: Option<(Action, bool)>,
    ) -> Result<Option<String>, AccessDenied> {
        let mut selected = None;
        let mut denied = None;
        for id in running_ids(ctx) {
            let access = session_access(ctx, Some(&id));
            let check = access.ok_or(AccessDenied::NotFound).and_then(|access| {
                if access.room.is_some()
                    || crate::plan_server::collab::rooms::room_for_session(ctx, &id).is_some()
                {
                    return Err(AccessDenied::NotFound);
                }
                match role {
                    Some((action, own)) => access.require(ctx, person, action, own),
                    None if access.starter.as_ref() == Some(&person.id) => Ok(()),
                    None => Err(AccessDenied::NotFound),
                }
            });
            match check {
                Err(why) => {
                    denied = Some(why);
                }
                Ok(()) if selected.is_some() => return Err(AccessDenied::NotFound),
                Ok(()) => selected = Some(id),
            }
        }
        match (selected, denied) {
            (None, Some(why)) => Err(why),
            (id, _) => Ok(id),
        }
    }

    fn target(&self, ctx: &PlanContext) -> SessionTarget {
        if let Some(feature) = &self.feature {
            if let Some(pending) = creation::pending_of(ctx, feature) {
                if self.starter.as_ref().is_none_or(|id| *id == pending) {
                    return SessionTarget::Starter;
                }
            }
            return SessionTarget::Feature(feature.clone());
        }
        let project = ctx.project();
        let plan = self
            .plan
            .as_deref()
            .and_then(|slug| project.tree.plan(slug));
        match plan {
            Some(plan) => SessionTarget::Plan(plan.path.clone()),
            None => SessionTarget::Starter,
        }
    }

    pub(crate) fn require(
        &self,
        ctx: &PlanContext,
        person: &Person,
        action: Action,
        own: bool,
    ) -> Result<(), AccessDenied> {
        let target = match self.target(ctx) {
            SessionTarget::Starter => {
                return (self.starter.as_ref() == Some(&person.id))
                    .then_some(())
                    .ok_or(AccessDenied::NotFound);
            }
            SessionTarget::Feature(name) => Target::Feature(name),
            SessionTarget::Plan(path) => {
                let root = ctx.docs_root().map_err(|_| AccessDenied::NotFound)?;
                Target::of_doc(&path, &root)
            }
        };
        ctx.access().require(person, &target, action, own)
    }

    pub(crate) fn frame_scope(&self, ctx: &PlanContext) -> FrameScope {
        match self.target(ctx) {
            SessionTarget::Starter => self
                .starter
                .clone()
                .map_or_else(|| FrameScope::Paths(Vec::new()), FrameScope::Person),
            SessionTarget::Feature(name) => FrameScope::Feature(name),
            SessionTarget::Plan(path) => match ctx.docs_root() {
                // An unresolvable docs root shows the person nothing.
                Err(_) => FrameScope::Paths(Vec::new()),
                Ok(root) => match Target::of_doc(&path, &root) {
                    Target::Feature(feature) => FrameScope::Feature(feature),
                    _ => FrameScope::Doc(path),
                },
            },
        }
    }
}

pub(crate) fn retained_room(ctx: &PlanContext, id: &str) -> Option<String> {
    lock(&ctx.services().chat_state().session_access)
        .get(id)?
        .room
        .clone()
}

/// Look up retained ownership, including a kickoff draft that outlived the server.
pub(crate) fn session_access(ctx: &PlanContext, session: Option<&str>) -> Option<SessionAccess> {
    let state = ctx.services().chat_state();
    let id = session
        .map(str::to_owned)
        .or_else(|| lock(&state.published_chat).clone())?;
    let known = lock(&state.session_access).get(&id).cloned();
    match known {
        Some(mut access) => {
            if access.starter.is_none() {
                access.starter = starter_of(ctx, &id);
            }
            Some(access)
        }
        None => Some(SessionAccess {
            starter: Some(starter_of(ctx, &id)?),
            ..SessionAccess::default()
        }),
    }
}

impl ChatState {
    /// Store the owner before launch. Late frames keep this scope after the session ends.
    pub(super) fn record_start(
        &self,
        dir: &SessionDir,
        browser: PublicId,
        person: Option<&Person>,
        feature: Option<String>,
        plan: Option<String>,
    ) {
        let Some(id) = dir.path().file_name() else {
            return;
        };
        let id = id.to_string_lossy();
        if let Some(person) = person {
            let access = SessionAccess {
                feature,
                plan,
                starter: Some(person.id.clone()),
                room: None,
            };
            lock(&self.session_access).insert(id.to_string(), access);
        }
        self.started(id.into_owned(), browser);
    }

    #[cfg(test)]
    pub(super) fn started_by(&self, session: &str, person: PersonId) {
        lock(&self.session_access).insert(
            session.to_owned(),
            SessionAccess {
                starter: Some(person),
                ..SessionAccess::default()
            },
        );
    }

    pub(super) fn starter_person(&self, session: &str) -> Option<PersonId> {
        lock(&self.session_access).get(session)?.starter.clone()
    }

    pub(super) fn chat_published(&self, view: &SessionView) {
        let mut sessions = lock(&self.session_access);
        let access = sessions.entry(view.id.clone()).or_default();
        access.feature.clone_from(&view.feature);
        access.plan.clone_from(&view.plan);
        *lock(&self.published_chat) = Some(view.id.clone());
    }

    pub(super) fn chat_ended(&self, session: &str) {
        let mut running = lock(&self.published_chat);
        if running.as_deref() == Some(session) {
            *running = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::chat::tests::Fixture;
    use crate::plan_session::model::ChatSnapshot;

    #[test]
    fn test_session_access_tracks_owner_changes_and_retains_ended_session() {
        let config = tempfile::tempdir().unwrap();
        let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
        let fixture = Fixture::new(false);
        let ctx = &fixture.ctx;
        let state = ctx.services().chat_state();
        let snapshot: ChatSnapshot = serde_json::from_str(include_str!(
            "../../../../web/src/plan/api/fixtures/chat-snapshot.json"
        ))
        .unwrap();
        let mut view = snapshot.session.unwrap();
        let first = view.id.clone();
        let bo = PersonId("bo".into());
        state.started_by(&first, bo.clone());
        state.chat_published(&view);
        assert_eq!(session_access(ctx, None).unwrap().starter, Some(bo.clone()));

        view.feature = Some("alpha".into());
        state.chat_published(&view);
        view.id = "second".into();
        view.feature = None;
        view.plan = Some("standalone".into());
        state.started_by(&view.id, PersonId("ada".into()));
        state.chat_published(&view);
        state.chat_ended(&first);
        assert_eq!(session_access(ctx, None).unwrap().plan, view.plan);
        state.chat_ended(&view.id);
        assert!(session_access(ctx, None).is_none());
        let retained = session_access(ctx, Some(&first)).unwrap();
        assert_eq!(retained.feature.as_deref(), Some("alpha"));
        assert_eq!(retained.starter, Some(bo));
    }
}
