//! Client messages arriving on a planning WebSocket.
//!
//! [`dispatch`] runs on the connection's own thread, between reads of its socket: a handler
//! must return quickly and hand long work to a thread of its own, or that tab stops receiving
//! frames. A frame that does not parse as a [`ClientMessage`] never gets here; the router
//! answers it with `Refused { command: "frame", .. }`.

use crate::fs::docs_root::DocsRoot;
use std::sync::Arc;

use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::check_command;
use crate::plan_server::hosted::admit::with_current_profile;
use crate::plan_server::ids::ConnCtx;
use crate::plan_server::wire::live::{LiveCommand, LiveMessage};
use crate::plan_server::wire::live_writing::WritingCommand;
use crate::plan_server::wire::message::{ClientMessage, PlanMessage};
use crate::plan_server::wire::review::ReviewMessage;
use crate::plan_server::wire::server::Refused;

/// Handle one client message from `conn`. One arm per [`ClientMessage`] variant. An open
/// visitor's message acts under their stored nickname, not the one their socket opened with.
pub fn dispatch(ctx: &Arc<PlanContext>, conn: &ConnCtx, msg: ClientMessage) {
    let current = with_current_profile(ctx, conn);
    let conn = current.as_ref().unwrap_or(conn);
    if ctx.is_hosted() {
        if let Err(reason) = check_command(ctx, conn, &msg) {
            refuse(ctx, conn, &msg, reason);
            return;
        }
    }
    match msg {
        ClientMessage::SetName { name } => {
            if ctx.is_hosted() {
                return;
            }
            ctx.presence().set_name(&conn.browser, &name);
            // The holder's name also appears in the authoring view.
            ctx.broadcast_people();
        }
        ClientMessage::Reading { path } => {
            match ctx.docs_root() {
                Ok(root) => ctx.presence().set_reading(conn.id, path, &root),
                // A docs root that cannot be resolved validates no path.
                Err(_) => ctx
                    .presence()
                    .set_reading(conn.id, None, &DocsRoot::default()),
            }
            ctx.broadcast_presence();
        }
        ClientMessage::Live(cmd) => crate::plan_server::live::dispatch(ctx, conn, cmd),
        ClientMessage::LiveWriting(cmd) => {
            crate::plan_server::live::dispatch_writing(ctx, conn, cmd)
        }
        ClientMessage::LivePresence(cmd) => {
            crate::plan_server::live::dispatch_presence(ctx, conn, cmd)
        }
        ClientMessage::Chat(cmd) => crate::plan_server::chat::dispatch(ctx, conn, cmd),
        ClientMessage::Review(cmd) => {
            crate::plan_server::review::commands::dispatch(ctx, conn, cmd)
        }
    }
}

fn refuse(ctx: &PlanContext, conn: &ConnCtx, msg: &ClientMessage, reason: String) {
    match msg {
        ClientMessage::Reading { .. } => {
            ctx.presence()
                .set_reading(conn.id, None, &DocsRoot::default())
        }
        ClientMessage::Chat(cmd) => crate::plan_server::chat::refuse(ctx, conn, cmd, reason),
        ClientMessage::Review(_) => ctx.hub().send_to_conn(
            conn.id,
            &PlanMessage::Review(ReviewMessage::Refused { reason }),
        ),
        ClientMessage::Live(LiveCommand::Open { path }) => ctx.hub().send_to_conn(
            conn.id,
            &PlanMessage::Live(LiveMessage::Refused {
                path: path.clone(),
                reason,
            }),
        ),
        ClientMessage::LiveWriting(WritingCommand::WriteNow { .. }) => ctx.hub().send_to_conn(
            conn.id,
            &PlanMessage::Refused(Refused {
                command: "write_now".into(),
                reason,
            }),
        ),
        ClientMessage::Live(LiveCommand::Close { .. }) | ClientMessage::SetName { .. } => {}
        ClientMessage::LivePresence(_) => ctx.hub().send_to_conn(
            conn.id,
            &PlanMessage::Refused(Refused {
                command: "live_presence".into(),
                reason,
            }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpStream;

    use tungstenite::{client::IntoClientRequest, Message};

    use crate::plan_server::gate::browser_cookie_name;
    use crate::plan_server::hosted::config::HostedConfig;
    use crate::plan_server::ids::BrowserId;
    use crate::plan_server::tests::support::{host, project, read_until, serve_hosted, skip, WAIT};

    #[test]
    fn test_hosted_presence_keeps_provider_name_after_set_name() {
        if skip("test_hosted_presence_keeps_provider_name_after_set_name") {
            return;
        }
        let project = project();
        let server = serve_hosted(HostedConfig::for_tests(project.path().to_owned()));
        let browser = BrowserId::mint().unwrap();
        let name = browser_cookie_name(server.local.port());
        let host = host(&server);
        let mut req = format!("ws://{host}/ws").into_client_request().unwrap();
        let headers = req.headers_mut();
        headers.insert("Origin", format!("http://{host}").parse().unwrap());
        headers.insert(
            "Cookie",
            format!("{name}={}", browser.as_str()).parse().unwrap(),
        );
        headers.insert("X-Forwarded-User", "ada".parse().unwrap());
        headers.insert("X-Forwarded-Preferred-Username", "Ada".parse().unwrap());
        let stream = TcpStream::connect(server.local).unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        let (mut socket, _) = tungstenite::client(req, stream).unwrap();
        read_until(&mut socket, "hello");
        socket
            .send(Message::text(r#"{"type":"set_name","name":"Bo"}"#))
            .unwrap();
        // The refusal confirms the server finished processing the preceding SetName.
        socket.send(Message::text("{}")).unwrap();
        read_until(&mut socket, "refused");
        assert_eq!(server.ctx.presence().name_of(&browser), "Ada");
        drop(socket);
        let drains = server.ctx.shutdown().begin(|_| {});
        server.stop_when_drained(drains).unwrap();
    }
}
