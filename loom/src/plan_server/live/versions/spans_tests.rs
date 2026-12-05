use super::*;
use crate::plan_server::live::text::diff;

#[test]
fn test_dictionary_round_trip_rejects_truncation_and_invalid_indices() {
    let writer = Author::Person(PersonId("Renée".into()));
    let runs = vec![
        AuthorSpan {
            len: 4096,
            author: writer.clone(),
        },
        AuthorSpan {
            len: 0,
            author: Author::Repository,
        },
        AuthorSpan {
            len: 3,
            author: writer,
        },
    ];
    let encoded = encode(&runs).unwrap();
    assert_eq!(decode(&encoded).unwrap(), runs);
    for end in 0..encoded.len() {
        assert!(decode(&encoded[..end]).is_err());
    }
    let mut bad = encoded.clone();
    *bad.last_mut().unwrap() = 2;
    assert!(decode(&bad).is_err());
    assert!(decode(&[0xff; 20]).is_err());
    assert!(decode(&[1, 0, 1, 0, 0]).is_err());
    assert!(decode(&[0, 0, 0]).unwrap().is_empty());
}

#[test]
fn test_closed_edit_preserves_both_unchanged_runs() {
    let old = "α one β\n";
    let new = "α two β\n";
    let writer = Author::Person(PersonId("reader".into()));
    let previous = vec![AuthorSpan {
        len: old.len(),
        author: writer.clone(),
    }];
    let captured = vec![AuthorSpan {
        len: new.len(),
        author: Author::Repository,
    }];
    let runs = carry(
        old,
        &previous,
        new,
        &captured,
        &diff::hunks(old, new),
        &Author::Repository,
    )
    .unwrap();
    validate(new, &runs).unwrap();
    assert_eq!(last_writer(&runs, 0..2), writer);
    assert_eq!(last_writer(&runs, 3..6), Author::Repository);
    assert_eq!(last_writer(&runs, 7..9), writer);
}
