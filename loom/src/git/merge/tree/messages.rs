//! The informational messages `git merge-tree -z` prints after the conflicted
//! file list: `<count> <path>.. <type> <message>`, each NUL-terminated.

/// Whether a conflict message among `fields` describes a conflict the `listed`
/// paths do not carry, so resolving those paths would leave it in place: a
/// message about no listed path, or a directory rename that left a file where
/// the merge did not mean it. A record that cannot be read counts.
pub(super) fn holds_unlisted_conflict<'a>(
    mut fields: impl Iterator<Item = &'a str>,
    listed: &[String],
) -> bool {
    while let Some(count) = fields.next().filter(|count| !count.is_empty()) {
        let Ok(count) = count.parse::<usize>() else {
            return true;
        };
        let about: Vec<&str> = fields.by_ref().take(count).collect();
        let (Some(kind), Some(_text)) = (fields.next(), fields.next()) else {
            return true;
        };
        if about.len() != count || is_unlisted(kind, &about, listed) {
            return true;
        }
    }
    false
}

/// `kind` is git's untranslated short type, `CONFLICT (contents)` and the like.
/// A suggested file location is an ordinary conflict in the file it lists.
fn is_unlisted(kind: &str, about: &[&str], listed: &[String]) -> bool {
    if !kind.starts_with("CONFLICT") {
        return false;
    }
    let misplaced = kind.contains("directory rename") && !kind.contains("suggested");
    misplaced || !about.iter().any(|path| listed.iter().any(|l| l == path))
}
