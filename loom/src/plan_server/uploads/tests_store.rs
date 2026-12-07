//! The upload store: content addressing, permissions, the cap, `touch` and the expiry sweep.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use sha2::{Digest, Sha256};
use tempfile::TempDir;

use super::store::{
    put, put_within, resolve_owned, sweep, touch, touch_at, StoreError, Swept, KEEP_SECONDS,
};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_session::attachments::stored::read_sidecar;
use crate::plan_session::attachments::{AttachmentError, FileAttachmentInput, FileTag};

const PNG: [u8; 12] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];

fn id_of(body: &[u8]) -> String {
    hex::encode(Sha256::digest(body))[..16].to_owned()
}

fn runtime() -> TempDir {
    TempDir::new().unwrap()
}

fn store_dir(runtime: &TempDir) -> std::path::PathBuf {
    runtime.path().join("attachments")
}

fn stored(result: Result<crate::plan_session::attachments::FileMeta, StoreError>) -> String {
    match result {
        Ok(meta) => meta.id,
        Err(StoreError::Full) => panic!("the store is full"),
        Err(StoreError::Io(error)) => panic!("{error:#}"),
    }
}

fn stamp(runtime: &TempDir, id: &str) -> u64 {
    read_sidecar(&store_dir(runtime), id)
        .expect("a sidecar")
        .stored_at
}

#[test]
fn a_file_is_stored_by_content_with_private_modes_and_a_sidecar_without_a_path() {
    let rt = runtime();
    let id = stored(put(rt.path(), "sketch.png", "image/png", &PNG, None, 100));
    assert_eq!(id, id_of(&PNG));
    let dir = store_dir(&rt);
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&dir.join(format!("{id}.png"))), 0o600);
    assert_eq!(mode(&dir.join(format!("{id}.json"))), 0o600);
    assert_eq!(fs::read(dir.join(format!("{id}.png"))).unwrap(), PNG);
    let raw = fs::read_to_string(dir.join(format!("{id}.json"))).unwrap();
    let root = rt.path().to_str().unwrap();
    assert!(
        !raw.contains(root) && !raw.contains("path"),
        "a sidecar holds no path: {raw}"
    );
    let names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names.len(), 2, "no temp file is left: {names:?}");
}

#[test]
fn a_re_upload_reuses_the_file_and_refreshes_the_sidecar() {
    let rt = runtime();
    let id = stored(put(rt.path(), "first.png", "image/png", &PNG, None, 100));
    let data = store_dir(&rt).join(format!("{id}.png"));
    let before = fs::metadata(&data).unwrap().modified().unwrap();
    let again = stored(put(rt.path(), "second.png", "image/png", &PNG, None, 900));
    assert_eq!(again, id);
    assert_eq!(fs::metadata(&data).unwrap().modified().unwrap(), before);
    let sidecar = read_sidecar(&store_dir(&rt), &id).unwrap();
    assert_eq!(
        (sidecar.name.as_str(), sidecar.stored_at),
        ("second.png", 900)
    );
}

#[test]
fn identical_uploads_keep_each_persons_name_and_owner_after_touch() {
    let rt = runtime();
    let ada = PersonId("ada".into());
    let bo = PersonId("bo".into());
    let first = stored(put(
        rt.path(),
        "ada.png",
        "image/png",
        &PNG,
        Some(&ada),
        100,
    ));
    let second = stored(put(rt.path(), "bo.png", "image/png", &PNG, Some(&bo), 101));
    assert_ne!(first, second);
    assert!(touch_at(rt.path(), &first, 200).unwrap());

    let dir = store_dir(&rt);
    let input = |id: &str| FileAttachmentInput {
        kind: FileTag::File,
        id: id.into(),
        name: "untrusted.png".into(),
    };
    for (id, owner, name) in [(&first, &ada, "ada.png"), (&second, &bo, "bo.png")] {
        let file = resolve_owned(&dir, input(id), owner).unwrap().file.unwrap();
        assert_eq!(file.name, name);
    }
    let solo = stored(put(rt.path(), "solo.png", "image/png", &PNG, None, 102));
    for id in [&second, &solo] {
        assert_eq!(
            resolve_owned(&dir, input(id), &ada),
            Err(AttachmentError::UnknownFile(id.clone()))
        );
    }
}

#[test]
fn an_upload_sidecar_with_a_media_type_outside_the_allow_list_is_not_located() {
    let rt = runtime();
    let ada = PersonId("ada".into());
    let id = stored(put(rt.path(), "a.png", "image/png", &PNG, Some(&ada), 100));
    let sidecar = store_dir(&rt).join(format!("{id}.json"));
    let raw = fs::read_to_string(&sidecar).unwrap();
    fs::write(&sidecar, raw.replace("image/png", "application/x-sh")).unwrap();
    assert!(raw.contains("image/png"));

    assert!(!touch_at(rt.path(), &id, 200).unwrap());
    let input = FileAttachmentInput {
        kind: FileTag::File,
        id: id.clone(),
        name: "a.png".into(),
    };
    assert_eq!(
        resolve_owned(&store_dir(&rt), input, &ada),
        Err(AttachmentError::UnknownFile(id))
    );
}

#[test]
fn a_hosted_id_collision_cannot_claim_different_bytes() {
    let rt = runtime();
    let ada = PersonId("ada".into());
    let id = stored(put(
        rt.path(),
        "ada.png",
        "image/png",
        &PNG,
        Some(&ada),
        100,
    ));
    let path = store_dir(&rt).join(format!("{id}.png"));
    let other = [0; PNG.len()];
    fs::write(&path, other).unwrap();
    let result = put(rt.path(), "upload.png", "image/png", &PNG, Some(&ada), 200);
    assert!(matches!(result, Err(StoreError::Io(_))));
    assert_eq!(fs::read(path).unwrap(), other);
    assert_eq!(stamp(&rt, &id), 100);
}

#[test]
fn the_extension_comes_from_the_media_type_never_from_the_name() {
    let rt = runtime();
    let id = stored(put(
        rt.path(),
        "run.sh",
        "text/plain",
        b"echo hi\n",
        None,
        1,
    ));
    assert!(store_dir(&rt).join(format!("{id}.txt")).is_file());
    let id = stored(put(
        rt.path(),
        "../../escape.png",
        "text/markdown",
        b"# t\n",
        None,
        1,
    ));
    assert!(store_dir(&rt).join(format!("{id}.md")).is_file());
    assert!(!rt.path().join("escape.png").exists());
}

#[test]
fn an_upload_past_the_cap_is_refused_but_a_stored_file_is_reused_at_the_cap() {
    let rt = runtime();
    let first = [PNG.as_slice(), &[1u8; 100]].concat();
    let second = [PNG.as_slice(), &[2u8; 100]].concat();
    let cap = first.len() as u64 + 150;
    stored(put_within(
        rt.path(),
        "a.png",
        "image/png",
        &first,
        None,
        1,
        cap,
    ));
    // The first file's sidecar counts against the cap too, so the second file does not fit.
    let refused = put_within(rt.path(), "b.png", "image/png", &second, None, 1, cap);
    assert!(matches!(refused, Err(StoreError::Full)));
    assert!(!store_dir(&rt)
        .join(format!("{}.png", id_of(&second)))
        .exists());
    let reused = put_within(
        rt.path(),
        "a.png",
        "image/png",
        &first,
        None,
        2,
        first.len() as u64,
    );
    assert!(reused.is_ok(), "an existing file needs no room");
}

#[test]
fn a_full_store_sweeps_expired_files_before_refusing() {
    let rt = runtime();
    let old = stored(put(
        rt.path(),
        "old.txt",
        "text/plain",
        b"old content",
        None,
        1,
    ));
    let dir = store_dir(&rt);
    let old_data = dir.join(format!("{old}.txt"));
    let old_sidecar = dir.join(format!("{old}.json"));
    let cap = fs::metadata(&old_data).unwrap().len() + fs::metadata(&old_sidecar).unwrap().len();
    let body = b"new";

    let fresh = stored(put_within(
        rt.path(),
        "new.txt",
        "text/plain",
        body,
        None,
        1 + KEEP_SECONDS + 10,
        cap,
    ));

    assert_eq!(fresh, id_of(body));
    assert_eq!(fs::read(dir.join(format!("{fresh}.txt"))).unwrap(), body);
    assert!(!old_data.exists());
    assert!(!old_sidecar.exists());
}

#[test]
fn touch_refreshes_a_present_id_and_reports_a_missing_or_malformed_one() {
    let rt = runtime();
    let id = stored(put(rt.path(), "a.png", "image/png", &PNG, None, 100));
    assert!(touch_at(rt.path(), &id, 5000).unwrap());
    assert_eq!(stamp(&rt, &id), 5000);
    assert!(touch(rt.path(), &id).unwrap());
    assert!(stamp(&rt, &id) > 5000, "touch stamps the current time");
    for missing in [
        "ffffffffffffffff",
        "FFFFFFFFFFFFFFFF",
        "../x",
        "",
        &id[..15],
    ] {
        assert!(!touch(rt.path(), missing).unwrap(), "{missing:?}");
    }
    fs::remove_file(store_dir(&rt).join(format!("{id}.png"))).unwrap();
    assert!(
        !touch(rt.path(), &id).unwrap(),
        "a sidecar alone is not a stored file"
    );
}

#[test]
fn touch_on_a_runtime_with_no_store_is_false() {
    let rt = runtime();
    assert!(!touch(rt.path(), "0123456789abcdef").unwrap());
}

#[test]
fn the_sweep_removes_files_older_than_thirty_days_by_a_fixed_clock() {
    let rt = runtime();
    let old = stored(put(rt.path(), "old.png", "image/png", &PNG, None, 1000));
    let fresh_body = [PNG.as_slice(), &[9u8; 4]].concat();
    let fresh = stored(put(
        rt.path(),
        "new.png",
        "image/png",
        &fresh_body,
        None,
        1000 + KEEP_SECONDS,
    ));
    let dir = store_dir(&rt);
    let now = 1000 + KEEP_SECONDS + 1;
    assert_eq!(
        sweep(&dir, now - 1),
        Swept::default(),
        "not older than 30 days yet"
    );
    assert_eq!(
        sweep(&dir, now),
        Swept {
            removed: 2,
            failed: 0
        }
    );
    assert!(!dir.join(format!("{old}.png")).exists());
    assert!(!dir.join(format!("{old}.json")).exists());
    assert!(dir.join(format!("{fresh}.png")).is_file());
    assert!(dir.join(format!("{fresh}.json")).is_file());
}

#[test]
fn a_touch_keeps_a_file_through_the_sweep() {
    let rt = runtime();
    let id = stored(put(rt.path(), "a.png", "image/png", &PNG, None, 1000));
    let later = 1000 + KEEP_SECONDS;
    assert!(touch_at(rt.path(), &id, later).unwrap());
    assert_eq!(sweep(&store_dir(&rt), later + 5), Swept::default());
    assert!(store_dir(&rt).join(format!("{id}.png")).is_file());
}

#[test]
fn the_sweep_ages_a_file_with_no_sidecar_by_mtime_and_ignores_strangers() {
    let rt = runtime();
    let dir = store_dir(&rt);
    fs::create_dir_all(&dir).unwrap();
    let orphan = dir.join("0123456789abcdef.png");
    fs::write(&orphan, PNG).unwrap();
    fs::write(dir.join("notes.txt"), "mine").unwrap();
    // The orphan was just written, so by the real clock it is fresh.
    assert_eq!(sweep(&dir, super::store::now()), Swept::default());
    let far = super::store::now() + KEEP_SECONDS + 10;
    assert_eq!(
        sweep(&dir, far),
        Swept {
            removed: 1,
            failed: 0
        }
    );
    assert!(!orphan.exists());
    assert!(
        dir.join("notes.txt").exists(),
        "a file the store did not write is left alone"
    );
}

#[test]
fn the_sweep_of_a_missing_directory_is_empty() {
    let rt = runtime();
    assert_eq!(sweep(&store_dir(&rt), u64::MAX), Swept::default());
}

#[test]
fn the_same_bytes_under_another_media_type_keep_the_first_file() {
    let rt = runtime();
    let body = b"# same bytes\n";
    let id = stored(put(rt.path(), "a.txt", "text/plain", body, None, 1));
    assert_eq!(
        stored(put(rt.path(), "a.md", "text/markdown", body, None, 2)),
        id
    );
    let first = store_dir(&rt).join(format!("{id}.txt"));
    assert_eq!(fs::read(first).unwrap(), body, "a delivered path went away");
}

#[test]
fn a_second_media_type_adds_no_blob() {
    let rt = runtime();
    let body = b"# same bytes\n";
    let id = stored(put(rt.path(), "a.txt", "text/plain", body, None, 1));

    let Ok(second) = put(rt.path(), "b.md", "text/markdown", body, None, 2) else {
        panic!("the second upload should reuse the file");
    };

    let dir = store_dir(&rt);
    let mut names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, [format!("{id}.json"), format!("{id}.txt")]);
    assert_eq!(second.id, id);
    assert_eq!(second.media_type, "text/plain");
    let sidecar = read_sidecar(&dir, &id).unwrap();
    assert_eq!(sidecar.media_type, "text/plain");
    assert_eq!((sidecar.name.as_str(), sidecar.stored_at), ("b.md", 2));
}

#[test]
fn the_sweep_does_not_follow_a_symlinked_store_directory() {
    let rt = runtime();
    let outside = rt.path().join("outside");
    fs::create_dir(&outside).unwrap();
    let victim = outside.join(format!("{}.png", id_of(&PNG)));
    fs::write(&victim, PNG).unwrap();
    std::os::unix::fs::symlink(&outside, store_dir(&rt)).unwrap();
    let swept = sweep(&store_dir(&rt), 10 * KEEP_SECONDS);
    assert_eq!(swept, Swept::default());
    assert!(victim.is_file(), "a file behind the symlink was removed");
}

#[test]
fn the_stored_id_of_fixed_bytes_is_pinned() {
    let rt = runtime();
    let id = stored(put(rt.path(), "sketch.png", "image/png", &PNG, None, 1));
    assert_eq!(id, "4353a1de7e0dcc4e");
}

#[test]
fn the_sweep_removes_an_old_temp_a_crashed_publish_left() {
    let rt = runtime();
    let dir = store_dir(&rt);
    fs::create_dir_all(&dir).unwrap();
    let temp = dir.join(".0123456789abcdef.png.0123456789abcdef.tmp");
    fs::write(&temp, PNG).unwrap();
    fs::write(dir.join(".stranger.tmp"), "mine").unwrap();
    assert_eq!(sweep(&dir, super::store::now()), Swept::default());
    let far = super::store::now() + KEEP_SECONDS + 10;
    let swept = sweep(&dir, far);
    assert_eq!((swept.removed, swept.failed), (1, 0));
    assert!(!temp.exists(), "the crashed publish's temp is swept");
    assert!(dir.join(".stranger.tmp").exists());
}

#[test]
fn a_symlink_named_like_a_stored_file_is_replaced_not_followed() {
    let rt = runtime();
    let dir = store_dir(&rt);
    fs::create_dir_all(&dir).unwrap();
    let victim = rt.path().join("victim");
    fs::write(&victim, "keep").unwrap();
    let link = dir.join(format!("{}.png", id_of(&PNG)));
    std::os::unix::fs::symlink(&victim, &link).unwrap();
    stored(put(rt.path(), "sketch.png", "image/png", &PNG, None, 1));
    assert_eq!(fs::read_to_string(&victim).unwrap(), "keep");
    assert!(fs::symlink_metadata(&link).unwrap().is_file());
    assert_eq!(fs::read(&link).unwrap(), PNG);
}
