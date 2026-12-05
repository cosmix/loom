//! Contracts of the inbox stage's server side: which records raise which inbox items for whom,
//! how busy places group, how long read items stay, how waiting items close, and where a
//! person's last-seen baseline starts.
//!
//! Every scenario fills plan 1's store in a TempDir: role and level rows go straight into plan 1's
//! `role_grants`, `group_grants`, `role_log`, `levels` and `level_log` tables, collab rows through
//! the groundwork record functions.

use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, Transaction};
use tempfile::TempDir;

use super::derive::items_for;
use super::read::mark;
use super::seen::{changed, first_open, start_at_first_open};
use crate::plan_server::collab::comments::records::{
    insert_comment, insert_thread, CommentRow, Placement, ThreadKind, ThreadRow, ThreadState,
};
use crate::plan_server::collab::doc_key::doc_key;
use crate::plan_server::collab::inbox::records::seen as seen_rows_of;
use crate::plan_server::collab::reviews::records::{
    insert_answer, insert_request, withdraw, AnswerRow, RequestRow, Verdict, WithdrawReason,
};
use crate::plan_server::collab::rooms::records::{
    answer_prompt, insert_chat, insert_message, insert_prompt, insert_turn, update_turn,
    MessageState, NewChat, NewMessage, NewPrompt, NewTurn, PromptAnswer, TurnOutcome,
};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::versions::VersionId;
use crate::plan_server::records::schema::all_parts;
use crate::plan_server::records::Records;
use crate::plan_server::wire::inbox::{InboxItem, ItemKind, Place, WaitState};

const DAY: i64 = 86_400;

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-05T10:00:00Z")
        .expect("fixed now")
        .with_timezone(&Utc)
}

/// An RFC 3339 time `seconds` before now.
fn ago(seconds: i64) -> String {
    (now() - chrono::Duration::seconds(seconds)).to_rfc3339()
}

fn days(n: u64) -> Duration {
    Duration::from_secs(n * 86_400)
}

fn person(id: &str) -> PersonId {
    PersonId(id.to_string())
}

struct Store {
    _dir: TempDir,
    records: Records,
}

fn store() -> Store {
    let dir = tempfile::tempdir().expect("temp dir");
    let records = Records::open(dir.path(), &all_parts()).expect("open plan 1's store");
    Store { _dir: dir, records }
}

impl Store {
    fn write(&self, f: impl FnOnce(&Transaction<'_>) -> anyhow::Result<()>) {
        self.records.write(f).expect("write scenario records");
    }

    fn items(&self, id: &str, period: Duration, superowners: &[&str]) -> Vec<InboxItem> {
        let superowners: Vec<PersonId> = superowners.iter().map(|id| person(id)).collect();
        self.records
            .read(|conn| items_for(conn, &person(id), now(), period, &superowners))
            .expect("derive inbox items")
    }
}

fn kind_name(kind: &ItemKind) -> &'static str {
    match kind {
        ItemKind::Mention => "mention",
        ItemKind::Reply => "reply",
        ItemKind::ReviewRequest => "review_request",
        ItemKind::ReviewAnswer => "review_answer",
        ItemKind::UnrequestedAnswer => "unrequested_answer",
        ItemKind::RoleChange => "role_change",
        ItemKind::LevelChange => "level_change",
        ItemKind::Prompt => "prompt",
    }
}

fn wait_name(waiting: &Option<WaitState>) -> String {
    match waiting {
        None => "none".to_string(),
        Some(WaitState::Waiting) => "waiting".to_string(),
        Some(WaitState::Answered) => "answered".to_string(),
        Some(WaitState::Withdrawn) => "withdrawn".to_string(),
        Some(WaitState::AnsweredBy(by)) => format!("answered_by:{}", by.0),
        Some(WaitState::TurnStopped(by)) => format!("turn_stopped:{}", by.0),
        Some(WaitState::TurnEnded) => "turn_ended".to_string(),
    }
}

/// `kind/waiting` for each item, sorted, so a failed assertion shows the whole inbox.
fn summary(items: &[InboxItem]) -> Vec<String> {
    let mut names: Vec<String> = items
        .iter()
        .map(|item| format!("{}/{}", kind_name(&item.kind), wait_name(&item.waiting)))
        .collect();
    names.sort();
    names
}

fn of_kind<'a>(items: &'a [InboxItem], kind: &str) -> Vec<&'a InboxItem> {
    items
        .iter()
        .filter(|item| kind_name(&item.kind) == kind)
        .collect()
}

fn chat_of(item: &InboxItem) -> Option<&str> {
    match &item.place {
        Place::Chat { chat, .. } => Some(chat),
        _ => None,
    }
}

// ---- plan 1's role and level tables --------------------------------------------------------

fn grant(tx: &Transaction<'_>, feature: &str, id: &str, role: &str) -> anyhow::Result<()> {
    tx.execute(
        "INSERT INTO role_grants (feature, person_id, role, granted_by, granted_at)
         VALUES (?1, ?2, ?3, 'system', ?4)
         ON CONFLICT (feature, person_id) DO UPDATE SET role = excluded.role",
        params![feature, id, role, ago(90 * DAY)],
    )?;
    Ok(())
}

struct LogRow<'a> {
    feature: &'a str,
    actor: &'a str,
    subject_kind: &'a str,
    subject: &'a str,
    kind: &'a str,
    role: &'a str,
    invitee: Option<&'a str>,
}

fn role_log(tx: &Transaction<'_>, row: &LogRow<'_>) -> anyhow::Result<()> {
    tx.execute(
        "INSERT INTO role_log (feature, actor_id, subject_kind, subject, kind, role, at, invitee)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            row.feature,
            row.actor,
            row.subject_kind,
            row.subject,
            row.kind,
            row.role,
            ago(DAY),
            row.invitee
        ],
    )?;
    Ok(())
}

fn set_level(tx: &Transaction<'_>, id: &str, level: &str, actor: &str) -> anyhow::Result<()> {
    tx.execute(
        "INSERT INTO levels (person_id, level, set_by, set_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (person_id) DO UPDATE SET level = excluded.level",
        params![id, level, actor, ago(2 * DAY)],
    )?;
    tx.execute(
        "INSERT INTO level_log (subject, level, actor_id, at) VALUES (?1, ?2, ?3, ?4)",
        params![id, level, actor, ago(2 * DAY)],
    )?;
    Ok(())
}

fn add_person(tx: &Transaction<'_>, id: &str, name: &str, email: &str, groups: &str) {
    tx.execute(
        "INSERT INTO people (id, display_name, email, avatar, groups_json, first_seen, last_seen)
         VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?5)",
        params![id, name, email, groups, ago(90 * DAY)],
    )
    .expect("insert person");
}

// ---- collab records ------------------------------------------------------------------------

fn chat(tx: &Transaction<'_>, id: &str, feature: &str, by: &str) -> anyhow::Result<()> {
    insert_chat(
        tx,
        &NewChat {
            id: id.to_string(),
            feature: feature.to_string(),
            plan: None,
            name: format!("Chat {id}"),
            offer: None,
            started_by: person(by),
            started_at: ago(100 * DAY),
            start_client_id: None,
        },
    )?;
    Ok(())
}

/// A posted chat message in `chat` by `author` naming `mentioned`; returns its id.
fn say(
    tx: &Transaction<'_>,
    (chat, feature): (&str, &str),
    author: &str,
    text: &str,
    mentioned: &[&str],
    at: String,
) -> anyhow::Result<String> {
    let row = insert_message(
        tx,
        &NewMessage {
            chat: chat.to_string(),
            feature: feature.to_string(),
            author: person(author),
            client_id: format!("{chat}-{text}-{at}"),
            text: text.to_string(),
            attachments_json: "[]".to_string(),
            to_claude: false,
            mentions_json: serde_json::to_string(mentioned)?,
            note: None,
            state: MessageState::Posted,
            at,
        },
    )?;
    Ok(row.id)
}

fn thread(tx: &Transaction<'_>, id: &str, feature: &str, by: &str) -> anyhow::Result<()> {
    let path = format!("doc/product/{feature}/section_01.md");
    insert_thread(
        tx,
        &ThreadRow {
            id: id.to_string(),
            feature: feature.to_string(),
            doc_key: doc_key(Path::new(&path)),
            doc_path: path,
            kind: ThreadKind::Document,
            placement: Placement::Document,
            summary_id: None,
            summary_quote: None,
            state: ThreadState::Open,
            resolved_by: None,
            resolved_at: None,
            created_by: person(by),
            created_at: ago(3 * DAY),
            last_activity_at: ago(DAY),
        },
    )
}

fn comment(tx: &Transaction<'_>, id: &str, (thread, feature): (&str, &str), author: &str) {
    insert_comment(
        tx,
        &CommentRow {
            id: id.to_string(),
            thread: thread.to_string(),
            feature: feature.to_string(),
            author: person(author),
            body: format!("comment {id}"),
            mentions_json: "[]".to_string(),
            created_at: ago(2 * DAY),
            edited_at: None,
            deleted: false,
        },
    )
    .expect("insert comment");
}

fn doc_path(feature: &str, doc: &str) -> String {
    format!("doc/product/{feature}/{doc}.md")
}

fn request(tx: &Transaction<'_>, id: &str, (feature, doc): (&str, &str), by: &str, to: &str) {
    let path = doc_path(feature, doc);
    insert_request(
        tx,
        &RequestRow {
            id: id.to_string(),
            feature: feature.to_string(),
            doc_key: doc_key(Path::new(&path)),
            doc_path: path,
            reviewer: person(to),
            requested_by: person(by),
            note: None,
            requested_at: ago(3 * DAY),
            withdrawn_at: None,
            withdrawn_by: None,
            withdrawn_reason: None,
        },
    )
    .expect("insert review request");
}

fn answer(
    tx: &Transaction<'_>,
    (feature, doc): (&str, &str),
    reviewer: &str,
    request: Option<&str>,
    verdict: Verdict,
) {
    let path = doc_path(feature, doc);
    insert_answer(
        tx,
        &AnswerRow {
            id: format!(
                "answer-{feature}-{reviewer}-{doc}-{}",
                request.unwrap_or("none")
            ),
            feature: feature.to_string(),
            doc_key: doc_key(Path::new(&path)),
            doc_path: path,
            reviewer: person(reviewer),
            request: request.map(str::to_string),
            verdict,
            note: None,
            thread: None,
            version: "version-1".to_string(),
            answered_at: ago(DAY),
            versions_json: "[]".to_string(),
            client_id: None,
        },
    )
    .expect("insert review answer");
}

/// A chat with one running turn asked by `asker` holding an open prompt; `raised` sets
/// `raised_at` (the asker's presence lapsed with the prompt open).
fn prompt(tx: &Transaction<'_>, id: &str, feature: &str, asker: &str, raised: bool) {
    let chat_id = format!("chat-{id}");
    let turn = format!("turn-{id}");
    chat(tx, &chat_id, feature, asker).expect("insert prompt chat");
    let message = say(tx, (&chat_id, feature), asker, "run it", &[], ago(DAY)).expect("ask");
    insert_turn(
        tx,
        &NewTurn {
            id: turn.clone(),
            chat: chat_id.clone(),
            feature: feature.to_string(),
            asker: person(asker),
            message,
            started_at: ago(DAY),
            outcome: TurnOutcome::Running,
            items_json: "[]".to_string(),
            turn_key: None,
        },
    )
    .expect("insert turn");
    insert_prompt(
        tx,
        &NewPrompt {
            id: id.to_string(),
            chat: chat_id,
            feature: feature.to_string(),
            turn,
            asker: person(asker),
            tool: "Bash".to_string(),
            card_json: "{}".to_string(),
            opened_at: ago(DAY),
        },
    )
    .expect("insert prompt");
    if raised {
        tx.execute(
            "UPDATE chat_prompts SET raised_at = ?2 WHERE id = ?1",
            params![id, ago(DAY - 60)],
        )
        .expect("raise prompt");
    }
}

// ---- items-follow-the-event-table ----------------------------------------------------------

fn event_table_records(tx: &Transaction<'_>) -> anyhow::Result<()> {
    for (id, role) in [
        ("o", "owner"),
        ("o2", "owner"),
        ("a", "editor"),
        ("b", "editor"),
        ("c", "commenter"),
    ] {
        grant(tx, "f", id, role)?;
    }
    set_level(tx, "s", "superowner", "system")?;
    chat(tx, "chat-k", "f", "a")?;
    say(tx, ("chat-k", "f"), "a", "hello b", &["b"], ago(DAY))?;
    thread(tx, "thread-b", "f", "b")?;
    comment(tx, "comment-b", ("thread-b", "f"), "b");
    comment(tx, "comment-c", ("thread-b", "f"), "c");
    request(tx, "request-a-open", ("f", "one"), "o", "a");
    request(tx, "request-a-answered", ("f", "two"), "o", "a");
    answer(
        tx,
        ("f", "two"),
        "a",
        Some("request-a-answered"),
        Verdict::Approve,
    );
    answer(tx, ("f", "one"), "c", None, Verdict::Changes);
    role_log(
        tx,
        &LogRow {
            feature: "f",
            actor: "o",
            subject_kind: "person",
            subject: "c",
            kind: "granted",
            role: "commenter",
            invitee: None,
        },
    )?;
    prompt(tx, "prompt-raised", "f", "b", true);
    prompt(tx, "prompt-present", "f", "b", false);
    Ok(())
}

fn assert_kinds(items: &[InboxItem], expected: &[&str], who: &str) {
    let mut expected: Vec<&str> = expected.to_vec();
    expected.sort_unstable();
    let mut kinds: Vec<&str> = items.iter().map(|item| kind_name(&item.kind)).collect();
    kinds.sort_unstable();
    assert_eq!(kinds, expected, "{who}'s inbox: {:?}", summary(items));
}

fn assert_event_table_for_f(store: &Store) {
    let b = store.items("b", days(30), &["s"]);
    assert_kinds(&b, &["mention", "prompt", "reply"], "b");
    let prompt = of_kind(&b, "prompt");
    assert_eq!(
        wait_name(&prompt[0].waiting),
        "waiting",
        "b's raised prompt waits"
    );
    let a = store.items("a", days(30), &["s"]);
    let waiting: Vec<_> = of_kind(&a, "review_request")
        .into_iter()
        .filter(|item| wait_name(&item.waiting) == "waiting")
        .collect();
    assert_eq!(
        waiting.len(),
        1,
        "a's open review request: {:?}",
        summary(&a)
    );
    let o = store.items("o", days(30), &["s"]);
    assert_kinds(&o, &["review_answer", "unrequested_answer"], "o");
    let o2 = store.items("o2", days(30), &["s"]);
    assert_kinds(&o2, &["unrequested_answer"], "o2");
    assert_kinds(&store.items("s", days(30), &["s"]), &[], "superowner s");
    let c = store.items("c", days(30), &["s"]);
    assert_kinds(&c, &["role_change"], "c");
    assert_eq!(c[0].actor, Some(person("o")), "c's role change names o");
    assert_eq!(
        c[0].excerpt, "commenter",
        "the excerpt is the role after it"
    );
}

#[test]
fn items_follow_the_event_table() {
    let store = store();
    store.write(event_table_records);
    assert_event_table_for_f(&store);
    store.write(|tx| {
        grant(tx, "g", "c", "commenter")?;
        answer(tx, ("g", "one"), "c", None, Verdict::Approve);
        Ok(())
    });
    let s = store.items("s", days(30), &["s"]);
    assert_kinds(&s, &["unrequested_answer"], "s once g has no owner grant");
    assert_eq!(s[0].feature.as_deref(), Some("g"));
    let o = store.items("o", days(30), &["s"]);
    assert_kinds(
        &o,
        &["review_answer", "unrequested_answer"],
        "o after g's answer",
    );
}

// ---- own-actions-never-reach-your-inbox ----------------------------------------------------

#[test]
fn own_actions_never_reach_your_inbox() {
    let store = store();
    store.write(|tx| {
        grant(tx, "f", "a", "owner")?;
        chat(tx, "chat-a", "f", "a")?;
        say(tx, ("chat-a", "f"), "a", "note to me", &["a"], ago(DAY))?;
        thread(tx, "thread-a", "f", "a")?;
        comment(tx, "comment-a1", ("thread-a", "f"), "a");
        comment(tx, "comment-a2", ("thread-a", "f"), "a");
        request(tx, "request-self", ("f", "one"), "a", "a");
        Ok(())
    });
    let a = store.items("a", days(30), &[]);
    assert_kinds(&a, &[], "a after acting alone");
}

// ---- role-and-level-items-reach-only-their-person ------------------------------------------

fn role_rows(tx: &Transaction<'_>) -> anyhow::Result<()> {
    let row = |feature, actor, subject_kind, subject, kind, role, invitee| LogRow {
        feature,
        actor,
        subject_kind,
        subject,
        kind,
        role,
        invitee,
    };
    role_log(
        tx,
        &row("f", "o", "person", "b", "role_changed", "viewer", None),
    )?;
    tx.execute(
        "INSERT INTO group_grants (feature, group_name, role, granted_by, granted_at)
         VALUES ('f', 'design', 'commenter', 'o', ?1)",
        [ago(DAY)],
    )?;
    role_log(
        tx,
        &row("f", "o", "group", "design", "granted", "commenter", None),
    )?;
    role_log(
        tx,
        &row("g", "b", "person", "b", "role_changed", "viewer", None),
    )?;
    let invitee = Some("k@example.com");
    role_log(
        tx,
        &row("f", "o", "person", "k", "granted", "editor", invitee),
    )?;
    Ok(())
}

fn role_and_level_records(tx: &Transaction<'_>) -> anyhow::Result<()> {
    add_person(tx, "b", "Bea", "b@example.com", "[]");
    add_person(tx, "k", "Kim", "k@example.com", "[]");
    add_person(tx, "d", "Dev", "d@example.com", r#"["design"]"#);
    grant(tx, "f", "o", "owner")?;
    grant(tx, "f", "b", "editor")?;
    grant(tx, "g", "b", "editor")?;
    chat(tx, "chat-f", "f", "a")?;
    say(tx, ("chat-f", "f"), "a", "look b", &["b"], ago(3 * DAY))?;
    grant(tx, "f", "b", "viewer")?;
    grant(tx, "g", "b", "viewer")?;
    grant(tx, "f", "k", "editor")?;
    role_rows(tx)?;
    set_level(tx, "s", "superowner", "system")?;
    set_level(tx, "b", "owner", "s")?;
    Ok(())
}

#[test]
fn role_and_level_items_reach_only_their_person() {
    let store = store();
    store.write(role_and_level_records);
    let b = store.items("b", days(30), &["s"]);
    assert_kinds(&b, &["level_change", "mention", "role_change"], "b");
    assert!(b.iter().all(|item| item.feature.as_deref() != Some("g")));
    let mention = of_kind(&b, "mention")[0];
    assert_eq!(
        mention.feature.as_deref(),
        Some("f"),
        "the lowered b keeps f's mention"
    );
    let role = of_kind(&b, "role_change")[0];
    assert_eq!(role.feature.as_deref(), Some("f"));
    assert_eq!(role.actor, Some(person("o")));
    assert_eq!(
        role.excerpt, "viewer",
        "the excerpt is the role after the change"
    );
    let level = of_kind(&b, "level_change")[0];
    assert_eq!(level.feature, None, "a level change is planner-wide");
    assert!(
        matches!(level.place, Place::People),
        "a level change opens People"
    );
    assert_eq!(level.actor, Some(person("s")));
    assert_eq!(level.excerpt, "owner", "the excerpt is the level after it");
    let k = store.items("k", days(30), &["s"]);
    assert_kinds(&k, &["role_change"], "k after claiming the pending grant");
    assert_eq!(k[0].feature.as_deref(), Some("f"));
    assert_eq!(k[0].count, 1, "the claimed grant is one event");
    assert_kinds(
        &store.items("d", days(30), &["s"]),
        &[],
        "d in group design",
    );
    assert_kinds(
        &store.items("s", days(30), &["s"]),
        &[],
        "s after the first raise",
    );
}

// ---- busy-places-group-into-one-item -------------------------------------------------------

#[test]
fn busy_places_group_into_one_item() {
    let store = store();
    store.write(|tx| {
        grant(tx, "f", "a", "editor")?;
        grant(tx, "f", "b", "editor")?;
        chat(tx, "chat-k", "f", "a")?;
        chat(tx, "chat-m", "f", "a")?;
        for (n, text) in ["first", "second", "third", "fourth"].iter().enumerate() {
            let at = ago(DAY - 60 * (n as i64 + 1));
            say(tx, ("chat-k", "f"), "a", text, &["b"], at)?;
        }
        say(tx, ("chat-m", "f"), "a", "over here", &["b"], ago(DAY))?;
        Ok(())
    });
    let b = store.items("b", days(30), &[]);
    assert_kinds(&b, &["mention", "mention"], "b with two busy chats");
    let k = b.iter().find(|item| chat_of(item) == Some("chat-k"));
    let k = k.expect("one item for chat k");
    assert_eq!(k.count, 4, "four mentions in chat k group into one item");
    assert_eq!(k.excerpt, "fourth", "the group shows the latest excerpt");
    let m = b.iter().find(|item| chat_of(item) == Some("chat-m"));
    assert_eq!(m.expect("one item for chat m").count, 1);

    let long = format!("{}é{}", "x".repeat(199), "y".repeat(100));
    assert_eq!(long.chars().count(), 300);
    store.write(|tx| {
        chat(tx, "chat-n", "f", "a")?;
        say(tx, ("chat-n", "f"), "a", &long, &["b"], ago(DAY))?;
        Ok(())
    });
    let b = store.items("b", days(30), &[]);
    let n = b.iter().find(|item| chat_of(item) == Some("chat-n"));
    let excerpt = &n.expect("one item for chat n").excerpt;
    assert!(!excerpt.is_empty(), "the long mention has an excerpt");
    assert!(
        excerpt.chars().count() <= 200,
        "{} chars",
        excerpt.chars().count()
    );
    assert!(
        excerpt.starts_with("xxxxxxxxxx"),
        "the excerpt is the text's start"
    );
}

// ---- read-items-leave-after-the-period-unread-stay -----------------------------------------

fn read_period_records(tx: &Transaction<'_>) -> anyhow::Result<()> {
    grant(tx, "f", "a", "editor")?;
    grant(tx, "f", "b", "editor")?;
    grant(tx, "f", "o", "owner")?;
    for (id, at) in [
        ("chat-8", ago(10 * DAY)),
        ("chat-6", ago(10 * DAY)),
        ("chat-60", ago(60 * DAY)),
    ] {
        chat(tx, id, "f", "a")?;
        say(tx, (id, "f"), "a", id, &["b"], at)?;
    }
    request(tx, "request-b", ("f", "one"), "o", "b");
    Ok(())
}

fn mark_at(store: &Store, key: &str, read: bool, at: DateTime<Utc>) {
    store
        .records
        .write(|tx| mark(tx, &person("b"), &[key.to_string()], read, at))
        .expect("mark inbox item");
}

fn key_where(items: &[InboxItem], pick: impl Fn(&InboxItem) -> bool) -> String {
    items
        .iter()
        .find(|item| pick(item))
        .map(|item| item.key.clone())
        .unwrap_or_else(|| panic!("no such item in {:?}", summary(items)))
}

#[test]
fn read_items_leave_after_the_period_unread_stay() {
    let store = store();
    store.write(read_period_records);
    let all = store.items("b", days(7), &[]);
    assert_eq!(
        all.len(),
        4,
        "every item before any read: {:?}",
        summary(&all)
    );
    let in_chat = |chat: &'static str| move |item: &InboxItem| chat_of(item) == Some(chat);
    let k8 = key_where(&all, in_chat("chat-8"));
    let k6 = key_where(&all, in_chat("chat-6"));
    let review = key_where(&all, |item| kind_name(&item.kind) == "review_request");
    mark_at(&store, &k8, true, now() - chrono::Duration::days(8));
    mark_at(&store, &k6, true, now() - chrono::Duration::days(6));
    mark_at(&store, &review, true, now() - chrono::Duration::days(9));

    let items = store.items("b", days(7), &[]);
    let keys: Vec<&str> = items.iter().map(|item| item.key.as_str()).collect();
    assert!(
        !keys.contains(&k8.as_str()),
        "read 8 days ago, gone after 7"
    );
    let six = items
        .iter()
        .find(|item| item.key == k6)
        .expect("read 6 days ago stays");
    assert!(!six.unread, "the 6-day item is read");
    let old = items.iter().find(|item| chat_of(item) == Some("chat-60"));
    assert!(old.expect("the 60-day unread item stays").unread);
    let waiting = items.iter().find(|item| item.key == review);
    let waiting = waiting.expect("the waiting review request stays though read 9 days ago");
    assert_eq!(wait_name(&waiting.waiting), "waiting");
    assert_eq!(items.len(), 3, "{:?}", summary(&items));

    mark_at(&store, &k6, false, now());
    let items = store.items("b", days(7), &[]);
    let six = items
        .iter()
        .find(|item| item.key == k6)
        .expect("the 6-day item stays");
    assert!(six.unread, "mark with read false makes it unread again");
}

// ---- waiting-items-close-with-their-outcome ------------------------------------------------

fn close_prompt(tx: &Transaction<'_>, id: &str, outcome: (PromptAnswer, Option<&str>)) {
    let by = outcome.1.map(person);
    answer_prompt(tx, id, outcome.0, by.as_ref(), None, &ago(60)).expect("close prompt");
}

fn waiting_records(tx: &Transaction<'_>) -> anyhow::Result<()> {
    for (id, role) in [
        ("o", "owner"),
        ("a", "editor"),
        ("b", "editor"),
        ("e", "editor"),
    ] {
        grant(tx, "f", id, role)?;
    }
    grant(tx, "f", "v", "editor")?;
    request(tx, "request-answered", ("f", "one"), "o", "a");
    answer(
        tx,
        ("f", "one"),
        "a",
        Some("request-answered"),
        Verdict::Approve,
    );
    request(tx, "request-withdrawn", ("f", "two"), "o", "a");
    withdraw(
        tx,
        "request-withdrawn",
        Some(&person("o")),
        WithdrawReason::Owner,
        &ago(60),
    )?;
    request(tx, "request-open", ("f", "three"), "o", "a");
    prompt(tx, "prompt-answered", "f", "b", true);
    close_prompt(tx, "prompt-answered", (PromptAnswer::Allowed, Some("e")));
    prompt(tx, "prompt-stopped", "f", "b", true);
    let stopped_by = person("v");
    let stop = (TurnOutcome::Stopped, Some(ago(60)), Some(&stopped_by));
    update_turn(
        tx,
        "turn-prompt-stopped",
        stop.0,
        stop.1.as_deref(),
        stop.2,
        "[]",
    )?;
    close_prompt(tx, "prompt-stopped", (PromptAnswer::Stopped, Some("v")));
    prompt(tx, "prompt-ended", "f", "b", true);
    let end = (TurnOutcome::Finished, Some(ago(60)));
    update_turn(tx, "turn-prompt-ended", end.0, end.1.as_deref(), None, "[]")?;
    close_prompt(tx, "prompt-ended", (PromptAnswer::TurnEnded, None));
    Ok(())
}

#[test]
fn waiting_items_close_with_their_outcome() {
    let store = store();
    store.write(waiting_records);
    let a = store.items("a", days(30), &[]);
    let mut requests: Vec<String> = of_kind(&a, "review_request")
        .iter()
        .map(|item| wait_name(&item.waiting))
        .collect();
    requests.sort();
    assert_eq!(
        requests,
        ["answered", "waiting", "withdrawn"],
        "a's review requests close with their outcome: {:?}",
        summary(&a)
    );
    let b = store.items("b", days(30), &[]);
    let mut prompts: Vec<String> = of_kind(&b, "prompt")
        .iter()
        .map(|item| wait_name(&item.waiting))
        .collect();
    prompts.sort();
    assert_eq!(
        prompts,
        ["answered_by:e", "turn_ended", "turn_stopped:v"],
        "b's prompts close with their outcome: {:?}",
        summary(&b)
    );
}

// ---- last-seen-starts-at-first-open --------------------------------------------------------

type Doc = (String, String, VersionId);

fn doc(key: &str, path: &str, version: &str) -> Doc {
    (
        key.to_string(),
        path.to_string(),
        VersionId(version.to_string()),
    )
}

fn changed_for(store: &Store, id: &str, feature: &str, current: &[Doc]) -> Vec<String> {
    let mut keys = store
        .records
        .read(|conn: &Connection| changed(conn, &person(id), feature, current))
        .expect("compute changed documents");
    keys.sort();
    keys
}

fn open_first(store: &Store, id: &str, feature: &str) -> bool {
    store
        .records
        .write(|tx| first_open(tx, &person(id), feature, now()))
        .expect("first open")
}

fn start(store: &Store, id: &str, feature: &str, docs: &[Doc]) {
    store
        .records
        .write(|tx| start_at_first_open(tx, &person(id), feature, docs, now()))
        .expect("start at first open");
}

fn seen_rows(store: &Store, id: &str, feature: &str) -> Vec<(String, String)> {
    let rows = store
        .records
        .read(|conn| seen_rows_of(conn, &person(id), feature));
    let rows = rows.expect("read last-seen rows");
    rows.into_iter()
        .map(|row| (row.doc_key, row.version))
        .collect()
}

/// b's first start of f keeps its versions; a changed or added document is listed.
fn assert_changed_since_start(store: &Store) {
    start(
        store,
        "b",
        "f",
        &[doc("k1", "p1", "v1"), doc("k2", "p2", "v2")],
    );
    let now_docs = [
        doc("k1", "p1", "v1"),
        doc("k2", "p2", "v3"),
        doc("k3", "p3", "v4"),
    ];
    assert_eq!(changed_for(store, "b", "f", &now_docs), ["k2", "k3"]);
    let after_removal = changed_for(store, "b", "f", &[doc("k2", "p2", "v2")]);
    assert_eq!(after_removal, ["k1"], "a removed document is listed");
}

/// The first open of a feature without documents still marks it opened.
fn assert_empty_feature_first_open(store: &Store) {
    assert!(
        open_first(store, "b", "e"),
        "b's first open of the empty feature e"
    );
    assert!(
        seen_rows(store, "b", "e").is_empty(),
        "no last_seen row for e"
    );
    assert!(
        !open_first(store, "b", "e"),
        "the marker remembers e's first open"
    );
    let created = changed_for(store, "b", "e", &[doc("k5", "p5", "v5")]);
    assert_eq!(
        created,
        ["k5"],
        "e's first document after the first open is new"
    );
}

/// A later start keeps the first baseline; a person who never opened f sees everything.
fn assert_later_start_and_fresh_person(store: &Store) {
    start(store, "b", "f", &[doc("k1", "p1", "v9")]);
    let k1: Vec<_> = seen_rows(store, "b", "f")
        .into_iter()
        .filter(|(key, _)| key == "k1")
        .collect();
    assert_eq!(
        k1,
        [("k1".to_string(), "v1".to_string())],
        "a later start keeps v1"
    );

    let fresh = changed_for(
        store,
        "c",
        "f",
        &[doc("k1", "p1", "v1"), doc("k2", "p2", "v2")],
    );
    assert_eq!(
        fresh,
        ["k1", "k2"],
        "a person who never opened f sees every document"
    );
}

#[test]
fn last_seen_starts_at_first_open() {
    let store = store();
    assert!(open_first(&store, "b", "f"), "b's first open of f");
    assert!(
        !open_first(&store, "b", "f"),
        "a second open is not the first"
    );
    assert_changed_since_start(&store);
    assert_empty_feature_first_open(&store);
    assert_later_start_and_fresh_person(&store);
}
