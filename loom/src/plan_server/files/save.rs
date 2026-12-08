//! File-mode saves use optimistic hashes and share validation with review restores.

use std::path::Path;

use super::doc::{editable, lock_view, MAX_EDIT_BYTES};
use super::validate::{is_plan_file, validate_plan};
use crate::fs::docs_root::DocsRoot;
use crate::fs::safe_replace::replace_no_follow;
use crate::plan_server::authoring::{Refusal, Take};
use crate::plan_server::context::PlanContext;
use crate::plan_server::ids::BrowserId;
use crate::plan_server::live::{author::Author, docs::SaveAs};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::files::{LockView, SaveResult, ValidationView};
use crate::planning::discover::read_doc;
use crate::planning::kinds::{feature_dir_name, is_feature_name};
use crate::planning::paths::{check_relpath_syntax, symlink_component};
use crate::planning::sections::normalized_hash;

/// One save. `path` is relative to `doc/` (a caller holding a repo-relative path converts it
/// with `wire::paths::to_doc_rel`); `opened_hash` is the `normalized_hash` of the text the
/// editor opened; `force` is "Save with errors".
#[derive(Debug, Clone, Copy)]
pub struct SaveRequest<'a> {
    pub path: &'a str,
    pub text: &'a str,
    pub opened_hash: &'a str,
    pub force: bool,
}

/// What a save that passed every refusal check did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    /// Written; `validation` is set for a plan file.
    Saved {
        hash: String,
        validation: Option<ValidationView>,
    },
    /// The file changed since the editor opened it; nothing was written.
    Conflict {
        current_text: String,
        current_hash: String,
    },
    /// The plan has validation errors and the save was not forced; nothing was written.
    Invalid { validation: ValidationView },
}

/// Why a save was refused before any write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveRefusal {
    Authoring(Refusal),
    Path(String),
    NotFound,
    NotEditable(LockView),
    TooLarge,
    Symlink,
    Io(String),
}

/// Save `req` for `browser`. A save never creates a file.
pub fn save_document(
    ctx: &PlanContext,
    browser: &BrowserId,
    req: SaveRequest<'_>,
) -> Result<SaveOutcome, SaveRefusal> {
    // Review and trace supply generated text and only a browser id.
    save_with_author(ctx, browser, req, Author::Repository)
}

/// [`save_document`] for a route whose gate has already settled authoring
/// (`Role::HolderOrTake`): it refuses a browser another holder displaced, and a server that is
/// stopping, and takes nothing.
pub(crate) fn save_gated(
    ctx: &PlanContext,
    browser: &BrowserId,
    req: SaveRequest<'_>,
) -> Result<SaveOutcome, SaveRefusal> {
    save(ctx, browser, req, Author::Repository, Take::HolderOnly)
}

pub(crate) fn save_with_author(
    ctx: &PlanContext,
    browser: &BrowserId,
    req: SaveRequest<'_>,
    author: Author,
) -> Result<SaveOutcome, SaveRefusal> {
    save(ctx, browser, req, author, Take::TakeIfFree)
}

fn save(
    ctx: &PlanContext,
    browser: &BrowserId,
    req: SaveRequest<'_>,
    author: Author,
    take: Take,
) -> Result<SaveOutcome, SaveRefusal> {
    check_authoring(ctx, browser)?;
    let docs_root = ctx
        .docs_root()
        .map_err(|error| SaveRefusal::Path(format!("{error:#}")))?;
    let rel = check_relpath_syntax(req.path, &docs_root)
        .map_err(|error| SaveRefusal::Path(error.to_string()))?;
    let root = ctx.root();
    check_editable(ctx, &rel, &docs_root)?;
    check_no_symlink(root, &rel)?;
    if req.text.len() > MAX_EDIT_BYTES {
        return Err(SaveRefusal::TooLarge);
    }
    // Pressure and amendment writers use this stable lock across replacement.
    let _plan_lock = crate::fs::locking::lock_plan(&root.join(&rel))
        .map_err(|error| SaveRefusal::Io(format!("{error:#}")))?;
    // Re-read now: the stored text may trail the watcher.
    let current = read_doc(root, &rel).map_err(|error| SaveRefusal::Io(format!("{error:#}")))?;
    if current.len() > MAX_EDIT_BYTES {
        return Err(SaveRefusal::TooLarge);
    }
    // A hosted save compares against the live text, which a locked disk writer (the sort) may
    // have outrun. A gated caller built its text from a disk read, so the disk must still match.
    if !ctx.is_hosted() || take == Take::HolderOnly {
        let current_hash = normalized_hash(&current);
        if current_hash != req.opened_hash {
            return Ok(SaveOutcome::Conflict {
                current_text: current,
                current_hash,
            });
        }
    }
    let validation = is_plan_file(&rel, &docs_root).then(|| validate_plan(root, &rel, req.text));
    if let Some(validation) = validation.as_ref().filter(|v| !v.valid && !req.force) {
        let validation = validation.clone();
        return Ok(SaveOutcome::Invalid { validation });
    }
    settle_authoring(ctx, browser, take)?;
    if ctx.is_hosted() {
        return save_live(ctx, req, author, validation);
    }
    write_solo(ctx, &rel, req.text, validation)
}

fn write_solo(
    ctx: &PlanContext,
    rel: &Path,
    text: &str,
    validation: Option<ValidationView>,
) -> Result<SaveOutcome, SaveRefusal> {
    replace_no_follow(ctx.root(), rel, text.as_bytes())
        .map_err(|error| SaveRefusal::Io(format!("{error:#}")))?;
    if let Some(texts) = ctx.services().text_store() {
        texts.refresh_path(ctx.root(), rel);
    }
    Ok(SaveOutcome::Saved {
        hash: normalized_hash(text),
        validation,
    })
}

fn save_live(
    ctx: &PlanContext,
    req: SaveRequest<'_>,
    author: Author,
    validation: Option<ValidationView>,
) -> Result<SaveOutcome, SaveRefusal> {
    let live = ctx
        .services()
        .live()
        .ok_or_else(|| SaveRefusal::Io("live documents unavailable".into()))?;
    let result = live
        .docs
        .save_as(Path::new(req.path), author, req.opened_hash, req.text)
        .map_err(|error| SaveRefusal::Io(format!("{error:#}")))?;
    Ok(match result {
        SaveAs::Saved { hash } => SaveOutcome::Saved { hash, validation },
        SaveAs::Conflict {
            current_text,
            current_hash,
        } => SaveOutcome::Conflict {
            current_text,
            current_hash,
        },
    })
}

/// Refuse a browser while another one holds authoring, or in read-only mode. `save_document`
/// itself takes free authoring only right before the write, so a `Conflict` or `Invalid` outcome
/// leaves authoring as it was found. Over HTTP the route's `HolderOrTake` gate has already taken
/// it for the requesting browser before this function runs.
fn check_authoring(ctx: &PlanContext, browser: &BrowserId) -> Result<(), SaveRefusal> {
    match ctx.require_authoring(browser, Take::HolderOnly) {
        Ok(()) | Err(Refusal::NoHolder) => Ok(()),
        Err(refusal) => Err(SaveRefusal::Authoring(refusal)),
    }
}

/// The last authoring check before the write, taking authoring when `take` allows it.
fn settle_authoring(ctx: &PlanContext, browser: &BrowserId, take: Take) -> Result<(), SaveRefusal> {
    match take {
        // Taking authoring refuses a stopping server; a caller that takes nothing asks itself.
        Take::HolderOnly if ctx.is_stopping() => Err(SaveRefusal::Authoring(Refusal::Stopping)),
        Take::HolderOnly => check_authoring(ctx, browser),
        Take::TakeIfFree => ctx
            .require_authoring(browser, take)
            .map_err(SaveRefusal::Authoring),
    }
}

/// Discovered (else `NotFound`), editable (else `NotEditable` with the lock notice) and not
/// reached through a symlink discovery accepted.
fn check_editable(ctx: &PlanContext, rel: &Path, docs_root: &DocsRoot) -> Result<(), SaveRefusal> {
    if feature_dir_name(rel, docs_root).is_some_and(|name| !is_feature_name(name)) {
        return Err(SaveRefusal::Path("the feature name is invalid".to_owned()));
    }
    let project = ctx.project();
    let doc = project.tree.get(rel).ok_or(SaveRefusal::NotFound)?;
    if !editable(&project, rel) {
        return Err(match lock_view(&project, rel) {
            Some(lock) => SaveRefusal::NotEditable(lock),
            None => SaveRefusal::Path("only Markdown documents can be edited".to_owned()),
        });
    }
    if doc.via_symlink {
        return Err(SaveRefusal::Symlink);
    }
    Ok(())
}

/// No component of `rel` is a symlink on disk now (the walk may predate a swap).
fn check_no_symlink(root: &Path, rel: &Path) -> Result<(), SaveRefusal> {
    match symlink_component(root, rel) {
        Ok(None) => Ok(()),
        Ok(Some(_)) => Err(SaveRefusal::Symlink),
        Err(error) => Err(SaveRefusal::Io(format!("{error:#}"))),
    }
}

/// The `POST /api/save` handler: the body is the new text (`text/plain; charset=utf-8`).
pub fn save_route(req: &ApiRequest<'_>) -> ApiResponse {
    let (Some(path), Some(opened_hash)) = (req.query.get("path"), req.query.get("hash")) else {
        return ApiResponse::error(
            400,
            "bad_request",
            "the path and hash parameters are required",
        );
    };
    let text = match req.text() {
        Ok(text) => text,
        Err(response) => return response,
    };
    let save = SaveRequest {
        path,
        text,
        opened_hash,
        force: req.query.get("with_errors") == Some("1"),
    };
    let outcome = match req.person.as_deref() {
        Some(person) => save_with_author(
            req.ctx,
            req.browser,
            save,
            Author::Person(person.id.clone()),
        ),
        None if req.ctx.is_hosted() => {
            return ApiResponse::error(401, "not_signed_in", "You are not signed in.");
        }
        None => save_document(req.ctx, req.browser, save),
    };
    match outcome {
        Ok(outcome) => outcome_response(outcome),
        Err(refusal) if removed_save(req.ctx, path, &refusal) => {
            ApiResponse::error(409, "removed", "This document was removed.")
        }
        Err(refusal) => refusal_response(req.ctx, &refusal),
    }
}

fn removed_save(ctx: &PlanContext, path: &str, refusal: &SaveRefusal) -> bool {
    let Some(live) = ctx.services().live() else {
        return false;
    };
    match refusal {
        // LiveDocs::save_as forwards the removed entry's refusal from change_open.
        SaveRefusal::Io(reason) if reason == "removed" => true,
        // Discovery and the pre-save disk read can see a deletion before save_as.
        SaveRefusal::NotFound | SaveRefusal::Io(_) => {
            !live.docs.subscribers(Path::new(path)).is_empty()
                && ctx.docs_root().is_ok_and(|docs_root| {
                    check_relpath_syntax(path, &docs_root)
                        .is_ok_and(|rel| matches!(ctx.root().join(rel).try_exists(), Ok(false)))
                })
        }
        _ => false,
    }
}

pub(crate) fn outcome_response(outcome: SaveOutcome) -> ApiResponse {
    let (status, result) = match outcome {
        SaveOutcome::Saved { hash, validation } => (200, SaveResult::Saved { hash, validation }),
        SaveOutcome::Conflict {
            current_text,
            current_hash,
        } => (
            409,
            SaveResult::Conflict {
                current_text,
                current_hash,
            },
        ),
        SaveOutcome::Invalid { validation } => (422, SaveResult::Invalid { validation }),
    };
    ApiResponse::json(status, &result)
}

pub(crate) fn refusal_response(ctx: &PlanContext, refusal: &SaveRefusal) -> ApiResponse {
    match refusal {
        SaveRefusal::Authoring(refusal) => {
            ApiResponse::error(403, "authoring", &ctx.refusal_message(refusal))
        }
        SaveRefusal::Path(message) => ApiResponse::error(400, "bad_request", message),
        SaveRefusal::NotFound => ApiResponse::error(
            404,
            "not_found",
            "no such document; a save never creates a file",
        ),
        SaveRefusal::NotEditable(lock) => ApiResponse::error(403, "locked", &lock.notice),
        SaveRefusal::TooLarge => ApiResponse::error(
            413,
            "too_large",
            "documents over 1 MiB are not edited in file mode",
        ),
        SaveRefusal::Symlink => ApiResponse::error(
            403,
            "symlink",
            "a document reached through a symlink is not saved",
        ),
        SaveRefusal::Io(message) => {
            tracing::warn!("file mode save failed: {message}");
            ApiResponse::error(500, "internal", "the document could not be written")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::hosted::config::HostedConfig;
    use crate::plan_server::hosted::identity::PersonId;
    use crate::plan_server::ids::ConnId;
    use crate::plan_server::live::docs::Peer;
    use crate::plan_server::tests::support::{
        get_as, post_as, project, serve_hosted, skip, status,
    };

    #[test]
    fn test_hosted_save_refuses_removed_document() {
        if skip("test_hosted_save_refuses_removed_document") {
            return;
        }
        let repo = project();
        let feature = repo.path().join("doc/product/alpha");
        std::fs::create_dir(&feature).unwrap();
        std::fs::write(feature.join("index.md"), "# Alpha\n").unwrap();
        std::fs::write(feature.join("notes.md"), "original\n").unwrap();
        let mut config = HostedConfig::for_tests(repo.path().to_owned());
        config.runtime_dir = Some(repo.path().join("runtime"));
        config.superowners = vec!["ada".into()];
        let server = serve_hosted(config);
        assert_eq!(status(&get_as(&server, "ada", "/api/server")), 200);
        let path = "product/alpha/notes.md";
        let live = server.ctx.services().live().unwrap();
        let peer = Peer {
            conn: ConnId(42),
            person: PersonId("ada".into()),
        };
        live.docs.open(&peer, path).unwrap();
        assert!(live.docs.mark_removed(Path::new(path)).is_some());
        let file = server.ctx.root().join("doc").join(path);
        let original = std::fs::read_to_string(&file).unwrap();
        let route = format!("/api/save?path={path}&hash={}", normalized_hash(&original));
        let save = || {
            let response = post_as(
                &server,
                "ada",
                &route,
                "text/plain; charset=utf-8",
                "replacement",
            );
            assert_eq!(status(&response), 409, "{response}");
            assert!(
                response.contains("This document was removed."),
                "{response}"
            );
        };
        save();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), original);
        std::fs::remove_file(&file).unwrap();
        save();
        assert!(!file.exists());
        server.stop().unwrap();
    }
}
