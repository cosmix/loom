//! Hosted WebSocket scopes and recipient-specific views.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use super::Visible;
use crate::plan_server::chat;
use crate::plan_server::concept::PageKey;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::wire::chat::ChatFrame;
use crate::plan_server::wire::checklist::{ChecklistView, OfferView};
use crate::plan_server::wire::concept::ConceptChanged;
use crate::plan_server::wire::files::{FileTree, TreeEntry};
use crate::plan_server::wire::live_presence::LivePresenceMessage;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_server::wire::presence::PresenceList;
use crate::plan_server::wire::review::ReviewMessage;
use crate::plan_server::wire::reviews::ReviewsMessage;
use crate::plan_server::wire::summaries::{SummaryPanel, SummaryQuestion};
use crate::planning::project::Project;
use crate::planning::summary::store::validate_id;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameScope {
    All,
    Feature(String),
    Doc(PathBuf),
    Paths(Vec<PathBuf>),
    Person(PersonId),
    PerConnection,
    Direct,
    /// Per-connection draft list with ownership resolved once for the send.
    DraftStarters(BTreeMap<String, PersonId>),
}

pub fn scope_of(ctx: &PlanContext, msg: &PlanMessage) -> FrameScope {
    use PlanMessage::*;
    match msg {
        Hello(_)
        | Presence(_)
        | Checklist(_)
        | TreeChanged(_)
        | ConceptChanged(_)
        | SummaryPanel(_)
        | SummaryQuestion(_)
        | KickoffDrafts { .. } => FrameScope::PerConnection,
        Authoring(_)
        | ServerStopping
        | SummaryQuestionClosed { .. }
        | PressureRun(_)
        | PressureOptionsChanged
        | RunState(_)
        | RunOutput(_)
        | RunStrip(_) => FrameScope::All,
        Live(_) | LiveWriting(_) => FrameScope::Direct,
        Inbox(_) => FrameScope::Direct,
        LivePresence(message) => live_presence_scope(message),
        Refused(_) | SignedOut | MembershipChanged(_) | LevelChanged(_) => FrameScope::Direct,
        TraceChanged { feature }
        | MembersChanged { feature }
        | Reviews(ReviewsMessage::Panel { feature, .. }) => FrameScope::Feature(feature.clone()),
        DocChanged(view) => FrameScope::Doc(view.path.as_str().into()),
        Validation(view) => FrameScope::Doc(view.path.as_str().into()),
        SettleCommit(view) => FrameScope::Doc(view.path.as_str().into()),
        Review(review) => review_scope(review),
        Comments(message) if message.feature().is_empty() => FrameScope::All,
        Comments(message) => FrameScope::Feature(message.feature().to_owned()),
        Chat(_)
        | Kickoff(_)
        | DraftTeam(_)
        | SummaryTurnCost(_)
        | Background { .. }
        | Commands { .. } => session_frame_scope(ctx, msg),
    }
}

fn live_presence_scope(message: &LivePresenceMessage) -> FrameScope {
    match message {
        LivePresenceMessage::PresenceList { feature, .. }
        | LivePresenceMessage::Anchors { feature, .. }
        | LivePresenceMessage::Following { feature, .. }
        | LivePresenceMessage::Follow { feature, .. } => FrameScope::Feature(feature.clone()),
        // The registry addresses each follower after checking SeePresence on `to_feature`;
        // FrameScope has no conjunction, so the filter re-checks the feature named as the target.
        LivePresenceMessage::FollowMoved { to_feature, .. } => {
            FrameScope::Feature(to_feature.clone())
        }
    }
}

/// Chat-session frames go to whoever may see the session they belong to.
fn session_frame_scope(ctx: &PlanContext, msg: &PlanMessage) -> FrameScope {
    use PlanMessage::*;
    match msg {
        Chat(frame) => chat::scope::chat_scope(ctx, frame),
        Kickoff(view) => {
            let starter = chat::session_access(ctx, Some(&view.session)).and_then(|s| s.starter);
            chat::scope::person_scope(starter)
        }
        DraftTeam(view) => chat::scope::session_scope(ctx, Some(&view.session)),
        SummaryTurnCost(view) => chat::scope::session_scope(ctx, Some(&view.session)),
        Background { session, .. } | Commands { session, .. } => {
            chat::scope::session_scope(ctx, Some(session))
        }
        // `scope_of` routes only the frames above here; anything else has no rewrite and drops.
        _ => FrameScope::PerConnection,
    }
}

fn review_scope(review: &ReviewMessage) -> FrameScope {
    match review {
        ReviewMessage::Suggestion { passage, .. } => FrameScope::Doc(passage.path.as_str().into()),
        ReviewMessage::OpenQuestions { .. } => FrameScope::PerConnection,
        ReviewMessage::SuggestionStatus { .. } | ReviewMessage::Refused { .. } => {
            FrameScope::Direct
        }
    }
}

pub struct FrameFilter {
    ctx: Weak<PlanContext>,
}

impl FrameFilter {
    pub(crate) fn install_if_hosted(ctx: &Arc<PlanContext>) {
        if ctx.is_hosted() {
            ctx.hub().set_filter(Arc::new(Self::new(ctx)));
        }
    }

    pub fn new(ctx: &Arc<PlanContext>) -> Self {
        Self {
            ctx: Arc::downgrade(ctx),
        }
    }

    pub fn scope_of(&self, msg: &PlanMessage) -> Option<FrameScope> {
        let ctx = self.ctx.upgrade()?;
        Some(prepared_scope(&ctx, msg))
    }

    pub fn for_person(
        &self,
        person: &Person,
        scope: &FrameScope,
        msg: &PlanMessage,
    ) -> Option<PlanMessage> {
        let ctx = self.ctx.upgrade()?;
        if *scope == FrameScope::Direct {
            return Some(msg.clone());
        }
        let visible = ctx.access().visible(person);
        apply_scope(&ctx, &visible, person, scope, msg)
    }
}

fn prepared_scope(ctx: &PlanContext, msg: &PlanMessage) -> FrameScope {
    if let PlanMessage::KickoffDrafts { drafts } = msg {
        let owners = drafts
            .iter()
            .filter_map(|draft| {
                let starter = chat::starter_of(ctx, &draft.session)?;
                Some((draft.session.clone(), starter))
            })
            .collect();
        return FrameScope::DraftStarters(owners);
    }
    scope_of(ctx, msg)
}

pub fn filter_for(
    ctx: &PlanContext,
    visible: &Visible,
    person: &Person,
    msg: &PlanMessage,
) -> Option<PlanMessage> {
    apply_scope(ctx, visible, person, &prepared_scope(ctx, msg), msg)
}

fn admitted(scope: &FrameScope, visible: &Visible, person: &Person) -> bool {
    match scope {
        FrameScope::All | FrameScope::Direct => true,
        FrameScope::Feature(name) => visible.feature(name),
        FrameScope::Doc(path) => visible.doc(path),
        FrameScope::Paths(paths) => !paths.is_empty() && paths.iter().all(|p| visible.doc(p)),
        FrameScope::Person(id) => person.id == *id,
        FrameScope::PerConnection | FrameScope::DraftStarters(_) => false,
    }
}

fn apply_scope(
    ctx: &PlanContext,
    visible: &Visible,
    person: &Person,
    scope: &FrameScope,
    msg: &PlanMessage,
) -> Option<PlanMessage> {
    if let FrameScope::DraftStarters(owners) = scope {
        let PlanMessage::KickoffDrafts { drafts } = msg else {
            return None;
        };
        let drafts = drafts
            .iter()
            .filter(|draft| owners.get(&draft.session) == Some(&person.id))
            .cloned()
            .collect();
        return Some(PlanMessage::KickoffDrafts { drafts });
    }
    if scope == &FrameScope::PerConnection {
        return rewrite(ctx, visible, person, msg);
    }
    if !admitted(scope, visible, person) {
        return None;
    }
    let mut result = msg.clone();
    if let PlanMessage::Chat(frame) = &mut result {
        if let ChatFrame::Snapshot(view) = &mut **frame {
            if let Some(previous) = &view.previous {
                let previous_scope = chat::scope::session_scope(ctx, Some(&previous.session.id));
                if !admitted(&previous_scope, visible, person) {
                    view.previous = None;
                }
            }
        }
    }
    Some(result)
}

fn rewrite(
    ctx: &PlanContext,
    visible: &Visible,
    person: &Person,
    msg: &PlanMessage,
) -> Option<PlanMessage> {
    use PlanMessage::*;
    let mut result = msg.clone();
    match &mut result {
        Hello(view) => {
            lists(visible, &mut view.checklists, &mut view.moves);
            presence(visible, &mut view.presence);
        }
        Presence(view) => presence(visible, view),
        Checklist(view) => lists(visible, &mut view.checklists, &mut view.moves),
        TreeChanged(tree) => filter_tree(visible, tree),
        ConceptChanged(view) => filter_concept(ctx, visible, view)?,
        SummaryPanel(view) => filter_panel(&ctx.project(), visible, view),
        SummaryQuestion(view) => {
            if !filter_question(&ctx.project(), visible, view) {
                return None;
            }
        }
        Review(ReviewMessage::OpenQuestions { counts }) => {
            counts.retain(|p, _| visible.doc(Path::new(p)));
        }
        KickoffDrafts { drafts } => {
            drafts.retain(|d| chat::starter_of(ctx, &d.session).as_ref() == Some(&person.id));
        }
        _ => return None,
    }
    Some(result)
}

fn feature_visible(visible: &Visible, feature: &Option<String>) -> bool {
    feature.as_deref().is_none_or(|name| visible.feature(name))
}

fn path_visible(visible: &Visible, path: &Option<String>) -> bool {
    path.as_deref().is_none_or(|p| visible.doc(Path::new(p)))
}

fn lists(visible: &Visible, checklists: &mut Vec<ChecklistView>, moves: &mut Vec<OfferView>) {
    checklists.retain(|c| visible.feature(&c.feature));
    moves.retain(|m| feature_visible(visible, &m.feature) && path_visible(visible, &m.target));
}

fn presence(visible: &Visible, list: &mut PresenceList) {
    for entry in &mut list.entries {
        if !path_visible(visible, &entry.reading) {
            entry.reading = None;
        }
    }
}

fn filter_tree(visible: &Visible, tree: &mut FileTree) {
    let shelves = [
        &mut tree.product,
        &mut tree.plans,
        &mut tree.knowledge,
        &mut tree.other,
        &mut tree.archive,
    ];
    for entries in shelves {
        filter_entries(visible, entries);
    }
}

fn filter_entries(visible: &Visible, entries: &mut Vec<TreeEntry>) {
    entries.retain_mut(|entry| {
        if !feature_visible(visible, &entry.feature)
            || !path_visible(visible, &entry.path)
            || !path_visible(visible, &entry.target)
        {
            return false;
        }
        filter_entries(visible, &mut entry.children);
        true
    });
}

fn page_visible(visible: &Visible, page: &str) -> bool {
    PageKey::parse(page).is_some_and(|key| key.feature().is_none_or(|f| visible.feature(f)))
}

fn filter_concept(ctx: &PlanContext, visible: &Visible, view: &mut ConceptChanged) -> Option<()> {
    if !feature_visible(visible, &view.feature) {
        return None;
    }
    let project = ctx.project();
    view.pages.retain(|p| {
        if p.starts_with("plans/") {
            summary_visible(&project, visible, p)
        } else {
            page_visible(visible, p)
        }
    });
    view.sources.retain(|p| visible.doc(Path::new(p)));
    view.out_of_date
        .retain(|id| summary_visible(&project, visible, id));
    Some(())
}

fn summary_visible(project: &Project, visible: &Visible, id: &str) -> bool {
    if validate_id(id).is_err() {
        return false;
    }
    if let Some(slug) = id.strip_prefix("plans/") {
        return project
            .tree
            .plan(slug)
            .is_some_and(|plan| visible.doc(&plan.path));
    }
    page_visible(visible, id)
}

fn filter_question(project: &Project, visible: &Visible, q: &mut SummaryQuestion) -> bool {
    q.ids.retain(|id| summary_visible(project, visible, id));
    q.count = q.ids.len();
    !q.ids.is_empty()
}

fn filter_panel(project: &Project, visible: &Visible, panel: &mut SummaryPanel) {
    let keep = |id: &String| summary_visible(project, visible, id);
    if let Some(run) = &mut panel.running {
        run.ids.retain(keep);
        if run.ids.is_empty() {
            panel.running = None;
        }
    }
    panel.queue.retain(keep);
    panel.waiting.retain(keep);
    panel.incomplete.retain(keep);
    panel.terminal_claims.retain(keep);
    panel.failed.retain(|row| keep(&row.id));
    if let Some(question) = &mut panel.question {
        if !filter_question(project, visible, question) {
            panel.question = None;
        }
    }
    if let Some(last) = &mut panel.last {
        last.summaries.retain(keep);
    }
}
