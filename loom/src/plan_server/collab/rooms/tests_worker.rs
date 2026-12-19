use super::super::{
    records::*,
    test_host::{fixture, idle, seed, until, Driver},
};
use super::*;
use crate::plan_server::ids::BrowserId;

type Paused = (
    mpsc::Sender<Work>,
    mpsc::Receiver<()>,
    mpsc::Sender<()>,
    std::thread::JoinHandle<()>,
);

fn paused_worker(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>, store: Arc<Records>) -> Paused {
    let (committed, reserved) = mpsc::channel();
    let (release, proceed) = mpsc::channel();
    let worker = Worker {
        bridge: bridge.clone(),
        store,
        attribution: Default::default(),
        start: |_, _, _| anyhow::bail!("unexpected second session"),
        dirty: HashMap::new(),
        lists: Default::default(),
        sent_items: HashMap::new(),
        before_send: Some(Box::new(move || {
            committed.send(()).unwrap();
            proceed.recv_timeout(Duration::from_secs(5)).unwrap();
        })),
    };
    let (requests, rx) = mpsc::channel();
    let weak = Arc::downgrade(ctx);
    let thread = std::thread::spawn(move || worker.run(weak, rx, Default::default()));
    (requests, reserved, release, thread)
}

fn ada() -> Arc<Person> {
    Arc::new(Person {
        id: PersonId("ada".into()),
        display_name: "Ada".into(),
        email: None,
        avatar: None,
        groups: Vec::new(),
    })
}

#[test]
#[serial_test::serial]
fn test_stop_after_commit_before_send_withdraws_without_paste() -> Result<()> {
    let (tmp, ctx, bridge, host) = fixture()?;
    let _config = crate::user_config::redirect_user_config(tmp.path().join("config.toml"));
    let session = idle(&ctx, &bridge)?;
    let store = Records::of(&ctx).unwrap();
    let by = ada();
    let mut conn = ctx.conn_ctx(BrowserId::mint()?);
    conn.person = Some(by.clone());
    let _frames = ctx.hub().register(&conn);
    let row = seed(&store, &session, &by.id)?;
    room::join(&ctx, conn.id, &row.chat, &by);
    let (requests, reserved, release, thread) = paused_worker(&ctx, &bridge, store.clone());
    let (sent, delivery) = mpsc::channel();
    requests
        .send(Work::Deliver(row.chat.clone(), sent))
        .unwrap();
    reserved.recv_timeout(Duration::from_secs(5))?;
    let head = store.read(|db| queued(db, &row.chat))?.remove(0);
    assert_eq!(
        (head.state, head.bridge_item),
        (MessageState::WaitingForClaude, None)
    );
    let (stopped, result) = mpsc::channel();
    let stop = ChatCommand::Interrupt {
        chat: Some(row.chat.clone()),
        session: None,
        client_id: None,
    };
    requests
        .send(Work::Command(conn.id, by, stop, stopped))
        .unwrap();
    release.send(())?;
    delivery.recv_timeout(Duration::from_secs(5))??;
    result.recv_timeout(Duration::from_secs(5))??;
    drop(requests);
    thread.join().unwrap();
    let saved = store.read(|db| messages(db, &row.chat))?.remove(0);
    assert_eq!(saved.state, MessageState::Returned);
    assert!(saved.bridge_item.is_some());
    bridge.send(&session, "next".into(), vec![])?;
    let _driver = Driver::run(&bridge);
    until(|| !host.0.lock().unwrap().is_empty());
    assert_eq!(*host.0.lock().unwrap(), ["next"]);
    Ok(())
}

#[test]
#[serial_test::serial]
fn test_a_nickname_picked_after_joining_reaches_the_room() -> Result<()> {
    let (tmp, ctx, bridge, _host) = fixture()?;
    let _config = crate::user_config::redirect_user_config(tmp.path().join("config.toml"));
    let session = idle(&ctx, &bridge)?;
    let store = Records::of(&ctx).unwrap();
    // A first visit's socket joins before its person has picked a nickname.
    let unnamed = Person {
        id: PersonId("nick:ada".into()),
        display_name: String::new(),
        email: None,
        avatar: None,
        groups: Vec::new(),
    };
    let mut conn = ctx.conn_ctx(BrowserId::mint()?);
    conn.person = Some(Arc::new(unnamed.clone()));
    let _frames = ctx.hub().register(&conn);
    let row = seed(&store, &session, &unnamed.id)?;
    room::join(&ctx, conn.id, &row.chat, &unnamed);

    let named = Person {
        display_name: "Ada".into(),
        ..unnamed
    };
    room::profile_changed(&ctx, &named);
    let names: Vec<_> = room::people(&ctx, &row.chat)
        .into_iter()
        .map(|person| person.display_name)
        .collect();
    assert_eq!(names, ["Ada"]);
    Ok(())
}

/// The worker reads its stop flag at least every `STOP_POLL`. It slept until its one-second
/// tick, so joining it spent up to a third of the server's three-second stop budget.
#[test]
#[serial_test::serial]
fn test_stop_ends_an_idle_worker_within_a_poll() -> Result<()> {
    let (_tmp, ctx, bridge, _host) = fixture()?;
    let worker = Worker {
        bridge: bridge.clone(),
        store: Records::of(&ctx).unwrap(),
        attribution: Default::default(),
        start: |_, _, _| anyhow::bail!("unexpected session"),
        dirty: HashMap::new(),
        lists: Default::default(),
        sent_items: HashMap::new(),
        before_send: None,
    };
    let (_requests, rx) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let (weak, flag) = (Arc::downgrade(&ctx), Arc::clone(&stop));
    let thread = std::thread::spawn(move || worker.run(weak, rx, flag));
    // Let the worker park in its idle wait before the flag is set.
    std::thread::sleep(STOP_POLL);
    let stopped = Instant::now();
    stop.store(true, Ordering::Release);
    thread.join().expect("room worker panicked");
    let took = stopped.elapsed();
    assert!(
        took < STOP_POLL * 5,
        "the idle worker took {took:?} to stop"
    );
    Ok(())
}
