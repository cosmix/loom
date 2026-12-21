use std::path::Path;

use super::super::anchor::Anchor;
use super::super::threads;
use super::passage::{passage_check, same_passage};
use super::*;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::records::people;
use crate::plan_server::tests::support::{serve_hosted_with, skip};
use crate::plan_server::RunningServer;
use crate::test_git::{git, RepoBuilder};

const DOC: &str = "doc/product/alpha/index.md";

fn fixture(
    grants: &[(&str, FeatureRole)],
) -> Result<(RunningServer, Arc<Records>, Person, String)> {
    let server = serve_hosted_with("ada", grants);
    let root = server.ctx.root();
    RepoBuilder::default().no_seed().init_in(root);
    git(root, &["add", "--", DOC]);
    git(root, &["commit", "-qm", "Start the feature"]);
    let db = Records::of(&server.ctx).context("hosted records")?;
    let person = people::get(&db, &PersonId("ada".into()))?.context("signed in owner")?;
    let id = db.write(|tx| {
        let passage = threads::Passage {
            doc_path: DOC.into(),
            version: None,
            anchor: Anchor {
                quote: "alpha".into(),
                start: 2,
                end: 7,
            },
        };
        let new = threads::NewThread {
            feature: "alpha",
            doc_path: DOC,
            kind: records::ThreadKind::Passage,
            passages: &[passage],
            summary_id: None,
            summary_quote: None,
        };
        let (_, comment) = threads::start(tx, new, &person.id, FeatureRole::Owner, "Edit", "now")?;
        attach(tx, &comment, FeatureRole::Owner, "alpha", "replacement")?;
        tx.query_row(
            "SELECT id FROM suggestions WHERE comment = ?1",
            [comment],
            |r| r.get(0),
        )
        .context("read attached suggestion")
    })?;
    Ok((server, db, person, id))
}

#[test]
fn test_accept_two_deciders_apply_only_once() -> Result<()> {
    if skip("test_accept_two_deciders_apply_only_once") {
        return Ok(());
    }
    let (server, db, person, id) = fixture(&[("bea", FeatureRole::Editor)])?;
    let second = people::get(&db, &PersonId("bea".into()))?.context("second decider")?;
    let barrier = std::sync::Barrier::new(2);
    let decide = |actor: &Person| {
        barrier.wait();
        accept(&server.ctx, actor, &id, None, None)
    };
    let (a, b) = std::thread::scope(|s| {
        let first = s.spawn(|| decide(&person));
        (decide(&second), first.join().unwrap())
    });
    let results = [a?, b?];
    assert!(results.contains(&Outcome::Applied));
    assert!(results.contains(&Outcome::Answered));
    assert_eq!(
        current_text(&server.ctx, DOC)?.as_deref(),
        Some("# replacement\n")
    );
    let row = db.read(|c| records::suggestion(c, &id))?.unwrap();
    assert_eq!(row.state, Accepted);
    let winner = if results[0] == Outcome::Applied {
        second
    } else {
        person
    };
    assert_eq!(row.answered_by, Some(winner.id));
    assert!(row.version.is_some());
    assert_eq!(
        db.read(|c| records::thread(c, &row.thread))?.unwrap().state,
        records::ThreadState::Resolved
    );
    server.stop()?;
    Ok(())
}

// A decider that read the anchor before the follower pinned it must still claim the suggestion.
#[test]
fn test_claim_treats_only_a_version_pin_as_the_same_passage() {
    let read = AnchorRow {
        id: "a".into(),
        thread: "t".into(),
        feature: "alpha".into(),
        ord: 0,
        doc_key: DOC.into(),
        doc_path: DOC.into(),
        quote: "alpha".into(),
        anchor_start: 2,
        anchor_end: 7,
        anchor_version: None,
        placement: AnchorPlacement::Anchored,
    };
    let pinned = AnchorRow {
        anchor_version: Some("v1".into()),
        ..read.clone()
    };
    assert!(same_passage(&read, &read));
    assert!(same_passage(&pinned, &read));
    assert!(!same_passage(&read, &pinned));
    let moved = AnchorRow {
        anchor_start: 3,
        ..pinned.clone()
    };
    assert!(!same_passage(&moved, &read));
    let repinned = AnchorRow {
        anchor_version: Some("v2".into()),
        ..pinned.clone()
    };
    assert!(!same_passage(&repinned, &pinned));
    let removed = AnchorRow {
        placement: AnchorPlacement::PassageRemoved,
        ..pinned
    };
    assert!(!same_passage(&removed, &read));
}

#[test]
fn test_confirm_requires_the_text_from_the_latest_dialog() {
    let changed = Some(AcceptConfirm::Changed);
    assert_eq!(
        passage_check("new", "old", None, None, false),
        Some(super::changed("new", "old"))
    );
    assert_eq!(
        passage_check("newer", "old", Some("new"), changed, false),
        Some(super::changed("newer", "old"))
    );
    assert_eq!(
        passage_check("old", "old", Some("new"), changed, false),
        Some(super::changed("old", "old"))
    );
    assert_eq!(
        passage_check("newer", "old", Some("newer"), changed, false),
        None
    );
    assert!(passage_check(
        "new",
        "old",
        Some("new"),
        Some(AcceptConfirm::Invalid),
        false
    )
    .is_some());
}

#[test]
fn test_settle_interrupted_accept_only_if_replacement_survived() -> Result<()> {
    if skip("test_settle_interrupted_accept_only_if_replacement_survived") {
        return Ok(());
    }
    let (server, db, person, id) = fixture(&[])?;
    let ctx = &server.ctx;
    let live = ctx.services().live().unwrap();
    let path = Path::new("product/alpha/index.md");
    let version = live
        .versions
        .get()
        .unwrap()
        .pin_current(path, Author::Person(person.id.clone()))?;
    let now = Utc::now().to_rfc3339();
    let claim = || claim_interrupted_accept(&db, &person.id, &id, &version.0, &now);
    let row = || {
        db.read(|c| records::suggestion(c, &id))?
            .context("suggestion")
    };
    assert!(claim()?);
    settle(ctx, &live, &id)?;
    assert_eq!(row()?.state, Pending);
    assert!(claim()?);
    assert!(live
        .docs
        .replace_as(
            path,
            Author::Person(person.id.clone()),
            2..7,
            "alpha",
            "replacement"
        )?
        .is_some());
    settle(ctx, &live, &id)?;
    let row = row()?;
    assert_eq!(row.state, Accepted);
    assert_eq!(row.answered_by, Some(person.id));
    assert_ne!(row.version, Some(version.0));
    assert_eq!(
        db.read(|c| records::thread(c, &row.thread))?.unwrap().state,
        records::ThreadState::Resolved
    );
    server.stop()?;
    Ok(())
}

/// The decision becomes visible when it commits, so its inbox stamp is taken then, not at the
/// claim (which may predate a restart, or, as here, the replacement it waits for).
#[test]
fn test_settled_accept_is_stamped_at_commit() -> Result<()> {
    if skip("test_settled_accept_is_stamped_at_commit") {
        return Ok(());
    }
    let (server, db, person, id) = fixture(&[])?;
    let live = server.ctx.services().live().unwrap();
    let path = Path::new("product/alpha/index.md");
    let author = Author::Person(person.id.clone());
    let version = live
        .versions
        .get()
        .unwrap()
        .pin_current(path, author.clone())?;
    // Stamped after the comment follower started: its startup recovery settles claims stamped
    // before that, and settling this one first would leave nothing for the test to settle.
    let claimed = Utc::now().to_rfc3339();
    assert!(claim_interrupted_accept(
        &db, &person.id, &id, &version.0, &claimed
    )?);
    let replaced = live
        .docs
        .replace_as(path, author, 2..7, "alpha", "replacement")?;
    assert!(replaced.is_some());
    let before_commit = Utc::now();
    settle(&server.ctx, &live, &id)?;
    let row = db
        .read(|c| records::suggestion(c, &id))?
        .context("suggestion")?;
    assert_eq!(row.state, Accepted);
    let answered = row.answered_at.context("answered")?;
    assert!(chrono::DateTime::parse_from_rfc3339(&answered)? >= before_commit);
    server.stop()?;
    Ok(())
}

fn claim_interrupted_accept(
    db: &Records,
    person: &PersonId,
    id: &str,
    version: &str,
    now: &str,
) -> Result<bool> {
    db.write(|tx| {
        records::answer_suggestion(
            tx,
            id,
            Pending,
            Accepting,
            Some(person),
            Some(now),
            Some(version),
        )
    })
}

#[test]
fn test_accept_newer_edit_between_confirmations() -> Result<()> {
    if skip("test_accept_newer_edit_between_confirmations") {
        return Ok(());
    }
    let (server, _, person, id) = fixture(&[])?;
    let ctx = &server.ctx;
    let live = ctx.services().live().unwrap();
    let path = Path::new("product/alpha/index.md");
    let edit = |from: &str, to: &str| {
        live.docs
            .replace_as(path, Author::Person(person.id.clone()), 2..7, from, to)
    };
    assert!(edit("alpha", "first")?.is_some());
    assert_eq!(
        accept(ctx, &person, &id, None, None)?,
        changed("first", "alpha")
    );
    assert!(edit("first", "later")?.is_some());
    assert_eq!(
        accept(
            ctx,
            &person,
            &id,
            Some("first"),
            Some(AcceptConfirm::Changed)
        )?,
        changed("later", "alpha")
    );
    assert_eq!(current_text(ctx, DOC)?.as_deref(), Some("# later\n"));
    server.stop()?;
    Ok(())
}

/// Another person's edit between the read and the replacement moves the anchored passage and
/// leaves the same bytes at its stale range; the accept must edit the anchored passage only.
#[test]
fn test_accept_refuses_when_text_shifts_between_read_and_replace() -> Result<()> {
    if skip("test_accept_refuses_when_text_shifts_between_read_and_replace") {
        return Ok(());
    }
    let (server, db, person, id) = fixture(&[])?;
    let ctx = &server.ctx;
    let live = ctx.services().live().context("live documents")?;
    let row = db
        .read(|c| records::suggestion(c, &id))?
        .context("suggestion")?;
    let edit = passage::read_edit(ctx, &db, &row)?.context("anchored passage")?;
    assert_eq!(&edit.text[edit.range.clone()], "alpha");
    let shifted = format!("# alpha beta\n{}", edit.text);
    live.docs.apply_as(
        Path::new("product/alpha/index.md"),
        Author::Person(PersonId("bea".into())),
        &shifted,
    )?;
    let replaced = replace(ctx, &live, &row, &edit, &person.id)?;
    let text = current_text(ctx, DOC)?.context("document text")?;
    if replaced.is_some() {
        assert_eq!(text, "# alpha beta\n# replacement\n");
    } else {
        assert_eq!(text, shifted);
    }
    server.stop()?;
    Ok(())
}

#[test]
fn test_invalid_confirmation_keeps_changed_consent_scoped_to_person_and_text() -> Result<()> {
    let mut conn = rusqlite::Connection::open_in_memory()?;
    conn.execute_batch(records::SCHEMA.sql)?;
    let tx = conn.transaction()?;
    let ada = PersonId("ada".into());
    let bea = PersonId("bea".into());
    let consent = |person, value, grant| records::changed_consent(&tx, "s", person, value, grant);
    assert!(!consent(&ada, "changed", false)?);
    assert!(consent(&ada, "changed", true)?);
    assert!(consent(&ada, "changed", false)?);
    assert!(!consent(&bea, "changed", false)?);
    assert!(!consent(&ada, "changed again", false)?);
    Ok(())
}

#[test]
fn test_recover_deletion_checks_the_pre_edit_extent() {
    let placement = AnchorPlacement::Anchored;
    assert!(!holds(2..7, placement, "# alpha\n", "# alpha\n", ""));
    assert!(holds(2..7, placement, "# \n", "# alpha\n", ""));
    assert!(!holds(
        2..7,
        placement,
        "# alpha\nother",
        "# alpha\n",
        "alp"
    ));
}
