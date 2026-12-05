use super::records;
use super::threads::Deletion;
use super::views::{counts, DocumentTexts, ThreadData};
use crate::plan_server::collab::events::{CollabEvent, CollabEvents, CollabKind};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::{identity::PersonId, push};
use crate::plan_server::records::Records;
use crate::plan_server::wire::comments::{CommentsMessage, DocCount};
use crate::plan_server::wire::message::PlanMessage;
use anyhow::{Context, Result};

/// Called after the transaction commits, including for a review's change request.
pub fn publish_thread(ctx: &PlanContext, thread: &str, actor: Option<&PersonId>) {
    if !ctx.is_hosted() {
        return;
    }
    if publish_current(ctx, thread, actor).is_err() {
        tracing::warn!("could not publish comment thread update");
    }
}

fn publish_current(ctx: &PlanContext, thread: &str, actor: Option<&PersonId>) -> Result<()> {
    let store = Records::of(ctx).context("comments require hosted mode")?;
    let snapshot = store.read(|conn| {
        let Some(row) = records::thread(conn, thread)? else {
            return anyhow::Ok(None);
        };
        let docs = counts(conn, &row.feature)?;
        Ok(Some((ThreadData::read(conn, row)?, docs)))
    })?;
    let Some((data, docs)) = snapshot else {
        return Ok(());
    };
    let view = data.render(ctx, &mut DocumentTexts::default())?;
    let feature = view.feature.clone();
    send(
        ctx,
        CommentsMessage::Thread {
            feature: feature.clone(),
            thread: view,
        },
    );
    finish(ctx, &feature, thread, actor, docs);
    Ok(())
}

pub fn publish_deletion(ctx: &PlanContext, deletion: &Deletion, actor: Option<&PersonId>) {
    if !deletion.gone {
        publish_thread(ctx, &deletion.thread, actor);
        return;
    }
    let Some(store) = Records::of(ctx) else {
        return;
    };
    let feature = &deletion.feature;
    send(
        ctx,
        CommentsMessage::ThreadGone {
            feature: feature.clone(),
            id: deletion.thread.clone(),
        },
    );
    match store.read(|conn| counts(conn, feature)) {
        Ok(docs) => finish(ctx, feature, &deletion.thread, actor, docs),
        Err(_) => tracing::warn!("could not publish comment counts after deletion"),
    }
}

fn send(ctx: &PlanContext, message: CommentsMessage) {
    let feature = message.feature().to_owned();
    let frame = PlanMessage::Comments(message);
    if feature.is_empty() {
        // Standalone documents are visible to signed-in people without a feature grant.
        for id in ctx.hub().signed_in_connections() {
            ctx.hub().send_to_conn(id, &frame);
        }
    } else {
        push::to_members(ctx, &feature, &frame);
    }
}

fn finish(
    ctx: &PlanContext,
    feature: &str,
    id: &str,
    actor: Option<&PersonId>,
    docs: Vec<DocCount>,
) {
    send(
        ctx,
        CommentsMessage::Counts {
            feature: feature.to_owned(),
            docs,
        },
    );
    CollabEvents::of(ctx).emit(
        ctx,
        CollabEvent {
            feature: feature.to_owned(),
            actor: actor.cloned(),
            kind: CollabKind::Comment {
                thread: id.to_owned(),
            },
        },
    );
}
