//! A skill file that cannot be loaded is reported once per process, however
//! many times the index is loaded.

use super::*;
use tempfile::TempDir;

fn write_skill(root: &Path, dir: &str, content: &str) {
    let skill_dir = root.join(dir);
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(skill_dir.join("SKILL.md"), content).unwrap();
}

fn reported_for(needle: &str) -> usize {
    REPORTED_WARNINGS
        .get()
        .map(|set| {
            let set = set.lock().unwrap();
            set.iter().filter(|m| m.contains(needle)).count()
        })
        .unwrap_or(0)
}

#[test]
fn warn_once_prints_a_message_only_the_first_time() {
    let message = "Warning: warn_once_prints_a_message_only_the_first_time".to_string();
    assert!(warn_once(message.clone()));
    assert!(!warn_once(message));
}

#[test]
fn repeated_loads_report_a_malformed_skill_once() {
    let temp = TempDir::new().unwrap();
    write_skill(temp.path(), "broken", "---\nname: [unterminated\n---\n");
    write_skill(
        temp.path(),
        "good",
        "---\nname: good\ndescription: a good skill\n---\n",
    );
    let needle = temp.path().join("broken").display().to_string();

    let first = SkillIndex::load_from_directory(temp.path()).unwrap();
    let second = SkillIndex::load_from_directory(temp.path()).unwrap();

    assert!(first.get_by_name("good").is_some());
    assert!(second.get_by_name("good").is_some());
    assert_eq!(reported_for(&needle), 1);
}
