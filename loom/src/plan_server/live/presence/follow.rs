use std::collections::{BTreeMap, HashMap};

use super::registry::{Membership, State};
use super::PresenceRegistry;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::wire::live_presence::LivePresenceMessage;

pub type FollowTarget = Option<PersonId>;

#[derive(Debug, PartialEq, Eq)]
pub struct FollowNotice {
    pub recipients: Vec<ConnId>,
    pub message: LivePresenceMessage,
}

type Presenter = (String, PersonId);

#[derive(Default)]
struct Followers {
    names: Vec<String>,
    recipients: Vec<ConnId>,
}

#[derive(Default)]
pub(super) struct FollowState {
    presenters: BTreeMap<Presenter, Followers>,
    // Keep clears for departed tabs that were told they were following someone.
    following: HashMap<ConnId, String>,
}

impl PresenceRegistry {
    pub fn follow(&self, conn: ConnId, target: &PersonId) -> FollowTarget {
        let mut state = self.lock();
        let member = state.connections.get(&conn)?;
        let feature = member.feature.clone();
        let person = member.person.clone();
        let front = (target != &person)
            .then(|| state.follow_front(&feature, target))
            .flatten()
            .filter(|front| *front != person);
        if let Some(front) = front {
            // Move existing followers to the front, keeping every stored edge one hop long.
            for follower in state.connections.values_mut() {
                if follows(follower, &feature, &person) {
                    follower.following = Some(front.clone());
                    follower.follow_reply = true;
                }
            }
            state.set_following(conn, Some(front));
        }
        let member = state.connections.get_mut(&conn)?;
        member.follow_reply = true;
        member.following.clone()
    }

    pub fn unfollow(&self, conn: ConnId) {
        self.lock().set_following(conn, None);
    }

    /// Whether `conn` acted after a follow move was computed for it in `feature`: it follows
    /// someone again, or its tab is now in another feature. A tab the registry no longer knows
    /// has not: whatever is sent to it reaches no one.
    pub(super) fn moved_on(&self, conn: ConnId, feature: &str) -> bool {
        let state = self.lock();
        state
            .connections
            .get(&conn)
            .is_some_and(|member| member.following.is_some() || member.feature != feature)
    }

    #[cfg(test)]
    pub fn following(&self, conn: ConnId) -> FollowTarget {
        self.lock().connections.get(&conn)?.following.clone()
    }

    pub fn take_follow_notices(&self) -> Vec<FollowNotice> {
        let mut state = self.lock();
        let mut follows = std::mem::take(&mut state.follows);
        let mut notices = follows.take_replies(&mut state);
        follows.take_counts(&state, &mut notices);
        state.follows = follows;
        notices
    }
}

impl State {
    fn follow_front(&self, feature: &str, target: &PersonId) -> FollowTarget {
        let visit = self.visit(feature, target)?;
        if visit.entry.claude {
            return None;
        }
        // If a person follows from several tabs, use their most recently touched following tab.
        visit
            .connections()
            .rev()
            .find_map(|conn| self.connections.get(&conn)?.following.clone())
            .or_else(|| Some(target.clone()))
    }

    fn set_following(&mut self, conn: ConnId, target: FollowTarget) {
        if let Some(member) = self.connections.get_mut(&conn) {
            member.following = target;
            member.follow_reply = true;
        }
    }

    pub fn followers_of<'a>(
        &'a self,
        feature: &'a str,
        target: &'a PersonId,
    ) -> impl Iterator<Item = ConnId> + 'a {
        self.connections
            .iter()
            .filter(move |(_, member)| follows(member, feature, target))
            .map(|(&conn, _)| conn)
    }

    pub fn clear_expired_follows(&mut self) {
        for member in self.connections.values_mut() {
            if member.following.as_ref().is_some_and(|target| {
                self.features
                    .get(&member.feature)
                    .and_then(|feature| feature.person(target))
                    .is_none()
            }) {
                member.following = None;
                member.follow_reply = true;
            }
        }
    }
}

fn follows(member: &Membership, feature: &str, target: &PersonId) -> bool {
    member.feature == feature && member.following.as_ref() == Some(target)
}

impl FollowState {
    pub fn left(&mut self, conn: ConnId, member: &Membership) {
        let key = (member.feature.clone(), member.person.clone());
        if let Some(previous) = self.presenters.get_mut(&key) {
            previous.recipients.retain(|&recipient| recipient != conn);
        }
    }

    /// Drop a follower told elsewhere that its follow moved, so no late clear is sent for it.
    pub fn forget(&mut self, conn: ConnId) {
        self.following.remove(&conn);
    }

    fn take_replies(&mut self, state: &mut State) -> Vec<FollowNotice> {
        let mut notices = Vec::new();
        self.following.retain(|&conn, feature| {
            if let Some(member) = state
                .connections
                .get(&conn)
                .filter(|m| m.feature == *feature)
            {
                if member.following.is_some() {
                    return true;
                }
                if member.follow_reply {
                    return false;
                }
            }
            notices.push(reply(conn, feature, None));
            false
        });
        notices.sort_unstable_by_key(|notice| notice.recipients[0].0);
        let mut members: Vec<_> = state
            .connections
            .iter_mut()
            .filter(|(_, member)| member.follow_reply)
            .collect();
        members.sort_unstable_by_key(|(conn, _)| conn.0);
        for (&conn, member) in members {
            member.follow_reply = false;
            if member.following.is_some() {
                self.following.insert(conn, member.feature.clone());
            }
            notices.push(reply(conn, &member.feature, member.following.as_ref()));
        }
        notices
    }

    fn take_counts(&mut self, state: &State, notices: &mut Vec<FollowNotice>) {
        let mut current = follower_counts(state);
        for ((feature, person), followers) in &mut current {
            followers.recipients = presenter_tabs(state, feature, person);
            let mut recipients = followers.recipients.clone();
            if let Some(previous) = self.presenters.remove(&(feature.clone(), person.clone())) {
                if previous.names == followers.names {
                    recipients.retain(|conn| !previous.recipients.contains(conn));
                }
            }
            push_count(notices, recipients, feature, &followers.names);
        }
        for (feature, person) in self.presenters.keys() {
            push_count(
                notices,
                presenter_tabs(state, feature, person),
                feature,
                &[],
            );
        }
        self.presenters = current;
    }
}

fn follower_counts(state: &State) -> BTreeMap<Presenter, Followers> {
    let mut connections: Vec<_> = state
        .connections
        .iter()
        .filter_map(|(conn, member)| Some((conn, member, member.following.as_ref()?)))
        .collect();
    connections.sort_unstable_by_key(|(conn, ..)| conn.0);
    let mut counts = BTreeMap::<_, Followers>::new();
    for (_, member, target) in connections {
        if let Some(visit) = state.visit(&member.feature, &member.person) {
            counts
                .entry((member.feature.clone(), target.clone()))
                .or_default()
                .names
                .push(visit.entry.name.clone());
        }
    }
    counts
}

fn presenter_tabs(state: &State, feature: &str, person: &PersonId) -> Vec<ConnId> {
    let mut tabs: Vec<_> = state
        .visit(feature, person)
        .into_iter()
        .flat_map(|visit| visit.connections())
        .collect();
    tabs.sort_unstable_by_key(|conn| conn.0);
    tabs
}

fn reply(conn: ConnId, feature: &str, target: Option<&PersonId>) -> FollowNotice {
    FollowNotice {
        recipients: vec![conn],
        message: LivePresenceMessage::Follow {
            feature: feature.to_owned(),
            target: target.map(|person| person.0.clone()),
        },
    }
}

fn push_count(
    notices: &mut Vec<FollowNotice>,
    recipients: Vec<ConnId>,
    feature: &str,
    names: &[String],
) {
    if !recipients.is_empty() {
        notices.push(FollowNotice {
            recipients,
            message: LivePresenceMessage::Following {
                feature: feature.to_owned(),
                count: names.len(),
                names: names.to_vec(),
            },
        });
    }
}
