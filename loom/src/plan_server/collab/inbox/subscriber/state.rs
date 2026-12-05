use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use anyhow::Result;
use chrono::Utc;

use super::super::{derive, view};
use super::{RouteUpdate, Source};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::{
    identity::{Person, PersonId},
    push,
};
use crate::plan_server::wire::inbox::{FeatureCount, InboxItem, InboxMessage, WaitState};
use crate::plan_server::wire::message::PlanMessage;

struct Connected {
    person: Arc<Person>,
    tabs: usize,
    last: Option<Vec<InboxItem>>,
}

#[derive(Default)]
pub(super) struct Online {
    people: HashMap<PersonId, Connected>,
    // Index the places that contributed to each last summary. A deletion or edit can remove
    // a recipient from the source rows before we see the event.
    previous: HashMap<Source, HashSet<PersonId>>,
}

impl Online {
    pub(super) fn open(&mut self, person: Arc<Person>) -> bool {
        let entry = self
            .people
            .entry(person.id.clone())
            .or_insert_with(|| Connected {
                person: person.clone(),
                tabs: 0,
                last: None,
            });
        entry.person = person;
        entry.tabs += 1;
        entry.tabs == 1
    }

    pub(super) fn close(&mut self, person: &PersonId) -> bool {
        let Some(entry) = self.people.get_mut(person) else {
            return false;
        };
        entry.tabs -= 1;
        if entry.tabs > 0 {
            return false;
        }
        let last = self.people.remove(person).and_then(|entry| entry.last);
        self.forget_places(person, last.as_deref().unwrap_or_default());
        true
    }

    pub(super) fn recipients(
        &self,
        ctx: &PlanContext,
        source: &Source,
    ) -> Result<HashSet<PersonId>> {
        let previous = self.previous.get(source);
        if matches!(source, Source::Room(_)) {
            // Room state changes matter only when a withdrawn/returned message could have been
            // in a chat mention group we pushed.
            return match previous {
                Some(previous) => Ok(source
                    .recipients(ctx)?
                    .into_iter()
                    .filter(|person| previous.contains(person))
                    .collect()),
                None => Ok(HashSet::new()),
            };
        }
        Ok(source
            .recipients(ctx)?
            .into_iter()
            .filter(|person| self.people.contains_key(person))
            .chain(previous.into_iter().flatten().cloned())
            .collect())
    }

    pub(super) fn refresh(&mut self, ctx: &PlanContext, id: &PersonId) -> Result<()> {
        if let Some(person) = self.people.get(id).map(|entry| entry.person.clone()) {
            self.send_summary(ctx, &person, false)?;
        }
        Ok(())
    }

    pub(super) fn route(&mut self, ctx: &PlanContext, update: RouteUpdate) -> Result<()> {
        let result = self.send_summary(ctx, &update.person, true);
        if let Some(changed) = update.seen {
            push::to_person(ctx, &update.person.id, &PlanMessage::Inbox(changed));
        }
        result
    }

    /// Tell online people who can see `feature` that its changed-since list moved.
    pub(super) fn changed(&self, ctx: &PlanContext, feature: &str) {
        let frame = PlanMessage::Inbox(InboxMessage::Changed {
            feature: feature.to_owned(),
        });
        let access = ctx.access();
        for entry in self.people.values() {
            if access.visible(&entry.person).feature(feature) {
                push::to_person(ctx, &entry.person.id, &frame);
            }
        }
    }

    fn send_summary(&mut self, ctx: &PlanContext, person: &Person, force: bool) -> Result<()> {
        let items = derive::items_for_person(ctx, person, Utc::now())?;
        let last = self
            .people
            .get(&person.id)
            .and_then(|entry| entry.last.as_ref());
        if !force && last == Some(&items) {
            return Ok(());
        }
        let frame = PlanMessage::Inbox(summary(ctx, &items)?);
        push::to_person(ctx, &person.id, &frame);
        self.remember(&person.id, items);
        Ok(())
    }

    fn remember(&mut self, person: &PersonId, items: Vec<InboxItem>) {
        let Some(entry) = self.people.get_mut(person) else {
            return;
        };
        let last = entry.last.replace(items);
        let places: HashSet<_> = entry
            .last
            .iter()
            .flatten()
            .filter_map(Source::of_item)
            .collect();
        self.forget_places(person, last.as_deref().unwrap_or_default());
        for place in places {
            self.previous
                .entry(place)
                .or_default()
                .insert(person.clone());
        }
    }

    fn forget_places(&mut self, person: &PersonId, items: &[InboxItem]) {
        for place in items.iter().filter_map(Source::of_item) {
            if let std::collections::hash_map::Entry::Occupied(mut entry) =
                self.previous.entry(place)
            {
                entry.get_mut().remove(person);
                if entry.get().is_empty() {
                    entry.remove();
                }
            }
        }
    }
}

fn summary(ctx: &PlanContext, items: &[InboxItem]) -> Result<InboxMessage> {
    let mut unread = 0u32;
    let mut counts = BTreeMap::new();
    for item in items.iter().filter(|item| item.unread) {
        unread = unread.saturating_add(1);
        if let Some(feature) = item.feature.as_ref().filter(|feature| !feature.is_empty()) {
            let count = counts.entry(feature).or_insert(0u32);
            *count = count.saturating_add(1);
        }
    }
    let waiting = view::views(
        ctx,
        items
            .iter()
            .filter(|item| item.waiting == Some(WaitState::Waiting))
            .cloned()
            .collect(),
    )?;
    let per_feature = counts
        .into_iter()
        .map(|(feature, unread)| FeatureCount {
            feature: feature.clone(),
            unread,
        })
        .collect();
    Ok(InboxMessage::Summary {
        unread,
        waiting,
        per_feature,
    })
}
