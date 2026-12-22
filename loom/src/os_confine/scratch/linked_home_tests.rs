use super::populate;
use crate::os_confine::scratch::CargoScratch;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

fn assert_waits_until_released<F, H>(holder: H, waiter: F)
where
    F: FnOnce() + Send + 'static,
{
    let entered = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let (done_tx, done_rx) = mpsc::channel();

    let entered_b = Arc::clone(&entered);
    let finished_b = Arc::clone(&finished);
    let thread = std::thread::spawn(move || {
        entered_b.store(true, Ordering::Release);
        waiter();
        finished_b.store(true, Ordering::Release);
        done_tx.send(()).unwrap();
    });

    let start_deadline = Instant::now() + Duration::from_secs(2);
    while !entered.load(Ordering::Acquire) {
        assert!(Instant::now() < start_deadline, "waiter thread did not run");
        std::thread::sleep(Duration::from_millis(5));
    }
    let hold_until = Instant::now() + Duration::from_millis(100);
    while Instant::now() < hold_until {
        assert!(
            !finished.load(Ordering::Acquire),
            "second populate returned while the first holder still held the lock"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    drop(holder);
    done_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("second populate did not return after the first holder dropped");
    thread.join().unwrap();
}

#[test]
fn a_second_populate_waits_until_the_first_holder_drops() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let first_lock = populate(&home, &[]).unwrap();
    let home_b = home.clone();
    assert_waits_until_released(first_lock, move || {
        let second_lock = populate(&home_b, &[]).unwrap();
        drop(second_lock);
    });
}

#[test]
fn a_planted_lock_symlink_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let target = root.path().join("elsewhere");
    std::fs::write(&target, "untouched").unwrap();
    std::os::unix::fs::symlink(&target, root.path().join("home.lock")).unwrap();

    let error = populate(&home, &[]).unwrap_err();
    assert!(format!("{error:#}").contains("not a symlink"), "{error:#}");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "untouched");
    assert!(!home.exists());

    let dangling_target = root.path().join("never-created");
    let second_home = root.path().join("second-home");
    std::os::unix::fs::symlink(&dangling_target, root.path().join("second-home.lock")).unwrap();
    assert!(populate(&second_home, &[]).is_err());
    assert!(!dangling_target.exists());
    assert!(!second_home.exists());
}

#[test]
fn a_reset_still_removes_an_unmanaged_entry() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let first = populate(&home, &[]).unwrap();
    let lock_mode = std::fs::metadata(root.path().join("home.lock"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(lock_mode & 0o777, 0o600);
    drop(first);

    let planted = home.join("unmanaged.toml");
    std::fs::write(&planted, "planted").unwrap();
    let second = populate(&home, &[]).unwrap();
    assert!(!planted.exists());
    drop(second);
}

#[test]
fn a_planted_lock_directory_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    std::fs::create_dir(root.path().join("home.lock")).unwrap();
    assert!(populate(&home, &[]).is_err());
    assert!(!home.exists());
}

struct HomeCleanup(PathBuf);

impl Drop for HomeCleanup {
    fn drop(&mut self) {
        let mut lock = self.0.as_os_str().to_os_string();
        lock.push(".lock");
        let _ = std::fs::remove_file(PathBuf::from(lock));
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn scratch_holds_linked_home_lock_until_drop() {
    let root = tempfile::tempdir().unwrap();
    let tool_home = root.path().join("tool-home");
    let checkout = tool_home.join("checkout");
    std::fs::create_dir_all(&checkout).unwrap();
    let checkout = checkout.canonicalize().unwrap();
    let mut command = Command::new("true");
    command.current_dir(&checkout).env("CARGO_HOME", &tool_home);

    let first = CargoScratch::prepare(&command, &checkout, false, false).unwrap();
    let second = CargoScratch::prepare(&command, &checkout, false, false).unwrap();
    let _cleanup = HomeCleanup(first.linked_cargo_home().unwrap().to_path_buf());
    first.populate().unwrap();

    assert_waits_until_released(first, move || {
        second.populate().unwrap();
        drop(second);
    });
}
