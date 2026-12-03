//! Hosted identity and browser admission for pages, API requests and upgrades.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use chrono::Utc;

use super::identity::{open, Identified, IdentityDenied, Person, PersonId};
use super::oplog::{emit, OpEvent};
use crate::plan_server::context::PlanContext;
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::gate::{self, Admitted, WS_PATH};
use crate::plan_server::records::people;
use crate::plan_server::request::ApiResponse;
use crate::web_server::http::RequestHead;
use crate::web_server::ConnInfo;

#[derive(Default)]
pub(crate) struct LastUpsert(Mutex<HashMap<PersonId, (Instant, Person)>>);

impl LastUpsert {
    fn write_if_due(
        &self,
        person: &Person,
        now: Instant,
        write: impl FnOnce() -> anyhow::Result<bool>,
    ) -> anyhow::Result<bool> {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.get(&person.id).is_some_and(|(at, profile)| {
            now.duration_since(*at) < Duration::from_secs(60) && profile == person
        }) {
            return Ok(false);
        }
        let notify = write()?;
        entries.insert(person.id.clone(), (now, person.clone()));
        Ok(notify)
    }
}

pub(crate) fn log_refusal(head: &RequestHead, status: u16, reason: &str, person: Option<&Person>) {
    emit(&OpEvent::Refused {
        status,
        reason: reason.into(),
        route: head.path.clone(),
        person: person.map(|person| person.id.0.clone()),
    });
}

/// Public assets still have to pass the configured Host check.
pub(crate) fn check_asset(
    hosted: &Hosted,
    head: &RequestHead,
    conn: &ConnInfo<'_>,
) -> Result<(), ApiResponse> {
    if let Err(IdentityDenied::ForbiddenHost) = hosted.gate.admit(head, conn.peer, false) {
        return Err(identity_refusal(
            hosted,
            head,
            conn,
            IdentityDenied::ForbiddenHost,
        ));
    }
    Ok(())
}

pub(crate) fn admit_hosted(
    ctx: &PlanContext,
    hosted: &Hosted,
    last_upsert: &LastUpsert,
    head: &RequestHead,
    conn: &ConnInfo<'_>,
) -> Result<Admitted, ApiResponse> {
    let websocket = head.path == WS_PATH;
    let identity = hosted
        .gate
        .admit(head, conn.peer, websocket)
        .map_err(|why| identity_refusal(hosted, head, conn, why))?;
    let mut admitted = gate::identify(head, conn.local.port(), websocket).map_err(|d| {
        let person = match &identity {
            Identified::Person(person) => Some(person),
            Identified::OpenVisitor { .. } => None,
        };
        log_refusal(head, d.status, d.code, person);
        ApiResponse::error(d.status, d.code, &d.message)
    })?;
    let person = match identity {
        Identified::Person(person) => {
            let notify = last_upsert
                .write_if_due(&person, Instant::now(), || {
                    people::upsert_person(&hosted.records, &person, Utc::now())
                })
                .map_err(|err| internal(head, Some(&person), err))?;
            if notify {
                people::new_person_seen(ctx, &person);
            }
            person
        }
        Identified::OpenVisitor { cookie } => {
            open_person(hosted, cookie, &mut admitted).map_err(|err| internal(head, None, err))?
        }
    };
    if hosted.config.provider.is_some() && !admitted.minted() {
        hosted
            .leases
            .touch(&person.id, &admitted.browser, Instant::now());
    }
    admitted.person = Some(Arc::new(person));
    admitted.sign_out_url = hosted.gate.sign_out_url(head, conn.peer);
    Ok(admitted)
}

fn open_person(
    hosted: &Hosted,
    cookie: Option<String>,
    admitted: &mut Admitted,
) -> anyhow::Result<Person> {
    let id = match cookie {
        Some(id) => id,
        None => {
            // IdentityGate reads the person cookie at the configured port.
            let (id, value) = open::mint_cookie(hosted.config.listen.port())?;
            admitted.set_cookies.push(value);
            id
        }
    };
    let id = PersonId(format!("nick:{id}"));
    Ok(
        people::get(&hosted.records, &id)?.unwrap_or_else(|| Person {
            id,
            display_name: String::new(),
            email: None,
            avatar: None,
            groups: Vec::new(),
        }),
    )
}

fn internal(head: &RequestHead, person: Option<&Person>, err: anyhow::Error) -> ApiResponse {
    tracing::error!("hosted identity could not be recorded or loaded: {err:#}");
    log_refusal(head, 500, "internal", person);
    ApiResponse::error(500, "internal", "Could not load the planner identity.")
}

fn identity_refusal(
    hosted: &Hosted,
    head: &RequestHead,
    conn: &ConnInfo<'_>,
    why: IdentityDenied,
) -> ApiResponse {
    let (reason, response) = match why {
        IdentityDenied::ForbiddenHost => (
            "forbidden_host",
            ApiResponse::error(403, "forbidden", "host not allowed"),
        ),
        IdentityDenied::ForbiddenOrigin => (
            "forbidden_origin",
            ApiResponse::error(403, "forbidden", "origin not allowed"),
        ),
        IdentityDenied::NotSignedIn { reason } => {
            let origin = hosted
                .gate
                .public_origin(head, conn.peer)
                .unwrap_or_else(|| format!("http://{}", conn.local));
            (reason, not_signed_in(head, &origin))
        }
    };
    log_refusal(head, response.status, reason, None);
    response
}

fn not_signed_in(head: &RequestHead, origin: &str) -> ApiResponse {
    if head.method == "GET"
        && head.path != "/api"
        && !head.path.starts_with("/api/")
        && head.path != WS_PATH
    {
        let origin = origin
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let page = format!(
            "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\">\
             <title>You are not signed in.</title><h1>You are not signed in.</h1>\
             <p><a href=\"{origin}\">Open {origin} to sign in.</a></p></html>"
        );
        return ApiResponse::text(401, "text/html; charset=utf-8", page);
    }
    let message = format!("You are not signed in. Open {origin} to sign in.");
    ApiResponse::error(401, "not_signed_in", &message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Person {
        Person {
            id: PersonId("ada".into()),
            display_name: "Ada".into(),
            email: None,
            avatar: None,
            groups: Vec::new(),
        }
    }

    #[test]
    fn test_upsert_unchanged_profile_once_per_minute() {
        let cache = LastUpsert::default();
        let now = Instant::now();
        let person = profile();
        assert!(cache.write_if_due(&person, now, || Ok(true)).unwrap());
        let before = now + Duration::from_secs(59);
        assert!(!cache
            .write_if_due(&person, before, || panic!("early write"))
            .unwrap());
        let due = now + Duration::from_secs(60);
        assert!(cache.write_if_due(&person, due, || Ok(true)).unwrap());
    }

    #[test]
    fn test_upsert_changed_profile_immediately() {
        let cache = LastUpsert::default();
        let now = Instant::now();
        let mut person = profile();
        assert!(cache.write_if_due(&person, now, || Ok(true)).unwrap());
        person.display_name = "Ada L".into();
        assert!(cache.write_if_due(&person, now, || Ok(true)).unwrap());
        person.email = Some("ada@example.org".into());
        assert!(cache.write_if_due(&person, now, || Ok(true)).unwrap());
        person.avatar = Some("https://example.org/ada".into());
        assert!(cache.write_if_due(&person, now, || Ok(true)).unwrap());
        person.groups.push("editors".into());
        assert!(cache.write_if_due(&person, now, || Ok(true)).unwrap());
    }
}
