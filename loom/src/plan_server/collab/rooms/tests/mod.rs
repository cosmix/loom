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

fn post(chat: Option<&str>, client: &str, text: &str, claude: bool) -> Value {
    json!({"command":"post", "chat":chat, "feature":"alpha", "client_id":client,
        "text":text, "attachments":[], "to_claude":claude})
}

mod files;
mod harness;

mod isolation;
mod recovery_delivery;
