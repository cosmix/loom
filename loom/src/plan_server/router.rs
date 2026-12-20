//! The planning server's [`Router`]: `/ws` on the peeked head, then the token bootstrap, the
//! embedded app and the gated `/api/*` routes.

use std::io;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::context::PlanContext;
use super::gate::{self, Admitted, Denied, WS_PATH};
use super::hosted::admit::{admit_hosted, check_asset, LastUpsert};
use super::ids::{BrowserId, ConnCtx, PublicId};
use super::loading::{LoadState, LOAD_WAIT};
use super::operation::{self, stop::stopping_response};
use super::request::{self, ApiRequest, ApiResponse, QueryParams, REFERRER_POLICY};
use super::routes::{self, Lookup, Method, RouteSpec};
use super::wire::message::{ClientMessage, PlanMessage};
use super::wire::server::Refused;
use super::ws::{self, dispatch::dispatch, MAX_INBOUND_BYTES};
use crate::web_server::assets;
use crate::web_server::http::{self, RequestHead};
use crate::web_server::limits::{Lane, Slot};
use crate::web_server::{ConnInfo, Router};

/// The page every path outside `/api/`, `/assets/`, `/fonts/`, [`ROOT_FILES`] and `/ws` serves.
const APP_PAGE: &str = "plan.html";
/// Files `web/public` puts at the bundle's root that the app page links to.
const ROOT_FILES: &[&str] = &["/favicon-plan.svg"];
const NOT_EMBEDDED: &str = "planning assets are not embedded; build web/dist and rebuild loom";
const PLAIN: &str = "text/plain; charset=utf-8";

/// Routes one planning server's requests. The route table is fixed at start.
pub struct PlanRouter {
    ctx: Arc<PlanContext>,
    routes: Vec<RouteSpec>,
    last_upsert: LastUpsert,
    _ownership: Arc<super::lock::Ownership>,
}

impl PlanRouter {
    pub fn new(ctx: Arc<PlanContext>, routes: Vec<RouteSpec>) -> Self {
        PlanRouter {
            ctx,
            routes,
            last_upsert: LastUpsert::default(),
            _ownership: Arc::default(),
        }
    }

    pub(super) fn with_ownership(mut self, ownership: Arc<super::lock::Ownership>) -> Self {
        self._ownership = ownership;
        self
    }

    fn port(&self) -> u16 {
        self.ctx.bind().local.port()
    }

    fn admit(&self, head: &RequestHead, conn: &ConnInfo<'_>) -> Result<Admitted, ApiResponse> {
        match self.ctx.hosted() {
            Some(hosted) => admit_hosted(&self.ctx, hosted, &self.last_upsert, head, conn),
            None => gate::admit(head, conn.local, conn.policy).map_err(refusal),
        }
    }

    /// Admit and serve one `/ws` connection on the thread it arrived on.
    fn serve_websocket(&self, mut stream: TcpStream, peeked: &RequestHead, conn: &ConnInfo<'_>) {
        let admitted = match self.admit(peeked, conn) {
            Ok(admitted) => admitted,
            Err(response) => return response.write(&mut stream, peeked, &[]),
        };
        if !peeked.upgrade_websocket {
            let response =
                ApiResponse::error(400, "bad_request", "a WebSocket upgrade is required");
            return response.write(&mut stream, peeked, &[]);
        }
        // Held for the life of the connection, so open tabs cannot use up the slots that
        // ordinary requests draw on.
        let Some(_slot) = Slot::acquire(conn.limits, Lane::WebSocket) else {
            let response = ApiResponse::error(503, "busy", "too many open planning tabs");
            return response.write(&mut stream, peeked, &[]);
        };
        if stream.set_read_timeout(None).is_err() {
            return;
        }
        if let Err(response) = self.hold_until_loaded(conn) {
            return response.write(&mut stream, peeked, &[]);
        }
        let max_message_bytes = if self.ctx.is_hosted() {
            2 * super::files::doc::MAX_EDIT_BYTES
        } else {
            MAX_INBOUND_BYTES
        };
        let socket =
            match ws::conn::accept_admitted(stream, max_message_bytes, &admitted.set_cookies) {
                Ok(socket) => socket,
                Err(error) => {
                    tracing::debug!("planning WebSocket ended: {error}");
                    return;
                }
            };
        self.serve_socket(socket, admitted, conn.running);
    }

    fn serve_socket(
        &self,
        socket: tungstenite::WebSocket<TcpStream>,
        admitted: Admitted,
        running: &AtomicBool,
    ) {
        let ctx = &self.ctx;
        let on_message = |conn: &ConnCtx, msg: ClientMessage| dispatch(ctx, conn, msg);
        let on_bad_frame = |conn: &ConnCtx, reason: &str| {
            let refused = Refused {
                command: "frame".to_owned(),
                reason: reason.to_owned(),
            };
            ctx.hub()
                .send_to_conn(conn.id, &PlanMessage::Refused(refused));
        };
        let mut connection = ctx.conn_ctx(admitted.browser);
        connection.person = admitted.person;
        connection.sign_out_url = admitted.sign_out_url;
        ws::conn::serve_socket(
            socket,
            connection,
            ctx.hub(),
            MAX_INBOUND_BYTES,
            running,
            ws::conn::SocketCallbacks {
                on_message: &on_message,
                on_binary: &|conn, bytes| {
                    if ctx.is_hosted() {
                        crate::plan_server::live::on_binary(ctx, conn, bytes);
                    } else {
                        on_bad_frame(conn, "binary frames are not accepted");
                    }
                },
                on_bad_frame: &on_bad_frame,
            },
        );
    }

    /// `GET /?token=`: the right token sets both cookies and redirects to `/`; a wrong one is
    /// 403. False when the request is not a bootstrap (no `token` in the query).
    fn bootstrap(&self, stream: &mut TcpStream, head: &RequestHead, conn: &ConnInfo<'_>) -> bool {
        let Some(auth) = conn.policy.auth() else {
            return false;
        };
        let Some(exchanged) = auth.bootstrap_cookie(head.query.as_deref()) else {
            return false;
        };
        // A foreign Origin means this did not come from opening the printed link.
        let Some(access) = exchanged.filter(|_| gate::origin_matches(head, false)) else {
            let refusal = ApiResponse::text(403, PLAIN, "token not accepted");
            refusal.write(stream, head, &[]);
            return true;
        };
        let minted = match gate::browser_of(head, self.port()) {
            Some(_) => None,
            None => match BrowserId::mint() {
                Ok(id) => Some(gate::browser_cookie(self.port(), &id)),
                Err(error) => {
                    let message = format!("cannot mint a browser id: {error}");
                    ApiResponse::error(500, "internal", &message).write(stream, head, &[]);
                    return true;
                }
            },
        };
        let mut cookies = vec![access.as_str()];
        cookies.extend(minted.as_deref());
        if let Err(error) = http::write_redirect(stream, "/", &cookies, &[REFERRER_POLICY]) {
            tracing::debug!("planning bootstrap redirect failed: {error}");
        }
        true
    }

    /// Embedded `/assets/`, `/fonts/` and [`ROOT_FILES`] paths (404 if missing), or the app page
    /// otherwise.
    fn serve_static(&self, stream: &mut TcpStream, head: &RequestHead, conn: &ConnInfo<'_>) {
        let asset = head.path.starts_with("/assets/")
            || head.path.starts_with("/fonts/")
            || ROOT_FILES.contains(&head.path.as_str());
        let mut set_cookies = Vec::new();
        let mut policy = http::CONTENT_SECURITY_POLICY;
        if let Some(hosted) = self.ctx.hosted() {
            let result = if asset {
                check_asset(hosted, head, conn).map(|()| Vec::new())
            } else {
                admit_hosted(&self.ctx, hosted, &self.last_upsert, head, conn)
                    .map(|admitted| admitted.set_cookies)
            };
            set_cookies = match result {
                Ok(cookies) => cookies,
                Err(response) => return response.write(stream, head, &[]),
            };
            policy = http::HOSTED_CONTENT_SECURITY_POLICY;
        }
        let cookies: Vec<_> = set_cookies.iter().map(String::as_str).collect();
        if !matches!(head.method.as_str(), "GET" | "HEAD") {
            let response = ApiResponse::text(405, PLAIN, "GET required");
            return response.write(stream, head, &cookies);
        }
        if !self.ctx.is_hosted() && head.path == "/" && self.bootstrap(stream, head, conn) {
            return;
        }
        let (status, mime, body) = if asset {
            match assets::lookup(&head.path) {
                Some((body, mime)) => (200, mime, body),
                None => (404, PLAIN, b"not found".as_slice()),
            }
        } else {
            assets::page_response(assets::page(APP_PAGE), NOT_EMBEDDED)
        };
        request::write_response(stream, head, status, mime, body, &cookies, policy);
    }

    /// Gate, route and answer one `/api/*` request.
    fn serve_api(
        &self,
        stream: &mut TcpStream,
        head: &RequestHead,
        body: Vec<u8>,
        conn: &ConnInfo<'_>,
    ) {
        let lookup = routes::find(&self.routes, &head.method, &head.path);
        let spec = match lookup {
            Lookup::Found(spec) => Some(spec),
            Lookup::WrongMethod | Lookup::Missing => None,
        };
        let admitted = match self.admit(head, conn) {
            Ok(admitted) => admitted,
            Err(response) => return response.write(stream, head, &[]),
        };
        let cookies: Vec<_> = admitted.set_cookies.iter().map(String::as_str).collect();
        if let Err(response) = self.hold_until_loaded(conn) {
            return response.write(stream, head, &cookies);
        }
        // After the hold: the role check can take authoring, whose subscribers the load registers.
        if let Some(spec) = spec {
            if let Err(denial) = gate::check_route(head, &self.ctx, &admitted, spec) {
                let cookies = if self.ctx.is_hosted() {
                    cookies.as_slice()
                } else {
                    &[]
                };
                return refusal(denial).write(stream, head, cookies);
            }
        }
        let response = match lookup {
            Lookup::Found(spec) => self.call(stream, head, body, &admitted, spec, conn.running),
            Lookup::WrongMethod => {
                ApiResponse::error(405, "method_not_allowed", "wrong method for this route")
            }
            Lookup::Missing => ApiResponse::error(404, "not_found", "no such API route"),
        };
        response.write(stream, head, &cookies);
    }

    /// Hold an admitted request until the background load ends (`loading` says why). No handler
    /// or WebSocket runs before that, so none has to know a load exists.
    ///
    /// A held request keeps its connection slot for up to [`LOAD_WAIT`], so each takes one slot
    /// of [`Lane::Held`] as well, and a full lane answers `loading` at once. That keeps a
    /// reserve of connection slots for the page shell, which needs no load. The slot is
    /// released when the hold ends, before the request is served.
    fn hold_until_loaded(&self, conn: &ConnInfo<'_>) -> Result<(), ApiResponse> {
        let running = conn.running;
        let stopping = || self.ctx.is_stopping() || !running.load(Ordering::SeqCst);
        let loading = self.ctx.loading();
        let slot = match loading.state() {
            LoadState::Loading => match Slot::acquire(conn.limits, Lane::Held) {
                Some(slot) => Some(slot),
                None => return Err(still_loading()),
            },
            _ => None,
        };
        let state = loading.wait(LOAD_WAIT, stopping);
        drop(slot);
        match state {
            LoadState::Ready => Ok(()),
            // The terminal gets the message; this one has no host paths for a remote viewer.
            LoadState::Failed(_) => Err(ApiResponse::error(
                500,
                "load_failed",
                "the project could not be loaded; see the loom plan terminal",
            )),
            LoadState::Loading if stopping() => Err(stopping_response(&self.ctx)),
            LoadState::Loading => Err(still_loading()),
        }
    }

    fn call(
        &self,
        stream: &mut TcpStream,
        head: &RequestHead,
        prefix: Vec<u8>,
        admitted: &Admitted,
        spec: &RouteSpec,
        running: &AtomicBool,
    ) -> ApiResponse {
        let query = match QueryParams::parse(head.query.as_deref()) {
            Ok(query) => query,
            Err(response) => return response,
        };
        let body = match read_request_body(&self.ctx, stream, head, prefix, spec, running) {
            Ok(body) => body,
            Err(response) => return response,
        };
        // A minted browser id belongs to a request that presented no browser cookie; recording
        // it would add a permanent presence entry and a Viewer number per such request. Its
        // public id is a throwaway, the one every part of this response uses.
        let public_id = if admitted.minted() {
            PublicId::mint()
        } else {
            self.ctx.presence().public_id(&admitted.browser)
        };
        let request = ApiRequest {
            person: admitted.person.clone(),
            sign_out_url: admitted.sign_out_url.clone(),
            ctx: &self.ctx,
            head,
            browser: &admitted.browser,
            public_id: &public_id,
            query,
            body,
        };
        (spec.handler)(&request)
    }
}

/// The body of a `POST`, whose length the gate already checked; `GET` routes read none.
fn read_request_body(
    ctx: &PlanContext,
    stream: &mut TcpStream,
    head: &RequestHead,
    prefix: Vec<u8>,
    spec: &RouteSpec,
    running: &AtomicBool,
) -> Result<Vec<u8>, ApiResponse> {
    if spec.method != Method::Post {
        return Ok(Vec::new());
    }
    let length = gate::content_length(head)
        .map_err(|denial| ApiResponse::error(denial.status, denial.code, &denial.message))?;
    #[cfg(test)]
    ctx.body_read_began();
    request::read_body(stream, prefix, length, running).map_err(|error| {
        if running.load(Ordering::SeqCst) {
            ApiResponse::error(400, "bad_request", &format!("{error:#}"))
        } else {
            stopping_response(ctx)
        }
    })
}

fn still_loading() -> ApiResponse {
    ApiResponse::error(503, "loading", "the project is still loading; try again")
}

fn refusal(denial: Denied) -> ApiResponse {
    ApiResponse::error(denial.status, denial.code, &denial.message)
}

impl Router for PlanRouter {
    /// `/ws` needs its handshake bytes unread for `tungstenite`, so it is served here, on the
    /// peeked head. Everything else is handed back to be read.
    fn upgrade(
        &self,
        stream: TcpStream,
        peeked: &RequestHead,
        conn: &ConnInfo<'_>,
    ) -> Option<TcpStream> {
        if peeked.path != WS_PATH {
            return Some(stream);
        }
        self.serve_websocket(stream, peeked, conn);
        None
    }

    fn handle(
        &self,
        stream: &mut TcpStream,
        head: &RequestHead,
        body_prefix: Vec<u8>,
        conn: &ConnInfo<'_>,
    ) -> io::Result<()> {
        // Hosted mode answers /healthz and /readyz here before any gate.
        if let Some(response) = operation::health::answer(&self.ctx, head) {
            response.write(stream, head, &[]);
        } else if head.path == "/api" || head.path.starts_with("/api/") {
            self.serve_api(stream, head, body_prefix, conn);
        } else {
            self.serve_static(stream, head, conn);
        }
        Ok(())
    }
}
