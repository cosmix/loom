use super::Person;
use crate::plan_server::hosted::config::ProviderConfig;

fn field<'a>(
    headers: &'a [(String, String)],
    name: Option<&str>,
) -> Result<Option<&'a str>, &'static str> {
    let Some(name) = name else { return Ok(None) };
    let mut values = headers
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case(name));
    let first = values.next().map(|(_, value)| value.as_str());
    if values.next().is_some() {
        return Err("duplicate_header");
    }
    Ok(first)
}

pub(super) fn identify(
    config: &ProviderConfig,
    headers: &[(String, String)],
    trusted: bool,
) -> Result<Person, &'static str> {
    if !trusted {
        return Err("untrusted_peer");
    }
    let id = field(headers, Some(&config.id_field))?;
    let name = field(headers, config.name_field.as_deref())?;
    let email = field(headers, config.email_field.as_deref())?;
    let avatar = field(headers, config.avatar_field.as_deref())?;
    let groups = field(headers, config.groups_field.as_deref())?;
    Person::from_provider(
        id,
        name,
        email,
        avatar,
        groups.into_iter().flat_map(|g| g.split(',')),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::hosted::config::{IdentityMode, ProviderKind};

    fn provider() -> ProviderConfig {
        ProviderConfig {
            kind: ProviderKind::Oauth2Proxy,
            mode: IdentityMode::Headers,
            assertion_header: String::new(),
            key_source: None,
            id_field: "Id".into(),
            name_field: Some("Name".into()),
            email_field: Some("Email".into()),
            avatar_field: Some("Avatar".into()),
            groups_field: Some("Groups".into()),
        }
    }

    fn assert_duplicate(field: &str) {
        let mut headers = vec![("id".into(), "subject".into())];
        if field != "id" {
            headers.push((field.into(), "first".into()));
        }
        assert!(identify(&provider(), &headers, true).is_ok());
        headers.push((field.to_ascii_uppercase(), "second".into()));
        assert_eq!(
            identify(&provider(), &headers, true),
            Err("duplicate_header")
        );
    }

    #[test]
    fn test_reject_duplicate_id() {
        assert_duplicate("id");
    }

    #[test]
    fn test_reject_duplicate_name() {
        assert_duplicate("name");
    }

    #[test]
    fn test_reject_duplicate_email() {
        assert_duplicate("email");
    }

    #[test]
    fn test_reject_duplicate_avatar() {
        assert_duplicate("avatar");
    }

    #[test]
    fn test_reject_duplicate_groups() {
        assert_duplicate("groups");
    }

    #[test]
    fn test_identify_requires_trusted_peer_and_id() {
        let config = provider();
        assert_eq!(identify(&config, &[], true), Err("missing"));
        let headers = [
            ("ID".into(), " a ".into()),
            ("GROUPS".into(), " r , , s".into()),
        ];
        assert_eq!(identify(&config, &headers, false), Err("untrusted_peer"));
        let person = identify(&config, &headers, true).unwrap();
        assert_eq!(person.id.0, "a");
        assert_eq!(person.groups, ["r", "s"]);
    }
}
