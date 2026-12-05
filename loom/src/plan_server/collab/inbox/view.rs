use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::Connection;

use crate::plan_server::collab::{comments, rooms};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::{people, Records};
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_server::wire::inbox::{InboxItem, InboxItemView, Place, WaitState};
use crate::planning::{kinds::vision_path, project::Project};

/// Add labels and person profiles to items already filtered for the recipient.
pub fn views(ctx: &PlanContext, items: Vec<InboxItem>) -> Result<Vec<InboxItemView>> {
    let db = Records::of(ctx).context("Inbox requires hosted mode.")?;
    let ids: BTreeSet<_> = items
        .iter()
        .flat_map(|item| item.actor.iter().chain(waiting_person(item)))
        .cloned()
        .collect();
    let people: HashMap<_, _> = people::get_many(&db, &ids.into_iter().collect::<Vec<_>>())?
        .iter()
        .map(|person| (person.id.clone(), PersonView::from(person)))
        .collect();
    let labels = db.read(|conn| {
        items
            .iter()
            .map(|item| record_label(conn, &item.place))
            .collect::<Result<Vec<_>>>()
    })?;
    let project = ctx.project();
    Ok(items
        .into_iter()
        .zip(labels)
        .map(|(item, label)| item_view(&project, &people, item, label))
        .collect())
}

fn item_view(
    project: &Project,
    people: &HashMap<PersonId, PersonView>,
    item: InboxItem,
    label: Option<String>,
) -> InboxItemView {
    let actor_view = item.actor.as_ref().and_then(|id| people.get(id)).cloned();
    let waiting_name = waiting_person(&item).map(|id| {
        people
            .get(id)
            .map_or_else(|| id.0.clone(), |p| p.display_name.clone())
    });
    let feature_name = item
        .feature
        .as_deref()
        .filter(|name| !name.is_empty())
        .map(|name| {
            project
                .docs
                .get(&vision_path(name))
                .map_or_else(|| name.to_owned(), |doc| doc.title.clone())
        });
    let place_label = place_label(project, &item.place, label, feature_name.as_deref());
    InboxItemView {
        item,
        actor_view,
        feature_name,
        place_label,
        waiting_name,
    }
}

fn waiting_person(item: &InboxItem) -> Option<&PersonId> {
    match item.waiting.as_ref()? {
        WaitState::AnsweredBy(id) | WaitState::TurnStopped(id) => Some(id),
        _ => None,
    }
}

fn record_label(conn: &Connection, place: &Place) -> Result<Option<String>> {
    match place {
        Place::Chat { chat, .. } | Place::Room { chat, .. } => {
            Ok(rooms::records::chat(conn, chat)?.map(|chat| chat.name))
        }
        Place::Thread { thread, doc_path } => Ok(comments::records::anchors_of(conn, thread)?
            .into_iter()
            .find(|anchor| anchor.doc_path == *doc_path)
            .map(|anchor| {
                anchor
                    .quote
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|quote| !quote.is_empty())
            .map(|quote| quote.chars().take(80).collect())),
        _ => Ok(None),
    }
}

fn place_label(
    project: &Project,
    place: &Place,
    label: Option<String>,
    feature_name: Option<&str>,
) -> String {
    match place {
        Place::Chat { .. } | Place::Room { .. } => label.unwrap_or_else(|| "Chat".into()),
        Place::Thread { doc_path, .. } | Place::ReviewPanel { doc_path } => {
            let path = Path::new(doc_path);
            let name = project.docs.get(path).map_or_else(
                || {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or(doc_path)
                },
                |doc| doc.title.as_str(),
            );
            label.map_or_else(|| name.to_owned(), |quote| format!("{name} · {quote}"))
        }
        Place::Feature => feature_name.unwrap_or("Feature").to_owned(),
        Place::People => "People".to_owned(),
    }
}
