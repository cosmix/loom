//! The people a room message mentions: those the composer picked and those typed by name.

use anyhow::Result;

use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::{people, Records};
use crate::plan_server::wire::hosted::PersonView;

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The text after `name` when it opens `text`, ignoring case, with a word boundary after it.
fn after_name<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    if name.is_empty() {
        return None;
    }
    let mut rest = text.chars();
    for expected in name.chars() {
        let typed = rest.next()?;
        if !typed.to_lowercase().eq(expected.to_lowercase()) {
            return None;
        }
    }
    let tail = rest.as_str();
    (!tail.chars().next().is_some_and(word)).then_some(tail)
}

/// The people at the longest of `matches` (a match length and its person), as one group.
fn longest<'a>(matches: &[(usize, &'a PersonView)]) -> Option<Vec<&'a PersonView>> {
    let longest = matches.iter().map(|(len, _)| *len).max()?;
    Some(
        matches
            .iter()
            .filter_map(|(len, person)| (*len == longest).then_some(*person))
            .collect(),
    )
}

/// For each `@` that starts a word, the people it names. A picked person whose display name
/// matches there wins at any length (the longest of the picked matches when several are): the
/// sender chose them in the composer, so "@Ana Lee" after picking "Ana" is Ana. With no pick, the
/// people bearing the longest display name typed there: "@Ana Lee" names "Ana Lee" alone, though
/// "Ana" opens it too. More than one person in a group means they share that name.
fn typed<'a>(
    text: &str,
    picked: &[PersonId],
    people: &'a [PersonView],
) -> Vec<Vec<&'a PersonView>> {
    let mut groups = Vec::new();
    for (at, _) in text.match_indices('@') {
        if text[..at].chars().next_back().is_some_and(word) {
            continue;
        }
        let after = &text[at + 1..];
        let matched: Vec<(usize, &PersonView)> = people
            .iter()
            .filter_map(|person| {
                let tail = after_name(after, &person.display_name)?;
                Some((after.len() - tail.len(), person))
            })
            .collect();
        let chosen: Vec<(usize, &PersonView)> = matched
            .iter()
            .filter(|(_, person)| picked.iter().any(|id| id.0 == person.id))
            .copied()
            .collect();
        let group = longest(&chosen).or_else(|| longest(&matched));
        groups.extend(group);
    }
    groups
}

/// A picked id counts when its person's name follows an `@`. A typed name counts when exactly
/// one person bears it; two people sharing a name are told apart only by the composer's pick.
pub fn mentions(text: &str, picked: &[PersonId], people: &[PersonView]) -> Vec<PersonId> {
    let groups = typed(text, picked, people);
    let mut found: Vec<PersonId> = Vec::new();
    for id in picked {
        if groups.iter().flatten().any(|person| person.id == id.0) && !found.contains(id) {
            found.push(id.clone());
        }
    }
    for group in &groups {
        if let [person] = group.as_slice() {
            let id = PersonId(person.id.clone());
            if !found.contains(&id) {
                found.push(id);
            }
        }
    }
    found
}

/// The people the message mentions among those who can see `feature`: a person outside it
/// neither receives a mention nor makes a member's name ambiguous. A solo planner has nobody to
/// mention.
pub(in super::super) fn mentioned(
    ctx: &PlanContext,
    store: &Records,
    feature: &str,
    text: &str,
    picked: &[PersonId],
) -> Result<Vec<PersonId>> {
    if !ctx.is_hosted() || !text.contains('@') {
        return Ok(Vec::new());
    }
    let lowered = text.to_lowercase();
    let access = ctx.access();
    let candidates: Vec<PersonView> = people::suggest(store, "", usize::MAX)?
        .iter()
        // Cheap superset of the typed names, so the access check runs only for plausible ones.
        .filter(|person| lowered.contains(&person.display_name.to_lowercase()))
        .filter(|person| access.role_of_id(&person.id, feature).is_some())
        .map(PersonView::from)
        .collect();
    Ok(mentions(text, picked, &candidates))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str, name: &str) -> PersonView {
        PersonView {
            id: id.into(),
            display_name: name.into(),
            email: None,
            avatar: None,
        }
    }

    fn ids(found: Vec<PersonId>) -> Vec<String> {
        found.into_iter().map(|id| id.0).collect()
    }

    #[test]
    fn test_typed_name_mentions_its_only_bearer() {
        let people = [person("a", "Ana"), person("b", "Ben")];
        assert_eq!(ids(mentions("ping @Ana now", &[], &people)), ["a"]);
        assert!(mentions("ping @Anabel", &[], &people).is_empty());
        assert!(mentions("mail me@Ana", &[], &people).is_empty());
        assert!(mentions("ping @Nobody", &[], &people).is_empty());
    }

    #[test]
    fn test_shared_name_needs_a_pick() {
        let people = [person("a1", "Ana"), person("a2", "Ana")];
        assert!(mentions("hi @Ana", &[], &people).is_empty());
        assert_eq!(
            ids(mentions("hi @Ana", &[PersonId("a2".into())], &people)),
            ["a2"]
        );
    }

    #[test]
    fn test_pick_without_its_name_in_the_text_is_dropped() {
        let people = [person("a", "Ana")];
        assert!(mentions("hello", &[PersonId("a".into())], &people).is_empty());
    }

    #[test]
    fn test_the_longest_matching_name_is_the_one_mentioned() {
        let people = [person("a", "Ana"), person("l", "Ana Lee")];
        assert_eq!(ids(mentions("hi @Ana Lee", &[], &people)), ["l"]);
        assert_eq!(ids(mentions("hi @Ana Lee, @Ana", &[], &people)), ["l", "a"]);
        assert_eq!(ids(mentions("hi @Ana Leeds", &[], &people)), ["a"]);
        assert_eq!(
            ids(mentions("hi @Ana Lee", &[PersonId("l".into())], &people)),
            ["l"]
        );
    }

    #[test]
    fn test_a_pick_wins_over_a_longer_name_typed_at_the_same_at() {
        let people = [
            person("a", "Ana"),
            person("l", "Ana Lee"),
            person("e", "Ana Lee Ho"),
        ];
        let ana = [PersonId("a".into())];
        assert_eq!(
            ids(mentions("@Ana Lee wants the review", &ana, &people)),
            ["a"]
        );
        assert_eq!(
            ids(mentions("@Ana Lee wants it, @Ana Lee", &ana, &people)),
            ["a"]
        );
        let both = [PersonId("a".into()), PersonId("l".into())];
        assert_eq!(ids(mentions("@Ana Lee Ho wants it", &both, &people)), ["l"]);
        assert_eq!(ids(mentions("@Ana Lee Ho wants it", &[], &people)), ["e"]);
    }

    #[test]
    fn test_typed_names_match_case_insensitively() {
        let people = [person("a", "Ana Lee"), person("b", "Ben")];
        assert_eq!(ids(mentions("hi @ana LEE", &[], &people)), ["a"]);
        assert_eq!(ids(mentions("hi @BEN", &[], &people)), ["b"]);
        let twins = [person("s1", "Sam"), person("s2", "SAM")];
        assert!(mentions("hi @sam", &[], &twins).is_empty());
    }
}
