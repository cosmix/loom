//! What a tab's move means for others: the pointer it left hides, the pointers on its new page
//! replay to it, and the people following it across features are told where it went.

use super::entry::Visit;
use super::registry::State;
use super::replay::Relay;
use super::Location;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;

/// A tab's place before it reports a new one.
pub(super) struct Before {
    pub feature: String,
    pub person: PersonId,
    location: Option<Location>,
    preferred: bool,
}

/// The effects of a `Here`, sent by the caller once the registry is unlocked.
#[derive(Default)]
pub struct Moved {
    /// Hides the tab's shared pointer from the viewers of the page it left.
    pub(super) gone: Option<Relay>,
    /// Stamped samples other people share on the tab's new page.
    pub(super) replay: Vec<Vec<u8>>,
    pub(super) follows: Vec<FollowMove>,
}

/// A follower whose followed person's tab moved to `to_feature`. Its edge is already cleared;
/// the caller tells it `FollowMoved` when it may see `to_feature`, and that the follow ended
/// otherwise.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct FollowMove {
    pub follower: ConnId,
    pub person: PersonId,
    pub feature: String,
    pub target: PersonId,
    pub to_feature: String,
}

impl State {
    pub(super) fn before_here(&self, conn: ConnId) -> Option<Before> {
        let member = self.connections.get(&conn)?;
        let visit = self.visit(&member.feature, &member.person);
        Some(Before {
            feature: member.feature.clone(),
            person: member.person.clone(),
            location: visit.and_then(|visit| visit.tab_location(conn)).cloned(),
            preferred: visit.and_then(Visit::preferred_connection) == Some(conn),
        })
    }

    pub(super) fn after_here(&mut self, conn: ConnId, before: Option<Before>) -> Moved {
        let after = self.connections.get(&conn).and_then(|member| {
            let visit = self.visit(&member.feature, &member.person)?;
            Some((member.feature.clone(), visit.tab_location(conn)?.clone()))
        });
        let mut moved = Moved::default();
        if let Some(before) = &before {
            let stayed = after.as_ref().is_some_and(|(feature, location)| {
                *feature == before.feature
                    && before
                        .location
                        .as_ref()
                        .is_some_and(|previous| previous.same_page(location))
            });
            if stayed {
                return moved;
            }
            moved.gone = self.forget_shared(&before.feature, &before.person, conn);
            if let Some((feature, _)) = after.as_ref().filter(|(f, _)| *f != before.feature) {
                // Followers move with the person's most recent visible tab (else the most recent).
                if before.preferred {
                    moved.follows = self.move_followers(before, feature);
                }
            }
        }
        if after.is_some() {
            moved.replay = self.replay_for(conn);
        }
        moved
    }

    /// End every follow of `before.person` in `before.feature` without the usual reply: the
    /// caller tells each follower where the person went instead.
    fn move_followers(&mut self, before: &Before, to_feature: &str) -> Vec<FollowMove> {
        let mut followers: Vec<_> = self.followers_of(&before.feature, &before.person).collect();
        followers.sort_unstable_by_key(|conn| conn.0);
        let mut moves = Vec::with_capacity(followers.len());
        for follower in followers {
            let Some(member) = self.connections.get_mut(&follower) else {
                continue;
            };
            member.following = None;
            member.follow_reply = false;
            moves.push(FollowMove {
                follower,
                person: member.person.clone(),
                feature: before.feature.clone(),
                target: before.person.clone(),
                to_feature: to_feature.to_owned(),
            });
            self.follows.forget(follower);
        }
        moves
    }
}
