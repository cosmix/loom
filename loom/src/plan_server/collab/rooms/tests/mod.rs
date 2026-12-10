mod permissions;
mod round_trip;
mod sessions;

use super::records::{self, NewChat};
use crate::plan_server::{context::PlanContext, hosted::identity::PersonId};
use serde_json::{json, Value};

fn room(ctx: &PlanContext, feature: &str, id: &str) {
    ctx.hosted()
        .unwrap()
        .records
        .write(|tx| {
            records::insert_chat(
                tx,
                &NewChat {
                    id: id.into(),
                    name: id.into(),
                    feature: feature.into(),
                    plan: None,
                    offer: None,
                    started_by: PersonId("ada".into()),
                    start_client_id: None,
                    started_at: chrono::Utc::now().to_rfc3339(),
                },
            )
        })
        .unwrap();
}

/// `claude` addresses Claude outright, by saying `@claude`. Without it the room decides: an
/// editor alone in the chat, or following their own request, is still talking to Claude.
fn post(chat: Option<&str>, client: &str, text: &str, claude: bool) -> Value {
    let text = if claude {
        format!("@claude {text}")
    } else {
        text.to_owned()
    };
    json!({"command":"post", "chat":chat, "feature":"alpha", "client_id":client,
        "text":text, "attachments":[]})
}

mod addressing;
mod files;
mod harness;
mod hosted_room_commands;

mod isolation;
mod last_line;
mod late_items;
mod recovery_delivery;
#[cfg(test)]
mod session_send_contracts;
mod solo_authoring;
#[cfg(test)]
mod solo_contracts;
mod solo_frames;
mod solo_pressure;
mod solo_restart;
mod solo_room_commands;
mod solo_twins;
