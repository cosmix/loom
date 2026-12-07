use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result};
use chrono::Utc;

use super::super::{derive, view};
use super::{RouteUpdate, Source};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::{
    identity::{Person, PersonId},
    push,
};
use crate::plan_server::wire::inbox::{InboxItem, InboxMessage};
use crate::plan_server::wire::message::PlanMessage;

struct Connected {
    person: Arc<Person>,
    tabs: usize,
    last: Option<Vec<InboxItem>>,
    // The places `last` came from, indexed in `Online::previous`.
    places: HashSet<Source>,
}

#[derive(Default)]
pub(super) struct Online {
    people: HashMap<PersonId, Connected>,
    // Index the places that contributed to each last summary. A deletion or edit can remove
    // a recipient from the source rows before we see the event.
    previous: HashMap<Source, HashSet<PersonId>>,
}

impl Online {
    pub(super) fn open(&mut self, person: Arc<Person>) {
        let entry = self
            .people
            .entry(person.id.clone())
            .or_insert_with(|| Connected {
                person: person.clone(),
                tabs: 0,
                last: None,
                places: HashSet::new(),
            });
        entry.person = person;
        entry.tabs += 1;
        // Every opened connection needs a summary, including a second tab of a person whose
        // list did not change: forget what was pushed so the next refresh sends it.
        entry.last = None;
    }

    pub(super) fn close(&mut self, person: &PersonId) -> bool {
        let Some(entry) = self.people.get_mut(person) else {
            return false;
        };
        entry.tabs -= 1;
        if entry.tabs > 0 {
            return false;
        }
        if let Some(entry) = self.people.remove(person) {
            self.forget_places(person, &entry.places);
        }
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
        let items = derive::items_for_person(ctx, person, Utc::now())
            .with_context(|| format!("derive the inbox of {}", person.id.0))?;
        let last = self
            .people
            .get(&person.id)
            .and_then(|entry| entry.last.as_ref());
        if !force && last == Some(&items) {
            return Ok(());
        }
        let summary = view::summary(ctx, &person.id, &items)
            .with_context(|| format!("summarize the inbox of {}", person.id.0))?;
        let places = Source::of_items(ctx, &items)
            .with_context(|| format!("index the inbox places of {}", person.id.0))?;
        push::to_person(
            ctx,
            &person.id,
            &PlanMessage::Inbox(InboxMessage::from(summary)),
        );
        self.remember(&person.id, items, places);
        Ok(())
    }

    fn remember(&mut self, person: &PersonId, items: Vec<InboxItem>, places: HashSet<Source>) {
        let Some(entry) = self.people.get_mut(person) else {
            return;
        };
        entry.last = Some(items);
        let old = std::mem::replace(&mut entry.places, places.clone());
        self.forget_places(person, &old);
        for place in places {
            self.previous
                .entry(place)
                .or_default()
                .insert(person.clone());
        }
    }

    fn forget_places(&mut self, person: &PersonId, places: &HashSet<Source>) {
        for place in places {
            if let std::collections::hash_map::Entry::Occupied(mut entry) =
                self.previous.entry(place.clone())
            {
                entry.get_mut().remove(person);
                if entry.get().is_empty() {
                    entry.remove();
                }
            }
        }
    }
}
