use super::*;
use crate::process::sandbox_probe::{loopback_bindable, skip_unless};

struct EmptyRouter;

impl Router for EmptyRouter {
    fn upgrade(&self, stream: TcpStream, _: &RequestHead, _: &ConnInfo<'_>) -> Option<TcpStream> {
        Some(stream)
    }

    fn handle(
        &self,
        _: &mut TcpStream,
        _: &RequestHead,
        _: Vec<u8>,
        _: &ConnInfo<'_>,
    ) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn zero_slots_still_waits_for_the_worker_resource_owner() {
    use crate::web_server::listener::rebind_when_released;

    if skip_unless(
        loopback_bindable(),
        "zero_slots_still_waits_for_the_worker_resource_owner",
        "loopback unavailable",
    ) {
        return;
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let local = listener.local_addr().unwrap();
    let shared = empty_server(listener, false);
    // The exact teardown interleaving: handle has returned and dropped its
    // Slot, but the connection thread still owns its Shared clone.
    let worker = Arc::clone(&shared);
    assert_eq!(shared.limits.connection_count(), 0);
    let error = drain_until(&shared, local, Instant::now()).unwrap_err();
    let pending = error.downcast_ref::<ShutdownPending>().unwrap();
    assert!(!pending.is_complete());
    assert!(TcpListener::bind(local).is_err());
    drop(worker);
    drain_until(&shared, local, Instant::now()).unwrap();
    drop(shared);
    assert!(pending.is_complete());
    rebind_when_released(local).expect("success releases the address");
}

#[test]
fn accept_loop_parks_in_poll_and_wakes_on_connect() {
    check_accept_stop("accept_loop_parks_in_poll_and_wakes_on_connect", true);
}

#[test]
fn accept_loop_stops_within_the_backstop_without_a_wake() {
    check_accept_stop(
        "accept_loop_stops_within_the_backstop_without_a_wake",
        false,
    );
}

fn check_accept_stop(test_name: &str, wake_listener: bool) {
    if skip_unless(loopback_bindable(), test_name, "loopback unavailable") {
        return;
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let local = listener.local_addr().unwrap();
    let shared = empty_server(listener, true);
    let worker_shared = Arc::clone(&shared);
    let (finished, stopped) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        accept_loop(&worker_shared);
        finished.send(()).unwrap();
    });

    thread::sleep(Duration::from_millis(600));
    let idle_returns = shared.idle_returns.load(Ordering::Relaxed);
    let stop_started = Instant::now();
    shared.running.store(false, Ordering::SeqCst);
    if wake_listener {
        wake(local);
    }
    // Scheduler delay cannot fail this: the bound is a multiple of the poll backstop.
    stopped
        .recv_timeout((ACCEPT_BACKSTOP * 3).saturating_sub(stop_started.elapsed()))
        .expect("accept loop exited within its stop budget");
    worker.join().unwrap();
    if wake_listener {
        // A poll timeout also stops the loop; only the wake makes poll report the listener readable.
        assert_eq!(
            shared.woken_stops.load(Ordering::Relaxed),
            1,
            "the stop was not triggered by the wake connection"
        );
        assert_eq!(
            shared.idle_returns.load(Ordering::Relaxed),
            idle_returns,
            "the wake connection or the stop made accept return WouldBlock"
        );
    }
}

fn empty_server(listener: TcpListener, running: bool) -> Arc<Shared> {
    let local = listener.local_addr().unwrap();
    Arc::new(Shared {
        listener,
        router: Arc::new(EmptyRouter),
        policy: AccessPolicy::new(local, None),
        limits: Limits::new(1024),
        running: Arc::new(AtomicBool::new(running)),
        max_head_bytes: http::MAX_HEAD_BYTES,
        thread_name: "resource-owner-test",
        idle_returns: AtomicUsize::new(0),
        woken_stops: AtomicUsize::new(0),
        completion: Completion(Arc::new(AtomicBool::new(false))),
    })
}
