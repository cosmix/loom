use super::*;
use crate::plan_server::hosted::identity::open::nickname_person;
use crate::plan_server::ids::PublicId;
use crate::plan_server::wire::chat::ChatFrame;

fn tab(id: u64, person: &PersonId, browser: &BrowserId) -> ConnCtx {
    ConnCtx {
        id: ConnId(id),
        browser: browser.clone(),
        public_id: PublicId::mint(),
        person: Some(Arc::new(nickname_person(person, &person.0).unwrap())),
        sign_out_url: None,
    }
}

#[test]
fn test_direct_frames_require_an_address_and_a_signed_in_recipient() {
    let dir = tempfile::tempdir().unwrap();
    let _config = crate::user_config::redirect_user_config(dir.path().join("config.toml"));
    let ctx = crate::plan_server::context::PlanContext::for_test(dir.path());
    let hub = ctx.hub();
    hub.set_filter(Arc::new(FrameFilter::new(&ctx)));
    let browser = BrowserId::mint().unwrap();
    let ada = tab(10, &PersonId("ada".into()), &browser);
    let anonymous = ctx.conn_ctx(browser.clone());
    let signed_in = hub.register(&ada);
    let unsigned = hub.register(&anonymous);
    let direct = PlanMessage::SignedOut;
    hub.broadcast(&direct);
    hub.send_to_others(&BrowserId::mint().unwrap(), &direct);
    assert_eq!(signed_in.try_recv(), Err(mpsc::TryRecvError::Empty));
    let other = hub.register(&tab(
        20,
        &PersonId("bo".into()),
        &BrowserId::mint().unwrap(),
    ));
    let returned = PlanMessage::Chat(Box::new(ChatFrame::QueueReturned {
        texts: vec!["private input".into()],
        cause: None,
    }));
    hub.send_to_browser(&browser, &returned);
    hub.send_to_holder(Some(&browser), &returned);
    for _ in 0..2 {
        assert_eq!(signed_in.try_recv().unwrap().as_str(), returned.to_frame());
    }
    assert_eq!(other.try_recv(), Err(mpsc::TryRecvError::Empty));
    hub.send_to_conn(ada.id, &direct);
    hub.send_to_conn(anonymous.id, &direct);
    assert_eq!(signed_in.try_recv().unwrap().as_str(), direct.to_frame());
    assert_eq!(unsigned.try_recv(), Err(mpsc::TryRecvError::Empty));
    hub.on_open(Box::new(|_| vec![PlanMessage::SignedOut]));
    assert_eq!(hub.open_frames(&ada), vec![Arc::new(direct.to_frame())]);
    assert!(hub.open_frames(&anonymous).is_empty());
}

#[test]
fn test_person_delivery_and_sign_out_across_browsers() {
    let hub = PlanHub::new();
    let ada = PersonId("ada".into());
    let bo = PersonId("bo".into());
    let browser = BrowserId::mint().unwrap();
    let a = hub.register(&tab(1, &ada, &browser));
    let b = hub.register(&tab(2, &ada, &BrowserId::mint().unwrap()));
    let c = hub.register(&tab(3, &bo, &browser));
    let msg = PlanMessage::PressureOptionsChanged;
    hub.send_to_person(&ada, &msg);
    for rx in [&a, &b] {
        assert_eq!(rx.try_recv().unwrap().as_str(), msg.to_frame());
    }
    hub.close_person(&ada);
    for rx in [&a, &b] {
        assert_eq!(
            rx.try_recv().unwrap().as_str(),
            PlanMessage::SignedOut.to_frame()
        );
        assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }
    assert_eq!(c.try_recv(), Err(mpsc::TryRecvError::Empty));
}

#[test]
fn test_sign_out_after_a_full_queue_drains() {
    let hub = PlanHub::new();
    let person = PersonId("ada".into());
    let browser = BrowserId::mint().unwrap();
    let (rx, signed_out_on_drain) = hub.register_socket(&tab(1, &person, &browser));
    for _ in 0..QUEUE_DEPTH {
        hub.broadcast(&PlanMessage::PressureOptionsChanged);
    }
    hub.close_person_browser(&person, &browser);
    assert_eq!(rx.try_iter().count(), QUEUE_DEPTH);
    assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert!(signed_out_on_drain.load(Ordering::Acquire));
}

#[test]
fn test_send_to_conns_reaches_exactly_the_set() {
    let hub = PlanHub::new();
    let browser = BrowserId::mint().unwrap();
    let ada = PersonId("ada".into());
    let tabs: Vec<_> = (1..=3)
        .map(|id| hub.register(&tab(id, &ada, &browser)))
        .collect();
    let msg = PlanMessage::PressureOptionsChanged;
    hub.send_to_conns(&HashSet::from([ConnId(1), ConnId(3), ConnId(9)]), &msg);
    assert_eq!(tabs[0].try_recv().unwrap().as_str(), msg.to_frame());
    assert_eq!(tabs[1].try_recv(), Err(mpsc::TryRecvError::Empty));
    assert_eq!(tabs[2].try_recv().unwrap().as_str(), msg.to_frame());
    hub.send_to_conns(&HashSet::new(), &msg);
    assert!(tabs.iter().all(|rx| rx.try_recv().is_err()));
}
