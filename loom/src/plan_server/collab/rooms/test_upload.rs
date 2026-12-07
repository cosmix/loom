//! `POST /api/attachments` as a named person, shared by the room file tests.

use std::sync::Arc;

use serde_json::Value;

use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::ids::{BrowserId, PublicId};
use crate::plan_server::request::{ApiRequest, QueryParams};
use crate::plan_server::uploads;
use crate::web_server::http::parse_head;

/// A signed-in person with no email, avatar or groups.
pub(crate) fn person(id: &str) -> Person {
    Person {
        id: PersonId(id.into()),
        display_name: id.into(),
        email: None,
        avatar: None,
        groups: Vec::new(),
    }
}

/// Upload a small text file named `notes.txt` as `who`: the status and the answer.
pub(crate) fn upload(ctx: &Arc<PlanContext>, who: &str) -> (u16, Value) {
    let route = uploads::routes().remove(0);
    let head = parse_head(
        b"POST /api/attachments HTTP/1.1\r\nHost: localhost\r\n\
          Content-Type: text/plain\r\nContent-Length: 6\r\n\r\n",
    )
    .unwrap()
    .unwrap();
    let response = (route.handler)(&ApiRequest {
        person: Some(Arc::new(person(who))),
        sign_out_url: None,
        ctx,
        head: &head,
        browser: &BrowserId::mint().unwrap(),
        public_id: &PublicId::mint(),
        query: QueryParams::parse(Some("name=notes.txt")).unwrap(),
        body: b"notes\n".to_vec(),
    });
    let answer = serde_json::from_slice(&response.body).unwrap();
    (response.status, answer)
}

/// Upload as `who`, which must succeed: the stored file's id.
pub(crate) fn uploaded(ctx: &Arc<PlanContext>, who: &str) -> String {
    let (status, answer) = upload(ctx, who);
    assert_eq!(status, 200, "{who}: {answer}");
    answer["id"].as_str().unwrap().to_owned()
}
