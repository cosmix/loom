use std::fs;
use std::path::Path;
use std::sync::Arc;

use tempfile::TempDir;

use super::*;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::docs::{AuthorSpan, Peer, Sent, Taps};
use crate::plan_server::wire::message::PlanMessage;

const A: &str = "product/f/a.md";

fn typist(docs: &LiveDocs, conn: u64, person: &str) -> Peer {
    let peer = Peer {
        conn: ConnId(conn),
        person: PersonId(person.into()),
    };
    docs.open(&peer, A).unwrap();
    peer
}

fn collision_on(person: &Peer) -> Merged {
    Merged {
        before: "Para one.\n".into(),
        after: "Para rewritten.\n".into(),
        spans: vec![AuthorSpan {
            len: 16,
            author: Author::Repository,
        }],
        collisions: vec![(5..14, vec![person.person.clone()])],
    }
}

fn notices(taps: &Taps, conn: ConnId) -> Vec<NoticeKind> {
    taps.sent(conn)
        .into_iter()
        .filter_map(|sent| match sent {
            Sent::Json(PlanMessage::LiveWriting(WritingMessage::Notice { notice, .. })) => {
                Some(notice)
            }
            _ => None,
        })
        .collect()
}

fn live(dir: &TempDir) -> (Arc<LiveDocs>, Arc<Taps>) {
    fs::create_dir_all(dir.path().join("doc/product/f")).unwrap();
    fs::write(dir.path().join("doc").join(A), "Para one.\n").unwrap();
    LiveDocs::tapped_for_tests(dir.path(), Arc::new(|_, _| Some(FeatureRole::Editor)))
}

#[test]
fn test_repository_change_notice_carries_the_time_after_the_merge() {
    let dir = TempDir::new().unwrap();
    let (docs, taps) = live(&dir);
    let (p, q) = (typist(&docs, 1, "p"), typist(&docs, 2, "q"));

    let started = unix_ms_now();
    changed(&docs, Path::new(A), collision_on(&p), &Author::Repository);
    let finished = unix_ms_now();

    let [NoticeKind::RepositoryChanged { merged_at_ms }] = notices(&taps, p.conn)[..] else {
        panic!(
            "p was not told the repository changed: {:?}",
            notices(&taps, p.conn)
        );
    };
    assert!((started..=finished).contains(&merged_at_ms));
    assert!(notices(&taps, q.conn).is_empty(), "q had no collision");
}

#[test]
fn test_claude_change_notice_names_the_turn_not_the_repository() {
    let dir = TempDir::new().unwrap();
    let (docs, taps) = live(&dir);
    let p = typist(&docs, 1, "p");
    let claude = Author::Claude {
        chat: "s1".into(),
        turn: "s1/t1".into(),
        asker: None,
    };

    changed(&docs, Path::new(A), collision_on(&p), &claude);

    assert_eq!(
        notices(&taps, p.conn),
        [NoticeKind::ClaudeChanged {
            turn: "s1/t1".into()
        }]
    );
}
