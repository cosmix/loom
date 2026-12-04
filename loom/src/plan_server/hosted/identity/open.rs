use std::io;

use super::{Person, PersonId};
use crate::plan_server::ids::BrowserId;
use crate::validation::lower_hex;
use crate::web_server::token::cookie_token;

fn cookie_name(port: u16) -> String {
    format!("loom_plan_person_{port}")
}

pub(super) fn read_cookie(header: Option<&str>, port: u16) -> Option<String> {
    let value = cookie_token(header, &cookie_name(port))?;
    lower_hex(value, &[32]).then(|| value.to_owned())
}

pub fn mint_cookie(port: u16, secure: bool) -> io::Result<(String, String)> {
    let id = BrowserId::mint()?.as_str().to_owned();
    let name = cookie_name(port);
    let mut cookie = format!("{name}={id}; Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000");
    if secure {
        cookie.push_str("; Secure");
    }
    Ok((id, cookie))
}

pub fn nickname_person(id: &PersonId, nickname: &str) -> Result<Person, &'static str> {
    if nickname.chars().any(char::is_control) {
        return Err("A nickname cannot contain control characters.");
    }
    let nickname = nickname.trim();
    if !(1..=32).contains(&nickname.chars().count()) {
        return Err("Enter a nickname between 1 and 32 characters.");
    }
    Ok(Person {
        id: id.clone(),
        display_name: nickname.to_owned(),
        email: None,
        avatar: None,
        groups: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cookie_round_trip_and_scope() {
        let (id, value) = mint_cookie(77, false).unwrap();
        assert!(lower_hex(&id, &[32]));
        assert_ne!(id, mint_cookie(77, false).unwrap().0);
        let (pair, attrs) = value.split_once(';').unwrap();
        assert_eq!(attrs, " Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000");
        assert_eq!(read_cookie(Some(pair), 77), Some(id));
        assert_eq!(read_cookie(Some(pair), 78), None);
        for bad in ["A".repeat(32), "a".repeat(31), "0".repeat(33)] {
            assert_eq!(
                read_cookie(Some(&format!("loom_plan_person_77={bad}")), 77),
                None
            );
        }
    }

    #[test]
    fn test_secure_cookie_keeps_the_other_attributes() {
        let (id, value) = mint_cookie(77, true).unwrap();
        assert_eq!(
            value,
            format!("loom_plan_person_77={id}; Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000; Secure")
        );
    }

    #[test]
    fn test_nickname_preserves_id_and_bounds_characters() {
        let id = PersonId(format!("nick:{}", "a".repeat(32)));
        let name = "界".repeat(32);
        let p = nickname_person(&id, &format!(" {name} ")).unwrap();
        assert_eq!(p.id, id);
        assert_eq!(p.display_name, name);
        for bad in ["  ", "a\0b", &format!("{name}x")] {
            assert!(nickname_person(&id, bad).is_err());
        }
    }
}
