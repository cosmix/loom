use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PersonId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Person {
    pub id: PersonId,
    pub display_name: String,
    pub email: Option<String>,
    pub avatar: Option<String>,
    pub groups: Vec<String>,
}

fn profile_text(value: Option<&str>) -> Option<String> {
    let clean: String = value?.chars().filter(|c| !c.is_control()).collect();
    let bounded: String = clean.trim().chars().take(256).collect();
    let trimmed = bounded.trim_end();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

impl Person {
    pub(super) fn from_provider<'a>(
        id: Option<&str>,
        name: Option<&str>,
        email: Option<&str>,
        avatar: Option<&str>,
        groups: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, &'static str> {
        let id = id
            .filter(|s| !s.chars().any(char::is_control))
            .map(str::trim)
            .filter(|s| (1..=256).contains(&s.chars().count()))
            .ok_or("missing")?;
        let email = profile_text(email);
        let display_name = profile_text(name)
            .or_else(|| email.clone())
            .unwrap_or_else(|| id.to_owned());
        let avatar = profile_text(avatar).filter(|s| {
            s.get(..8)
                .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
                && Url::parse(s).is_ok_and(|url| url.scheme() == "https" && url.has_host())
        });
        Ok(Self {
            id: PersonId(id.to_owned()),
            display_name,
            email,
            avatar,
            groups: groups
                .into_iter()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_bounds_and_fallbacks() {
        let long = "é".repeat(256);
        let longer = format!("{long}é");
        let p =
            Person::from_provider(Some(&long), Some(&longer), None, Some("http://x"), []).unwrap();
        assert_eq!(p.display_name, long);
        assert!(p.avatar.is_none());
        for invalid in [None, Some("  "), Some("a\0b"), Some(longer.as_str())] {
            assert_eq!(
                Person::from_provider(invalid, None, None, None, []),
                Err("missing")
            );
        }
        let p = Person::from_provider(
            Some(" id "),
            Some("\0"),
            Some(" a\u{7f}@b "),
            Some(" https://example.com/p "),
            [" g ", ""],
        )
        .unwrap();
        assert_eq!(p.display_name, "a@b");
        assert_eq!(p.email.as_deref(), Some("a@b"));
        assert_eq!(p.avatar.as_deref(), Some("https://example.com/p"));
        assert_eq!(p.groups, ["g"]);
        let bare = Person::from_provider(Some(" id "), None, None, None, []).unwrap();
        assert_eq!(bare.id.0, "id");
        assert_eq!(bare.display_name, "id");
    }
}
