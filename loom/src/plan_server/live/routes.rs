use std::path::Path;

use serde::{Deserialize, Serialize};

use super::author::Author;
use super::disk::receipts::{self, Receipt};
use super::docs::LiveDocs;
use super::text::merge3::Merge3;
use super::versions;
use crate::plan_server::files::doc;
use crate::plan_server::hosted::access::{
    denied_response, AccessDenied, Action, RouteAccess, Target,
};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::records::Records;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};
use crate::plan_server::wire::live_writing::{unix_ms_now, NoticeRange};
use crate::planning::sections::normalized_hash;

pub(in crate::plan_server) fn routes() -> Vec<RouteSpec> {
    let mut routes = vec![RouteSpec {
        method: Method::Post,
        path: "/api/live/return",
        body: BodyKind::Bytes {
            max: 3 * 1024 * 1024,
            types: &["application/json"],
        },
        role: Role::Viewer,
        access: RouteAccess::Handler,
        handler: |req| doc::respond(return_draft(req)),
    }];
    routes.extend(versions::routes::routes());
    routes
}

#[derive(Deserialize)]
struct Draft {
    draft_id: String,
    path: String,
    base_hash: String,
    base_text: String,
    text: String,
}

#[derive(Serialize)]
struct Returned {
    overlaps: Vec<NoticeRange>,
    /// Unix milliseconds taken right after the merge emitted `BeforeMerge`; the version before
    /// the merge is `/api/history/compare?from=before_merge:<merged_at_ms>`. Without a merge
    /// (an unchanged draft) it is when the draft returned and `overlaps` is empty.
    merged_at_ms: u64,
}

fn return_draft(req: &ApiRequest<'_>) -> Result<Returned, ApiResponse> {
    let live = req
        .ctx
        .services()
        .live()
        .ok_or_else(|| denied_response(&AccessDenied::NotFound))?;
    let person = req.person.as_deref().ok_or_else(|| {
        ApiResponse::error(
            403,
            "forbidden",
            "Returning a draft requires a signed-in editor.",
        )
    })?;
    let draft: Draft = req.json()?;
    // A reload can return an already acknowledged draft after the document stops being editable.
    if draft.text == draft.base_text {
        return Ok(Returned {
            overlaps: vec![],
            merged_at_ms: unix_ms_now(),
        });
    }
    let rel = doc::checked_path(Some(&draft.path), &req.ctx.docs_root_or_respond()?)?;
    let db =
        Records::of(req.ctx).ok_or_else(|| internal(anyhow::anyhow!("missing records store")))?;
    live.drafts.with(&draft.draft_id, || {
        match receipts::lookup(&db, &draft.draft_id, &person.id).map_err(internal)? {
            Receipt::Applied {
                overlaps,
                merged_at_ms,
            } => {
                return Ok(Returned {
                    overlaps,
                    merged_at_ms,
                })
            }
            Receipt::AnotherPerson => {
                return Err(conflict("This draft belongs to another person."))
            }
            Receipt::Pending => {
                return Err(conflict("The outcome of an earlier return is unknown."))
            }
            Receipt::New => {}
        }
        validate(req, person, &rel, &draft)?;
        apply(&db, &live.docs, &person.id, &draft)
    })
}

fn validate(
    req: &ApiRequest<'_>,
    person: &Person,
    rel: &Path,
    draft: &Draft,
) -> Result<(), ApiResponse> {
    doc::discovered(req.ctx, rel)
        .map_err(|_| conflict("This document is no longer discovered."))?;
    if !doc::editable(&req.ctx.project(), rel) {
        return Err(conflict("This document is locked."));
    }
    let docs_root = req.ctx.docs_root_or_respond()?;
    req.ctx
        .access()
        .require(
            person,
            &Target::of_doc(rel, &docs_root),
            Action::EditDocuments,
            false,
        )
        .map_err(|denied| denied_response(&denied))?;
    if draft.base_hash != normalized_hash(&draft.base_text) {
        return Err(conflict(
            "The offline draft base hash does not match its text.",
        ));
    }
    Ok(())
}

fn apply(
    db: &Records,
    docs: &LiveDocs,
    person: &PersonId,
    draft: &Draft,
) -> Result<Returned, ApiResponse> {
    let id = &draft.draft_id;
    receipts::reserve(db, id, person, &draft.path).map_err(internal)?;
    let (merged, merged_at_ms) = docs
        .merge_offline(
            Path::new(&draft.path),
            Author::Person(person.clone()),
            &draft.base_text,
            &draft.text,
        )
        .map_err(|error| {
            if let Err(error) = receipts::cancel(db, id) {
                return internal(error);
            }
            conflict(&error.to_string())
        })?;
    let overlaps = notice_ranges(merged);
    receipts::record(db, id, &overlaps, merged_at_ms).map_err(internal)?;
    Ok(Returned {
        overlaps,
        merged_at_ms,
    })
}

// The browser anchors these ranges directly in a UTF-16 Y.Text after the next sync.
fn notice_ranges(merged: Merge3) -> Vec<NoticeRange> {
    let (mut byte, mut units) = (0, 0);
    merged
        .overlaps
        .into_iter()
        .map(|range| {
            let start = units + merged.text[byte..range.start].encode_utf16().count() as u32;
            byte = range.end;
            units = start + merged.text[range].encode_utf16().count() as u32;
            NoticeRange { start, end: units }
        })
        .collect()
}

fn conflict(message: &str) -> ApiResponse {
    ApiResponse::error(409, "conflict", message)
}

fn internal(error: anyhow::Error) -> ApiResponse {
    tracing::error!(%error, "offline receipt operation failed");
    ApiResponse::error(
        500,
        "internal",
        "Could not access the offline draft receipt.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::context::{BindInfo, PlanContext};
    use crate::plan_server::context_hosted::Hosted;
    use crate::plan_server::hosted::config::HostedConfig;
    use crate::plan_server::hosted::identity::IdentityGate;
    use crate::plan_server::ids::{BrowserId, PublicId};
    use crate::plan_server::live::{docs::LiveEvents, Live};
    use crate::plan_server::prereq::ReadOnly;
    use crate::plan_server::tests::support::{
        body, origin, post_as, project, request, send, serve_hosted_with, skip, status,
    };
    use crate::planning::runtime::runtime_paths_under;
    use crate::web_server::http::parse_head;
    use serde_json::{json, Value};
    use std::sync::{Arc, Barrier};
    use std::{fs, thread};

    #[test]
    fn test_return_unchanged_draft_for_locked_document() {
        let project = project();
        let root = project.path();
        let path = "plans/DONE-PLAN-old.md";
        let rel = Path::new("doc").join(path);
        let file = root.join(&rel);
        fs::create_dir(root.join("doc/plans")).unwrap();
        let current = "# Locked plan\n";
        fs::write(&file, current).unwrap();
        let ctx = return_context(root);
        let person = ada();
        let head = parse_head(b"POST /api/live/return HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap()
            .unwrap();
        let base = "# Previously saved\n";
        let draft = json!({
            "draft_id": "acknowledged", "path": path, "base_text": base,
            "base_hash": normalized_hash(base), "text": base,
        });
        let req = ApiRequest {
            ctx: &ctx,
            person: Some(person.clone()),
            sign_out_url: None,
            head: &head,
            browser: &BrowserId::mint().unwrap(),
            public_id: &PublicId::mint(),
            query: Default::default(),
            body: draft.to_string().into_bytes(),
        };
        assert!(doc::discovered(&ctx, &rel).is_ok());
        assert!(!doc::editable(&ctx.project(), &rel));
        let response = (routes()[0].handler)(&req);
        assert_eq!(response.status, 200, "{response:?}");
        let answer = serde_json::from_slice::<Value>(&response.body).unwrap();
        assert!(answer["merged_at_ms"].is_u64(), "{answer}");
        assert_eq!(
            answer,
            json!({ "overlaps": [], "merged_at_ms": answer["merged_at_ms"] })
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), current);
        let db = Records::of(&ctx).unwrap();
        assert!(matches!(
            receipts::lookup(&db, "acknowledged", &person.id).unwrap(),
            Receipt::New
        ));
    }

    fn ada() -> Arc<Person> {
        Arc::new(Person {
            id: PersonId("ada".into()),
            display_name: "Ada".into(),
            email: None,
            avatar: None,
            groups: vec![],
        })
    }

    fn return_context(root: &Path) -> Arc<PlanContext> {
        let config = HostedConfig::for_tests(root.to_path_buf());
        let ctx = PlanContext::unloaded(
            root.to_path_buf(),
            runtime_paths_under(root, root).unwrap(),
            BindInfo::hosted(config.listen, &config),
            Default::default(),
        )
        .unwrap();
        ctx.load_project(ReadOnly::from_problems(Vec::new()))
            .unwrap();
        let hosted = Hosted {
            gate: IdentityGate::new(&config, None),
            config: Arc::new(config),
            records: Arc::new(Records::open(root, &[receipts::SCHEMA]).unwrap()),
            leases: Default::default(),
        };
        assert!(ctx.hosted.set(hosted).is_ok());
        let ctx = Arc::new(ctx);
        let events = Arc::new(LiveEvents::default());
        assert!(ctx.services().set_live(Arc::new(Live {
            docs: Arc::new(LiveDocs::new(&ctx, events.clone())),
            events,
            presence: Default::default(),
            versions: Default::default(),
            presence_delivery: Default::default(),
            drafts: Default::default(),
        })));
        ctx
    }

    #[test]
    fn test_concurrent_closed_returns_apply_once_and_preserve_line_endings() {
        if skip("test_concurrent_closed_returns_apply_once_and_preserve_line_endings") {
            return;
        }
        let server = serve_hosted_with("ada", &[]);
        let path = "product/alpha/index.md";
        let file = server.ctx.root().join("doc").join(path);
        fs::write(&file, "😀 theirs\r\n").expect("seed closed file");
        let draft = json!({
            "draft_id": "closed", "path": path, "base_text": "😀 base\n",
            "base_hash": normalized_hash("😀 base\n"), "text": "😀 mine\n",
        })
        .to_string();
        let started = unix_ms_now();
        let (first, retry) = simultaneous(&server, &draft);
        let finished = unix_ms_now();
        assert_eq!(status(&first), 200, "{first}");
        assert_eq!(status(&retry), 200, "{retry}");
        assert_eq!(body(&first), body(&retry));
        let answer: Value = serde_json::from_str(body(&first)).expect("return JSON");
        assert_eq!(answer["overlaps"], json!([{ "start": 3, "end": 13 }]));
        let merged_at = answer["merged_at_ms"].as_u64().expect("merge time");
        assert!((started..=finished).contains(&merged_at), "{answer}");
        assert_eq!(
            fs::read_to_string(&file).expect("merged file"),
            "😀 theirsmine\r\n"
        );
        let other = post_as(
            &server,
            "bo",
            "/api/live/return",
            "application/json",
            &draft,
        );
        assert_eq!(status(&other), 409);
        let _ = server.stop();
    }

    fn simultaneous(server: &crate::plan_server::RunningServer, draft: &str) -> (String, String) {
        let raw = request(
            "POST",
            server,
            "/api/live/return",
            "",
            &[
                &origin(server),
                "X-Forwarded-User: ada",
                "X-Forwarded-Email: ada@example.com",
                "Content-Type: application/json",
            ],
            draft,
        );
        let addr = server.local;
        let start = Barrier::new(2);
        let submit = || {
            start.wait();
            send(addr, raw.as_bytes())
        };
        thread::scope(|scope| {
            let other = scope.spawn(submit);
            (submit(), other.join().expect("concurrent return"))
        })
    }
}
