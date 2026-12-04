use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyhow::{anyhow, Context, Result};

use super::deadline::{self, HOSTED_DEADLINE};
use crate::plan_server::authoring::Refusal;
use crate::plan_server::hosted::oplog::{self, OpEvent};
use crate::plan_server::request::ApiResponse;
use crate::plan_server::{lifecycle, shutdown, PlanContext, PlanMessage, RunningServer};
use crate::web_server::ShutdownPending;

pub(crate) struct SignalStop {
    pub(super) drains: JoinHandle<()>,
    pub(super) finished: Arc<AtomicBool>,
    pub(super) timer: Option<JoinHandle<()>>,
}

/// Install the handler before publishing the URL. The first signal can start the drains
/// while startup is still printing. A second signal aborts them and exits with status 130.
pub(crate) fn install_stop_handler(server: &RunningServer) -> Result<mpsc::Receiver<SignalStop>> {
    let (drains_tx, drains_rx) = mpsc::channel();
    let ctx = Arc::downgrade(&server.ctx);
    let on_first = move || {
        if let Some(ctx) = ctx.upgrade() {
            let finished = Arc::new(AtomicBool::new(false));
            let timer = arm_hosted_deadline(&ctx, Arc::clone(&finished));
            let drains = begin_shutdown(&ctx);
            drop(ctx);
            let _ = drains_tx.send(SignalStop {
                drains,
                finished,
                timer,
            });
        }
    };
    shutdown::install_signal_handler(
        server.ctx.shutdown_handle(),
        Box::new(on_first),
        std::process::exit,
    )
    .context("failed to install the Ctrl-C handler")?;
    Ok(drains_rx)
}

pub(super) fn arm_hosted_deadline(
    ctx: &PlanContext,
    finished: Arc<AtomicBool>,
) -> Option<JoinHandle<()>> {
    if !ctx.is_hosted() {
        return None;
    }
    let shutdown = ctx.shutdown_handle();
    let exit = Box::new(move |code| exit_after_abort(shutdown, code));
    Some(
        deadline::arm(HOSTED_DEADLINE, finished, exit).unwrap_or_else(|error| {
            oplog::emit(&OpEvent::Warning {
                message: format!("could not start the shutdown deadline thread: {error}"),
            });
            exit_after_abort(ctx.shutdown_handle(), 0)
        }),
    )
}

fn exit_after_abort(shutdown: Arc<shutdown::Shutdown>, code: i32) -> ! {
    if !abort_within(shutdown, Duration::from_secs(3)) {
        oplog::emit(&OpEvent::Warning {
            message: "shutdown abort did not finish within three seconds".into(),
        });
    }
    oplog::emit(&OpEvent::Stopped);
    std::process::exit(code);
}

pub(super) fn abort_within(shutdown: Arc<shutdown::Shutdown>, budget: Duration) -> bool {
    let (done, completion) = mpsc::channel();
    let helper = thread::Builder::new()
        .name("plan-shutdown-abort".into())
        .spawn(move || {
            shutdown.abort_all();
            let _ = done.send(());
        });
    helper.is_ok() && completion.recv_timeout(budget).is_ok()
}

/// Wait for a signal or the end of the accept loop.
pub(crate) fn serve_until_stopped(
    server: RunningServer,
    drains_rx: mpsc::Receiver<SignalStop>,
) -> Result<()> {
    loop {
        match drains_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(stop) => {
                let result = server.stop_when_drained(stop.drains);
                if let Some(timer) = stop.timer {
                    let result = wait_for_cleanup(result);
                    stop.finished.store(true, Ordering::Release);
                    timer.thread().unpark();
                    // If the deadline fired, its thread owns the final log entry and exit.
                    let _ = timer.join();
                    oplog::emit(&OpEvent::Stopped);
                    return result;
                }
                return result;
            }
            Err(RecvTimeoutError::Timeout) if server.is_serving() => {}
            Err(_) => return server.stop(),
        }
    }
}

fn wait_for_cleanup(result: Result<()>) -> Result<()> {
    let pending = result
        .as_ref()
        .err()
        .and_then(|e| e.downcast_ref::<ShutdownPending>());
    let Some(pending) = pending else {
        return result;
    };
    // stop() can return while the worker owner still holds the context and the lock.
    pending.wait(Duration::MAX);
    match pending.completion_error() {
        Some(error) => Err(anyhow!(error)),
        None => Ok(()),
    }
}

pub(super) fn drain_event(line: &str) -> OpEvent {
    if let Some(hook_and_step) = line.strip_prefix("abandoned: ") {
        OpEvent::Warning {
            message: format!("abandoned {hook_and_step}"),
        }
    } else {
        OpEvent::Note {
            message: line.replacen(": ", " ", 1),
        }
    }
}

pub(crate) fn stopping_response(ctx: &PlanContext) -> ApiResponse {
    if ctx.is_hosted() {
        ApiResponse::error(503, "stopping", &ctx.refusal_message(&Refusal::Stopping))
    } else {
        ApiResponse::error(503, "stopping", "the server is stopping")
    }
}

/// Tell every tab the server is stopping and drain registered shutdown hooks. The stopping
/// flag refuses new chats, turns and POSTs. WebSocket document updates and their worker
/// continue until exit. A turn ended by a drain carries `EndCause::Draining` and is
/// recorded as interrupted by a restart.
pub fn begin_shutdown(ctx: &PlanContext) -> JoinHandle<()> {
    let drains = if ctx.is_hosted() {
        begin_hosted(ctx.shutdown(), oplog::emit)
    } else {
        lifecycle::line("stopping; press Ctrl-C again to exit at once");
        ctx.shutdown().begin(lifecycle::line)
    };
    ctx.hub().broadcast(&PlanMessage::ServerStopping);
    drains
}

pub(super) fn begin_hosted(
    shutdown: &shutdown::Shutdown,
    emit: impl Fn(&OpEvent) + Send + Sync + 'static,
) -> JoinHandle<()> {
    shutdown.mark_stopping();
    emit(&OpEvent::Stopping);
    shutdown.begin(move |line| emit(&drain_event(line)))
}
