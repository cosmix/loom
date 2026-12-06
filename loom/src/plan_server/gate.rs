//! Section 12's checks for every `/api/*` request and every `/ws` upgrade, in order:
//! `Host`, exact `Origin` (every `POST` and WebSocket), the access cookie, the body's type and
//! length (before any body byte is read), then the route's role.

use std::fmt;
use std::net::SocketAddr;
use std::sync::Arc;

use super::authoring::{Refusal, Take};
use super::context::PlanContext;
use super::hosted::access::{gate_require, resolve, RouteAccess};
use super::hosted::admit::log_refusal;
use super::hosted::identity::Person;
use super::ids::BrowserId;
use super::request::QueryParams;
use super::routes::{BodyKind, Method, Role, RouteSpec};
use crate::fs::docs_root::DocsRoot;
use crate::web_server::access::AccessPolicy;
use crate::web_server::http::{parse_content_length, RequestHead, MAX_BODY_BYTES};
use crate::web_server::token;

/// The planning WebSocket's path.
pub const WS_PATH: &str = "/ws";

/// A request that passed the gate.
pub struct Admitted {
    pub browser: BrowserId,
    pub person: Option<Arc<Person>>,
    pub sign_out_url: Option<String>,
    pub set_cookies: Vec<String>,
    minted: bool,
}

/// Keep cookie values and identity details out of diagnostics.
impl fmt::Debug for Admitted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Admitted")
            .field("browser", &self.browser)
            .field("minted", &self.minted)
            .finish()
    }
}

impl Admitted {
    /// True when the request presented no browser cookie and the gate minted this id. Such an
    /// id is one-shot until the browser sends it back, so nothing records it.
    pub fn minted(&self) -> bool {
        self.minted
    }
}

/// Why the gate turned a request away: the status and the `{"error", "message"}` body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Denied {
    pub status: u16,
    pub code: &'static str,
    pub message: String,
}

fn denied(status: u16, code: &'static str, message: impl Into<String>) -> Denied {
    Denied {
        status,
        code,
        message: message.into(),
    }
}

/// The access cookie's name: `loom_plan_<port>`.
pub fn access_cookie_name(port: u16) -> String {
    format!("loom_plan_{port}")
}

/// The browser cookie's name: `loom_plan_browser_<port>`.
pub fn browser_cookie_name(port: u16) -> String {
    format!("loom_plan_browser_{port}")
}

/// A session cookie carrying `id`, with the bootstrap cookie's attributes.
pub fn browser_cookie(port: u16, id: &BrowserId) -> String {
    format!(
        "{}={}; Path=/; HttpOnly; SameSite=Strict",
        browser_cookie_name(port),
        id.as_str()
    )
}

/// The browser id the request's cookie carries, if it is well formed.
pub fn browser_of(head: &RequestHead, port: u16) -> Option<BrowserId> {
    token::cookie_token(head.cookie.as_deref(), &browser_cookie_name(port))
        .and_then(BrowserId::parse)
}

/// Whether `Origin` is byte-equal to `http://<Host>`. `required` refuses an absent one.
///
/// The dashboard's loopback rule accepts any loopback alias; section 12 forbids that here, so
/// the comparison is exact in every posture.
pub fn origin_matches(head: &RequestHead, required: bool) -> bool {
    match (head.origin.as_deref(), head.host.as_deref()) {
        (None, _) => !required,
        (Some(origin), Some(host)) => origin.strip_prefix("http://") == Some(host),
        (Some(_), None) => false,
    }
}

/// Run section 12's request checks: host, origin, access cookie and browser id. The route's own
/// body and role checks follow in [`check_route`], once the load has ended; `/ws` is recognised
/// by its path.
pub fn admit(
    head: &RequestHead,
    local: SocketAddr,
    policy: &AccessPolicy,
) -> Result<Admitted, Denied> {
    if !policy.host_allowed(local, head) {
        return Err(denied(403, "forbidden", "host not allowed"));
    }
    let websocket = head.path == WS_PATH;
    if (websocket || head.method == "POST") && !origin_matches(head, true) {
        return Err(denied(403, "forbidden", "origin not allowed"));
    }
    if policy.auth().is_none() || !policy.authenticated(head.cookie.as_deref()) {
        return Err(denied(
            401,
            "unauthenticated",
            "open the link loom plan printed",
        ));
    }
    identify(head, local.port(), websocket)
}

/// The checks of an admitted request against its route: the body's type and length, then the
/// role.
pub fn check_route(
    head: &RequestHead,
    ctx: &PlanContext,
    admitted: &Admitted,
    spec: &RouteSpec,
) -> Result<(), Denied> {
    if ctx.is_hosted() {
        return check_hosted_route(head, ctx, admitted, spec)
            .inspect_err(|d| log_refusal(head, d.status, d.code, admitted.person.as_deref()));
    }
    check_body(head, spec)?;
    check_role(ctx, admitted, spec.role)
}

fn check_hosted_route(
    head: &RequestHead,
    ctx: &PlanContext,
    admitted: &Admitted,
    spec: &RouteSpec,
) -> Result<(), Denied> {
    let person = admitted
        .person
        .as_deref()
        .ok_or_else(|| denied(401, "not_signed_in", "You are not signed in."))?;
    match spec.access {
        RouteAccess::SoloOnly => Err(denied(403, "hosted", "Not available on a hosted planner.")),
        RouteAccess::Open | RouteAccess::Handler => check_body(head, spec),
        RouteAccess::Feature { action, from } => {
            check_body(head, spec)?;
            let bad_target = || denied(400, "bad_target", "Invalid request target.");
            let query = QueryParams::parse(head.query.as_deref()).map_err(|_| bad_target())?;
            let docs_root = ctx
                .docs_root()
                .map_err(|error| denied(500, "docs_root", format!("{error:#}")))?;
            let target = resolve(&from, &head.path, &query, &docs_root)
                .or_else(|| standalone_comments(spec.path, &query, &docs_root))
                .ok_or_else(bad_target)?;
            gate_require(ctx, person, &target, action)
        }
    }
}

// Standalone comment reads carry an empty feature and a document path or page key.
fn standalone_comments(
    path: &str,
    query: &QueryParams,
    root: &DocsRoot,
) -> Option<super::hosted::access::Target> {
    use super::hosted::access::{Target, TargetFrom};
    if query.get("feature") != Some("") {
        return None;
    }
    match path {
        "/api/comments" => resolve(&TargetFrom::RepoDocQuery("doc"), path, query, root)
            .filter(|target| *target == Target::Standalone),
        "/api/comments/summary" => super::concept::PageKey::parse(query.get("summary")?)
            .filter(|key| key.feature().is_none())
            .map(|_| Target::Standalone),
        _ => None,
    }
}

/// The request's browser id. An HTTP request without a valid one gets a new id and a cookie;
/// a WebSocket without one is refused (the app calls `GET /api/server` first).
pub(super) fn identify(head: &RequestHead, port: u16, websocket: bool) -> Result<Admitted, Denied> {
    if let Some(browser) = browser_of(head, port) {
        return Ok(Admitted {
            browser,
            person: None,
            sign_out_url: None,
            set_cookies: Vec::new(),
            minted: false,
        });
    }
    if websocket {
        return Err(missing_browser_cookie());
    }
    let browser = BrowserId::mint().map_err(|error| {
        denied(
            500,
            "internal",
            format!("cannot mint a browser id: {error}"),
        )
    })?;
    let cookie = browser_cookie(port, &browser);
    Ok(Admitted {
        browser,
        person: None,
        sign_out_url: None,
        set_cookies: vec![cookie],
        minted: true,
    })
}

/// `Content-Type` and `Content-Length` of a `POST`, refused before the body is read.
fn check_body(head: &RequestHead, spec: &RouteSpec) -> Result<(), Denied> {
    if spec.method != Method::Post {
        return Ok(());
    }
    let length = content_length(head)?;
    let (accepted, limit) = match spec.body {
        BodyKind::None => (true, 0),
        BodyKind::Json => (is_json(head.content_type.as_deref()), MAX_BODY_BYTES),
        BodyKind::JsonUpTo { max } => (is_json(head.content_type.as_deref()), max),
        BodyKind::Text { max } => (is_utf8_text(head.content_type.as_deref()), max),
        BodyKind::Bytes { max, types } => {
            let media = media_type(head.content_type.as_deref());
            (types.contains(&media.as_str()), max)
        }
    };
    if !accepted {
        return Err(denied(
            415,
            "unsupported_media_type",
            "wrong Content-Type for this route",
        ));
    }
    if length > limit {
        return Err(denied(
            413,
            "too_large",
            format!("the body is over {limit} bytes"),
        ));
    }
    Ok(())
}

/// The declared body length; an absent header means no body.
pub(crate) fn content_length(head: &RequestHead) -> Result<usize, Denied> {
    match head.content_length.as_deref() {
        None => Ok(0),
        Some(raw) => parse_content_length(raw)
            .ok_or_else(|| denied(400, "bad_request", "invalid Content-Length")),
    }
}

/// A media type with its parameters, lowercased and without spaces.
fn normalized(content_type: Option<&str>) -> String {
    content_type
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase()
}

/// A `Content-Type` without its parameters, lowercased and trimmed: `image/PNG; q=1` is
/// `image/png`.
pub(crate) fn media_type(content_type: Option<&str>) -> String {
    let essence = content_type.unwrap_or("").split(';').next().unwrap_or("");
    essence.trim().to_ascii_lowercase()
}

fn is_json(content_type: Option<&str>) -> bool {
    matches!(
        normalized(content_type).as_str(),
        "application/json" | "application/json;charset=utf-8"
    )
}

fn is_utf8_text(content_type: Option<&str>) -> bool {
    normalized(content_type) == "text/plain;charset=utf-8"
}

fn missing_browser_cookie() -> Denied {
    denied(401, "unauthenticated", "the browser cookie is missing")
}

/// The route's role. A minted id may only reach viewer routes: it can never be the holder, and
/// taking authoring for an id no browser has stored would strand authoring on nobody (and record
/// a presence entry per cookie-less request), so it is refused like a cookie-less `/ws`.
fn check_role(ctx: &PlanContext, admitted: &Admitted, role: Role) -> Result<(), Denied> {
    let take = match role {
        Role::Viewer => return Ok(()),
        _ if admitted.minted() => return Err(missing_browser_cookie()),
        Role::Holder => Take::HolderOnly,
        Role::HolderOrTake => Take::TakeIfFree,
    };
    ctx.require_authoring(&admitted.browser, take)
        .map_err(|refusal| denied(403, refusal_code(&refusal), ctx.refusal_message(&refusal)))
}

fn refusal_code(refusal: &Refusal) -> &'static str {
    match refusal {
        Refusal::NotHolder { .. } => "not_holder",
        Refusal::NoHolder => "no_holder",
        Refusal::ReadOnlyMode => "read_only",
        Refusal::Stopping => "stopping",
    }
}
