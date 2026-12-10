//! Starting a server: bind, start accepting and hand the rest to the background load.

use std::net::{IpAddr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use anyhow::{Context, Result};

use super::context::{BindInfo, PlanContext};
use super::context_hosted::Hosted;
use super::gate;
use super::hosted::config::{HostedConfig, IdentityMode};
use super::hosted::identity::{IdentityGate, IdentityLeases, KeyCache};
use super::loading::{self, CheckReadOnly, Install, Load};
use super::lock::Ownership;
use super::records::{schema, Records};
use super::router::PlanRouter;
use super::routes::RouteSpec;
use super::worker_owner::{Registration, Workers};
use super::{watch, ws, RunningServer, DEFAULT_PORT};
use crate::planning::runtime::RuntimePaths;
use crate::planning::watch::{OwnWrites, Watcher};
use crate::web_server::access::AccessPolicy;
use crate::web_server::auth::Auth;
use crate::web_server::limits::{Capacities, Limits};
use crate::web_server::listener::bind_listener;
use crate::web_server::{self, token, ServeConfig};

pub enum Mode {
    Solo,
    Hosted(Arc<HostedConfig>),
}

pub(crate) fn start_hosted(
    config: Arc<HostedConfig>,
    runtime: RuntimePaths,
    ownership: Arc<Ownership>,
    read_only: CheckReadOnly,
) -> Result<RunningServer> {
    start_owned(Launch {
        root: config.repository.clone(),
        host: config.listen.ip(),
        port: config.port_fixed.then_some(config.listen.port()),
        mode: Mode::Hosted(config),
        runtime,
        read_only,
        install: Box::new(super::routes::install_all),
        routes: super::routes::all_routes(),
        ownership,
    })
}

fn open_hosted(config: Arc<HostedConfig>, runtime: &RuntimePaths) -> Result<Hosted> {
    let keys = match &config.provider {
        Some(provider) if provider.mode == IdentityMode::Assertion => {
            let source = provider
                .key_source
                .as_ref()
                .context("missing assertion key source")?;
            Some(KeyCache::load(source).context("loading hosted identity keys")?)
        }
        _ => None,
    };
    let records = Records::open(&runtime.dir, &schema::all_parts())?;
    Ok(Hosted {
        gate: IdentityGate::new(&config, keys),
        leases: IdentityLeases::default(),
        records: Arc::new(records),
        config,
    })
}

/// Listener and project settings, plus the steps the load runs in the background.
pub(super) struct Launch {
    pub(super) mode: Mode,
    pub(super) runtime: RuntimePaths,
    pub(super) root: PathBuf,
    pub(super) host: IpAddr,
    pub(super) port: Option<u16>,
    pub(super) read_only: CheckReadOnly,
    pub(super) install: Install,
    pub(super) routes: Vec<RouteSpec>,
    pub(super) ownership: Arc<Ownership>,
}

fn prepare_context(
    mode: Mode,
    root: PathBuf,
    runtime: RuntimePaths,
    local: SocketAddr,
) -> Result<(Arc<PlanContext>, String)> {
    let (bind, token, hosted) = match mode {
        Mode::Solo => {
            let token = token::mint().context("failed to mint the loom plan access token")?;
            (BindInfo::new(local, &token), token, None)
        }
        Mode::Hosted(mut config) => {
            Arc::make_mut(&mut config).listen.set_port(local.port());
            let bind = BindInfo::hosted(local, &config);
            (bind, String::new(), Some(open_hosted(config, &runtime)?))
        }
    };
    let mut ctx = PlanContext::unloaded(root, runtime, bind, OwnWrites::default())?;
    match hosted {
        Some(hosted) => ctx.hosted = hosted.into(),
        // `loom plan` makes the runtime directory before it launches. [`super::start`] touches
        // none, so a server embedded without one keeps no chats.
        None if ctx.runtime().dir.is_dir() => ctx.open_solo_records()?,
        None => {}
    }
    Ok((Arc::new(ctx), token))
}

/// Bind, prepare authentication, and start accepting while the project loads.
pub(super) fn start_owned(launch: Launch) -> Result<RunningServer> {
    let listener = bind_listener(launch.host, launch.port, DEFAULT_PORT)?;
    let local = listener.local_addr()?;
    let (ctx, token) = prepare_context(launch.mode, launch.root, launch.runtime, local)?;
    let ownership = launch.ownership;
    let running = Arc::new(AtomicBool::new(true));
    let stop = Arc::new(AtomicBool::new(false));
    let workers = Workers::launch(
        listener,
        Arc::clone(&ownership),
        Arc::clone(&ctx),
        &running,
        &stop,
        |listener, registration| {
            let serve =
                spawn_accept_loop(listener, &ctx, launch.routes, &token, &running, &ownership)?;
            registration.accept(serve);
            let load = Load {
                read_only: launch.read_only,
                install: launch.install,
                running: Arc::clone(&running),
                stop: Arc::clone(&stop),
            };
            loading::spawn(&ctx, load, registration)
        },
    )?;
    Ok(RunningServer {
        local,
        token,
        ctx,
        running,
        stop,
        workers,
        ownership,
    })
}

pub(super) fn spawn_workers(
    ctx: &Arc<PlanContext>,
    watcher: Watcher,
    stop: &Arc<AtomicBool>,
    registration: &Registration,
) -> Result<()> {
    let (watcher, errors) = watch::spawn_watcher(Arc::clone(ctx), watcher, Arc::clone(stop))?;
    registration.background(watcher);
    let tick = watch::spawn_tick(Arc::clone(ctx), errors, Arc::clone(stop));
    let tick = tick.inspect_err(|_| stop.store(true, Ordering::SeqCst))?;
    registration.background(tick);
    Ok(())
}

fn spawn_accept_loop(
    listener: TcpListener,
    ctx: &Arc<PlanContext>,
    routes: Vec<RouteSpec>,
    token: &str,
    running: &Arc<AtomicBool>,
    ownership: &Arc<Ownership>,
) -> Result<JoinHandle<Result<()>>> {
    let local = listener.local_addr()?;
    let (policy, max_head_bytes, limits) = if ctx.is_hosted() {
        (
            AccessPolicy::hosted(),
            64 * 1024,
            Limits::with_capacities(ws::MAX_INBOUND_BYTES, Capacities::HOSTED_PLANNER),
        )
    } else {
        let auth = Auth::new(token.to_owned(), gate::access_cookie_name(local.port()));
        (
            AccessPolicy::new(local, Some(auth)),
            web_server::http::MAX_HEAD_BYTES,
            Limits::new(ws::MAX_INBOUND_BYTES),
        )
    };
    let config = ServeConfig {
        policy,
        limits,
        max_head_bytes,
        thread_name: "loom-plan-conn",
    };
    let router =
        Arc::new(PlanRouter::new(Arc::clone(ctx), routes).with_ownership(Arc::clone(ownership)));
    let running = Arc::clone(running);
    thread::Builder::new()
        .name("loom-plan-accept".into())
        .spawn(move || web_server::serve(listener, router, running, config))
        .context("cannot start the loom plan accept loop")
}

#[cfg(test)]
mod solo_contract_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::authoring::{Refusal, Take};
    use crate::plan_server::ids::{BrowserId, PublicId};
    use crate::plan_server::prereq::ReadOnly;
    use crate::plan_server::tests::support::project;
    use crate::plan_server::wire::server::{MissingPrereq, PrereqKind};
    use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};

    #[test]
    fn test_open_websocket_issues_person_cookie_for_bound_port() {
        use crate::plan_server::tests::support::{get, host, json_body, serve_hosted, skip, WAIT};
        use tungstenite::client::IntoClientRequest;

        if skip("test_open_websocket_issues_person_cookie_for_bound_port") {
            return;
        }
        let project = project();
        let mut config = HostedConfig::for_tests(project.path().to_owned());
        config.provider = None;
        config.listen.set_port(0);
        let server = serve_hosted(config);
        let port = server.local.port();
        let browser = BrowserId::mint().unwrap();
        let cookie = format!("{}={}", gate::browser_cookie_name(port), browser.as_str());
        let host = host(&server);
        let mut request = format!("ws://{host}/ws").into_client_request().unwrap();
        request
            .headers_mut()
            .insert("Cookie", cookie.parse().unwrap());
        request
            .headers_mut()
            .insert("Origin", format!("http://{host}").parse().unwrap());
        let stream = std::net::TcpStream::connect(server.local).unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        let (socket, response) = tungstenite::client(request, stream).unwrap();
        let set_cookie = response.headers()["Set-Cookie"].to_str().unwrap();
        let (pair, _) = set_cookie.split_once(';').unwrap();
        let id = pair
            .strip_prefix(&format!("loom_plan_visitor_{port}="))
            .unwrap();
        let me = get(&server, "/api/me", &format!("{cookie}; {pair}"));
        let records = server.ctx.hosted().unwrap().records.clone();
        let expected = crate::plan_server::hosted::identity::open::person_id(&records, id).unwrap();
        assert_eq!(json_body(&me)["person"]["id"], expected.0);
        assert!(!me.contains(id), "/api/me leaks the person cookie: {me}");
        drop(socket);
        let drains = server.ctx.shutdown().begin(|_| {});
        server.stop_when_drained(drains).unwrap();
    }

    #[test]
    fn test_hosted_authoring_when_claude_is_unavailable_and_stopping() {
        let project = project();
        let home = tempfile::tempdir().unwrap();
        let root = project.path().to_path_buf();
        let runtime = runtime_paths_under(home.path(), &root).unwrap();
        create_runtime_dir(&runtime).unwrap();
        let config = Arc::new(HostedConfig::for_tests(root.clone()));
        let local = config.listen;
        let (ctx, token) = prepare_context(Mode::Hosted(config), root, runtime, local).unwrap();
        assert!(token.is_empty());
        ctx.load_project(ReadOnly::from_problems(vec![MissingPrereq {
            what: PrereqKind::Tmux,
            message: "tmux is missing".into(),
            fix: "install tmux".into(),
        }]))
        .unwrap();
        let browser = BrowserId::mint().unwrap();
        let info = ctx.server_info(&browser, &PublicId::mint(), None, None);
        assert_eq!(info.read_only.len(), 1);
        assert_eq!(info.read_only[0].what, PrereqKind::Claude);
        assert!(info.read_only[0].fix.is_empty());
        assert!(ctx.acts_as_holder(&browser));
        assert_eq!(ctx.require_authoring(&browser, Take::TakeIfFree), Ok(()));
        assert!(!ctx.authoring().is_holder(&browser));
        assert_eq!(
            ctx.refuse_claude(),
            Err("Claude is not available on this planner. Contact your administrator.")
        );
        ctx.shutdown().mark_stopping();
        assert_eq!(ctx.refuse_claude(), Err("The planner is restarting"));
        assert_eq!(
            ctx.require_authoring(&browser, Take::TakeIfFree),
            Err(Refusal::Stopping)
        );
        assert_eq!(ctx.require_authoring(&browser, Take::HolderOnly), Ok(()));
    }
}
