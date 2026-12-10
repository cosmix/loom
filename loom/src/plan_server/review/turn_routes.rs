//! Handlers for restore and turn-sections, the routes that read turn pins.

use crate::fs::docs_root::DocsRoot;
use std::path::Path;

use super::restore::{restore_file, save_path_of, PinnedFile, RestoreResult, SaveResult};
use super::sections;
use crate::plan_server::files::diff::{check_turn_visibility, unknown_turn};
use crate::plan_server::files::doc::{respond, text_store};
use crate::plan_server::files::save::{save_document, SaveOutcome, SaveRefusal, SaveRequest};
use crate::plan_server::files::texts::{TextStore, TurnId};
use crate::plan_server::hosted::access::{denied_response, Action, Target};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::wire::review::{
    RestoreFile, RestoreFileResult, RestoreRequest, RestoreResponse, TurnSectionsFile,
    TurnSectionsResponse,
};
use crate::plan_session::bridge::Bridge;

pub(super) fn restore(req: &ApiRequest<'_>) -> ApiResponse {
    respond(req.json().and_then(|body| restore_files(req, body)))
}

fn restore_files(
    req: &ApiRequest<'_>,
    body: RestoreRequest,
) -> Result<RestoreResponse, ApiResponse> {
    let key = turn_key(&body.session, &body.turn)?;
    let store = text_store(req.ctx)?;
    let bridge = req.ctx.services().bridge();
    let docs_root = req.ctx.docs_root_or_respond()?;
    if !known_turn(&store, &key, &body, bridge.as_deref(), &docs_root) {
        return Err(unknown_turn());
    }
    if let Some(person) = req.person.as_deref() {
        let changed = store.ended_changes(&key).unwrap_or_default();
        check_turn_visibility(req.ctx, person, &body.session, &changed)?;
        check_restore_paths(req, &body.paths)?;
    }
    let files = body
        .paths
        .iter()
        .map(|path| {
            // Sampled per file: a turn starting mid-request must not be written under.
            let running = bridge.as_deref().is_some_and(turn_running);
            RestoreFile {
                path: path.clone(),
                result: restore_path(req, &store, &key, path, running, body.force),
            }
        })
        .collect();
    Ok(RestoreResponse { files })
}

/// A chat session is busy or still has a turn open: an Ending session keeps writing until its
/// turn's pins are ended, and the files it changes are not marked shared before that.
fn turn_running(bridge: &Bridge) -> bool {
    use crate::plan_session::model::SessionState;
    let active = bridge.sessions().into_iter().any(|(_, kind, state)| {
        !kind.is_background()
            && matches!(
                state,
                SessionState::Starting | SessionState::Working | SessionState::Permission
            )
    });
    // Read after the states: one that reads idle has counted its turn's pins by then.
    active || bridge.chat_turn_open()
}

fn check_restore_paths(req: &ApiRequest<'_>, paths: &[String]) -> Result<(), ApiResponse> {
    let Some(person) = req.person.as_deref() else {
        return Ok(());
    };
    let access = req.ctx.access();
    let docs_root = req.ctx.docs_root_or_respond()?;
    for path in paths
        .iter()
        .filter(|path| save_path_of(path, &docs_root).is_some())
    {
        access
            .require(
                person,
                &Target::of_doc(Path::new(path), &docs_root),
                Action::RestoreVersion,
                false,
            )
            .map_err(|denied| denied_response(&denied))?;
    }
    Ok(())
}

fn restore_path(
    req: &ApiRequest<'_>,
    store: &TextStore,
    key: &TurnId,
    path: &str,
    running: bool,
    force: bool,
) -> RestoreFileResult {
    let Ok(docs_root) = req.ctx.docs_root() else {
        return RestoreFileResult::Refused {
            reason: "the docs root cannot be resolved".to_owned(),
        };
    };
    let Some(save_path) = save_path_of(path, &docs_root) else {
        return RestoreFileResult::Refused {
            reason: format!("outside {}", docs_root.prefix()),
        };
    };
    let pin = PinnedFile {
        start_text: store
            .turn_pin(key, Path::new(path))
            .map(|pin| pin.text.to_string()),
        end_hash: store.turn_end(key, Path::new(path)).map(|pin| pin.hash),
        shared: store.turn_shared(key, Path::new(path)),
    };
    // A running turn keeps its own refusal from `restore_file`.
    if !running && store.turn_ended(key) && pin.start_text.is_none() && pin.end_hash.is_none() {
        return RestoreFileResult::Refused {
            reason: "not changed by this turn".to_owned(),
        };
    }
    let mut save = |path: &str, text: &str, opened_hash: &str, force| {
        save_result(
            req,
            SaveRequest {
                path,
                text,
                opened_hash,
                force,
            },
        )
    };
    restore_result(restore_file(
        save_path,
        Some(&pin),
        running,
        force,
        &mut save,
    ))
}

fn save_result(req: &ApiRequest<'_>, save: SaveRequest<'_>) -> SaveResult {
    match save_document(req.ctx, req.browser, save) {
        Ok(SaveOutcome::Saved { .. }) => SaveResult::Saved,
        Ok(SaveOutcome::Conflict {
            current_text,
            current_hash,
        }) => SaveResult::HashMismatch {
            current_text,
            current_hash,
        },
        Ok(SaveOutcome::Invalid { validation }) => SaveResult::Invalid {
            errors: validation
                .errors
                .into_iter()
                .map(|error| error.message)
                .collect(),
        },
        Err(refusal) => SaveResult::Refused(save_refusal(req, refusal)),
    }
}

fn save_refusal(req: &ApiRequest<'_>, refusal: SaveRefusal) -> String {
    match refusal {
        SaveRefusal::Authoring(refusal) => req.ctx.refusal_message(&refusal),
        SaveRefusal::Path(message) => message,
        SaveRefusal::NotFound => "no such document; a save never creates a file".to_owned(),
        SaveRefusal::NotEditable(lock) => lock.notice,
        SaveRefusal::TooLarge => "documents over 1 MiB are not edited in file mode".to_owned(),
        SaveRefusal::Symlink => "a document reached through a symlink is not saved".to_owned(),
        SaveRefusal::Io(message) => {
            tracing::warn!("review restore save failed: {message}");
            "the document could not be written".to_owned()
        }
    }
}

fn restore_result(result: RestoreResult) -> RestoreFileResult {
    match result {
        RestoreResult::Restored => RestoreFileResult::Restored,
        RestoreResult::Refused(reason) => RestoreFileResult::Refused { reason },
        RestoreResult::Changed {
            current_text,
            current_hash,
            turn_start_text,
        } => RestoreFileResult::Changed {
            current_text,
            current_hash,
            turn_start_text,
        },
        RestoreResult::Invalid { errors } => RestoreFileResult::Invalid { errors },
    }
}

fn known_turn(
    store: &TextStore,
    key: &TurnId,
    body: &RestoreRequest,
    bridge: Option<&Bridge>,
    docs_root: &DocsRoot,
) -> bool {
    if store.turn_ended(key)
        || body.paths.iter().any(|path| {
            save_path_of(path, docs_root).is_some()
                && store.turn_pin(key, Path::new(path)).is_some()
        })
    {
        return true;
    }
    let Some(bridge) = bridge else {
        return false;
    };
    bridge
        .chat_snapshot_of(&body.session)
        .is_some_and(|snapshot| {
            snapshot
                .turns
                .iter()
                .any(|turn| turn.id == body.turn && turn.open)
        })
}

pub(super) fn turn_sections(req: &ApiRequest<'_>) -> ApiResponse {
    respond(turn_sections_response(req))
}

fn turn_sections_response(req: &ApiRequest<'_>) -> Result<TurnSectionsResponse, ApiResponse> {
    let session = req.query.get("session").unwrap_or_default();
    let turn = req.query.get("turn").unwrap_or_default();
    let key = turn_key(session, turn)?;
    let store = text_store(req.ctx)?;
    // An unfinished turn has no end texts; it must never be ended by this GET.
    let changed = store.ended_changes(&key).ok_or_else(unknown_turn)?;
    if let Some(person) = req.person.as_deref() {
        check_turn_visibility(req.ctx, person, session, &changed)?;
    }
    let docs_root = req.ctx.docs_root_or_respond()?;
    let files = changed
        .into_iter()
        .filter_map(|change| {
            let path = change.path.to_str()?;
            save_path_of(path, &docs_root)?;
            let start = store.turn_pin(&key, &change.path);
            let end = store.turn_end(&key, &change.path);
            Some(TurnSectionsFile {
                shared: store.turn_shared(&key, &change.path),
                path: path.to_owned(),
                anchors: sections::turn_sections(
                    start.as_ref().map_or("", |pin| pin.text.as_ref()),
                    end.as_ref().map_or("", |pin| pin.text.as_ref()),
                ),
            })
        })
        .collect();
    Ok(TurnSectionsResponse {
        turn: turn.to_owned(),
        files,
    })
}

fn turn_key(session: &str, turn: &str) -> Result<TurnId, ApiResponse> {
    for (name, value) in [("session", session), ("turn", turn)] {
        if value.is_empty()
            || value.len() > 128
            || value.contains('/')
            || value.chars().any(char::is_control)
        {
            return Err(ApiResponse::error(
                400,
                "bad_request",
                &format!("{name} must be 1 to 128 bytes with no slash or control characters"),
            ));
        }
    }
    Ok(TurnId(format!("{session}/{turn}")))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use crate::plan_server::hosted::config::HostedConfig;
    use crate::plan_server::tests::support::{
        json_body, post_as, project, serve_hosted, skip, status,
    };

    use super::super::git_tests::put;
    use super::TurnId;

    #[test]
    fn test_hosted_restore_requires_permission_on_every_path() {
        if skip("test_hosted_restore_requires_permission_on_every_path") {
            return;
        }
        let project = project();
        let root = project.path();
        let feature = "doc/product/alpha/index.md";
        let project_wide = "doc/product/index.md";
        put(root, feature, "# Alpha before\n");
        let runtime = tempfile::tempdir().unwrap();
        let mut config = HostedConfig::for_tests(root.to_path_buf());
        config.runtime_dir = Some(runtime.path().to_path_buf());
        config.superowners = vec!["ada".to_owned()];
        let server = serve_hosted(config);

        let store = server.ctx.services().text_store().unwrap();
        let key = TurnId("session/turn".to_owned());
        store.begin_turn(&key);
        put(root, feature, "# Alpha after\n");
        put(root, project_wide, "# Project after\n");
        let changed = store.end_turn(&key, root, &server.ctx.project());
        assert_eq!(changed.len(), 2);

        let restore = |person: &str, paths: &[&str]| {
            let body = json!({
                "session": "session", "turn": "turn", "paths": paths, "force": true,
            });
            post_as(
                &server,
                person,
                "/api/restore",
                "application/json",
                &body.to_string(),
            )
        };
        let viewer = restore("carol", &[feature]);
        assert_eq!(status(&viewer), 403, "{viewer}");
        assert_eq!(json_body(&viewer)["error"], "forbidden_role");
        let mixed = restore("ada", &[feature, project_wide]);
        assert_eq!(status(&mixed), 403, "{mixed}");
        assert_eq!(json_body(&mixed)["error"], "read_only_document");
        assert_eq!(read(root, feature), "# Alpha after\n");

        let allowed = restore("ada", &[feature]);
        assert_eq!(status(&allowed), 200, "{allowed}");
        assert_eq!(json_body(&allowed)["files"][0]["result"], "restored");
        assert_eq!(read(root, feature), "# Alpha before\n");
        server.stop().unwrap();
    }

    fn read(root: &std::path::Path, path: &str) -> String {
        fs::read_to_string(root.join(path)).unwrap()
    }
}
