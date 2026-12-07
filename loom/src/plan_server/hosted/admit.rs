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
use crate::plan_server::ids::ConnCtx;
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
    let cookie = match cookie {
        Some(cookie) => cookie,
        None => {
            // IdentityGate reads the person cookie at the configured port.
            let secure = hosted
                .config
                .public_url
                .as_ref()
                .is_some_and(|url| url.scheme() == "https");
            let (cookie, value) = open::mint_cookie(hosted.config.listen.port(), secure)?;
            admitted.set_cookies.push(value);
            cookie
        }
    };
    let id = open::person_id(&hosted.records, &cookie)?;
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

/// `conn` with its open visitor's stored profile, when that differs from the one the socket was
/// admitted with; `None` keeps `conn`.
///
/// On an open planner the nickname lives only in the people row: a first visit's socket opens
/// before its nickname is picked (an empty name) and a socket outlives every rename, so the
/// profile captured at the upgrade goes stale. A provider's profile comes from the upgrade's own
/// headers and stays as admitted.
pub(crate) fn with_current_profile(ctx: &PlanContext, conn: &ConnCtx) -> Option<ConnCtx> {
    let stored = stored_profile(ctx, conn.person.as_deref()?)?;
    Some(ConnCtx {
        person: Some(Arc::new(stored)),
        sign_out_url: conn.sign_out_url.clone(),
        id: conn.id,
        browser: conn.browser.clone(),
        public_id: conn.public_id.clone(),
    })
}

/// The profile stored for an open visitor when it differs from `admitted`, else `None`.
pub(crate) fn stored_profile(ctx: &PlanContext, admitted: &Person) -> Option<Person> {
    let hosted = ctx.hosted().filter(|h| h.config.provider.is_none())?;
    let stored = match people::get(&hosted.records, &admitted.id) {
        Ok(stored) => stored?,
        Err(error) => {
            tracing::warn!("could not read an open visitor's nickname: {error:#}");
            return None;
        }
    };
    (stored != *admitted).then_some(stored)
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
    use crate::plan_server::hosted::config::HostedConfig;
    use crate::plan_server::tests::support::{self, serve_hosted, set_cookies, status};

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

    /// The person cookie an open planner mints for a first `GET /api/server` from `host`.
    fn minted_person_cookie(public_url: Option<&str>, host: Option<&str>) -> String {
        let project = support::project();
        let mut config = HostedConfig::for_tests(project.path().to_path_buf());
        config.runtime_dir = Some(project.path().join("runtime"));
        config.provider = None;
        config.public_url = public_url.map(|url| url.parse().unwrap());
        let server = serve_hosted(config);
        let host = host.map_or_else(|| support::host(&server), str::to_owned);
        let raw = format!("GET /api/server HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
        let response = support::send(server.local, raw.as_bytes());
        server.stop().unwrap();
        assert_eq!(status(&response), 200, "{response}");
        let person = set_cookies(&response)
            .into_iter()
            .find(|cookie| cookie.starts_with("loom_plan_visitor_"));
        person.expect("a minted person cookie")
    }

    #[test]
    fn test_open_planner_person_cookie_is_secure_only_behind_https() {
        if support::skip("test_open_planner_person_cookie_is_secure_only_behind_https") {
            return;
        }
        let config = tempfile::tempdir().unwrap();
        let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
        let https = minted_person_cookie(Some("https://planner.example"), Some("planner.example"));
        assert!(https.ends_with("; Secure"), "{https}");
        let http = minted_person_cookie(Some("http://planner.example"), Some("planner.example"));
        assert!(!http.contains("Secure"), "{http}");
        let local = minted_person_cookie(None, None);
        assert!(!local.contains("Secure"), "{local}");
    }
}
