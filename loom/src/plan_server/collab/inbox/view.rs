use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context, Result};

use super::{chat_mentions, labels::Labels};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::{people, Records};
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_server::wire::inbox::{
    FeatureCount, InboxItem, InboxItemView, InboxSummary, Place, WaitState,
};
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
    let labels = db.read(|conn| Labels::load(conn, &items))?;
    let project = ctx.project();
    Ok(items
        .into_iter()
        .map(|item| {
            let label = labels.of(&item.place);
            item_view(&project, &people, item, label)
        })
        .collect())
}

/// Count unread items per feature and view the items waiting on the person. The server owns
/// this rule: items of standalone documents (empty feature) count in the total only.
pub fn summary(ctx: &PlanContext, person: &PersonId, items: &[InboxItem]) -> Result<InboxSummary> {
    let mut unread = 0u32;
    let mut counts = BTreeMap::new();
    for item in items.iter().filter(|item| item.unread) {
        unread = unread.saturating_add(1);
        if let Some(feature) = item.feature.as_ref().filter(|feature| !feature.is_empty()) {
            let count = counts.entry(feature).or_insert(0u32);
            *count = count.saturating_add(1);
        }
    }
    let waiting = views(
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
    Ok(InboxSummary {
        unread,
        waiting,
        per_feature,
        chat_mentions: chat_mentions::of(ctx, person, items)?,
    })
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
                .get(&vision_path(name, &project.tree.docs_root))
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
