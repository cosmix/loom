use std::io;

use anyhow::{Context, Result};
use hmac::{Hmac, KeyInit, Mac};
use rusqlite::OptionalExtension;
use sha2::Sha256;

use super::{Person, PersonId};
use crate::plan_server::ids::BrowserId;
use crate::plan_server::records::nicknames::MAX_NICKNAME_CHARS;
use crate::plan_server::records::{Records, SchemaPart};
use crate::validation::lower_hex;
use crate::web_server::token::{self, cookie_token};

/// The per-server key behind open visitors' public ids, kept in the private records store.
pub(crate) const SCHEMA: SchemaPart = SchemaPart {
    name: "open_identity",
    sql: "CREATE TABLE open_identity_key (
        id INTEGER PRIMARY KEY CHECK (id = 1), secret TEXT NOT NULL);",
    feature_tables: &[],
};

const READ_KEY: &str = "SELECT secret FROM open_identity_key WHERE id = 1";

fn cookie_name(port: u16) -> String {
    format!("loom_plan_visitor_{port}")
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

/// The public id of the open visitor holding `cookie`.
///
/// Other people see this id in presence, authorship and the people list, so it is an HMAC of
/// the cookie under the server's key: the cookie is a bearer secret and never leaves the server.
/// The 64 hex digits also never pass the 32-digit cookie check.
pub fn person_id(records: &Records, cookie: &str) -> Result<PersonId> {
    let key = server_key(records)?;
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).context("key the person id")?;
    mac.update(cookie.as_bytes());
    let digest = mac.finalize().into_bytes();
    Ok(PersonId(format!("nick:{}", hex::encode(digest))))
}

fn server_key(records: &Records) -> Result<String> {
    let stored = records.read(|conn| conn.query_row(READ_KEY, [], |row| row.get(0)).optional())?;
    if let Some(key) = stored {
        return Ok(key);
    }
    let fresh = token::mint().context("mint the open identity key")?;
    // Two first requests may race: the first insert wins and both read it back.
    records.write(|tx| {
        tx.execute(
            "INSERT OR IGNORE INTO open_identity_key (id, secret) VALUES (1, ?1)",
            [&fresh],
        )?;
        tx.query_row(READ_KEY, [], |row| row.get(0))
    })
}

pub fn nickname_person(id: &PersonId, nickname: &str) -> Result<Person, &'static str> {
    if nickname.chars().any(char::is_control) {
        return Err("A nickname cannot contain control characters.");
    }
    let nickname = nickname.trim();
    if !(1..=MAX_NICKNAME_CHARS).contains(&nickname.chars().count()) {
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
                read_cookie(Some(&format!("loom_plan_visitor_77={bad}")), 77),
                None
            );
        }
    }

    #[test]
    fn test_retired_person_cookie_name_is_never_read() {
        let old = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            read_cookie(Some(&format!("loom_plan_person_77={old}")), 77),
            None
        );
    }

    #[test]
    fn test_secure_cookie_keeps_the_other_attributes() {
        let (id, value) = mint_cookie(77, true).unwrap();
        assert_eq!(
            value,
            format!("loom_plan_visitor_77={id}; Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000; Secure")
        );
    }

    #[test]
    fn test_person_id_hides_the_cookie_and_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let (cookie, _) = mint_cookie(77, false).unwrap();
        let (other, _) = mint_cookie(77, false).unwrap();
        let records = Records::open(dir.path(), &[SCHEMA]).unwrap();
        let id = person_id(&records, &cookie).unwrap();
        assert!(!id.0.contains(&cookie), "{id:?} carries the cookie");
        let digest = id.0.strip_prefix("nick:").unwrap();
        assert!(lower_hex(digest, &[64]), "{id:?}");
        assert_eq!(person_id(&records, &cookie).unwrap(), id);
        assert_ne!(person_id(&records, &other).unwrap(), id);
        drop(records);

        let reopened = Records::open(dir.path(), &[SCHEMA]).unwrap();
        assert_eq!(
            person_id(&reopened, &cookie).unwrap(),
            id,
            "same key after a restart"
        );
        let elsewhere = tempfile::tempdir().unwrap();
        let other_server = Records::open(elsewhere.path(), &[SCHEMA]).unwrap();
        assert_ne!(
            person_id(&other_server, &cookie).unwrap(),
            id,
            "the key is per server"
        );
    }

    #[test]
    fn test_a_public_id_is_never_read_as_a_cookie() {
        let dir = tempfile::tempdir().unwrap();
        let records = Records::open(dir.path(), &[SCHEMA]).unwrap();
        let (cookie, _) = mint_cookie(77, false).unwrap();
        let id = person_id(&records, &cookie).unwrap();
        let digest = id.0.strip_prefix("nick:").unwrap();
        for value in [id.0.as_str(), digest, &digest[..32], &digest[32..]] {
            let header = format!("loom_plan_visitor_77={value}");
            let read = read_cookie(Some(&header), 77);
            let admitted = read.map(|read| person_id(&records, &read).unwrap());
            assert_ne!(
                admitted,
                Some(id.clone()),
                "{value} admitted as the visitor"
            );
        }
    }

    #[test]
    fn test_nickname_preserves_id_and_bounds_characters() {
        let id = PersonId(format!("nick:{}", "a".repeat(64)));
        let name = "界".repeat(32);
        let p = nickname_person(&id, &format!(" {name} ")).unwrap();
        assert_eq!(p.id, id);
        assert_eq!(p.display_name, name);
        for bad in ["  ", "a\0b", &format!("{name}x")] {
            assert!(nickname_person(&id, bad).is_err());
        }
    }
}
