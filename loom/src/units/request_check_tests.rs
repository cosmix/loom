use super::check_refusal;

const INVALID_COMMAND: &str = "--check must be one line of 1 to 1024 bytes";

#[test]
fn no_check_is_accepted() {
    assert_eq!(check_refusal::<&str>(&[]), None);
}

#[test]
fn eight_checks_are_accepted_and_nine_refused() {
    assert_eq!(check_refusal(&["make test"; 8]), None);
    assert_eq!(
        check_refusal(&["make test"; 9]).as_deref(),
        Some("at most 8 --check commands may be given")
    );
}

#[test]
fn a_check_of_two_lines_is_refused() {
    for command in ["one\ntwo", "one\rtwo", "one\0two"] {
        assert_eq!(check_refusal(&[command]).as_deref(), Some(INVALID_COMMAND));
    }
}

#[test]
fn a_blank_check_is_refused() {
    for command in ["", " \t "] {
        assert_eq!(check_refusal(&[command]).as_deref(), Some(INVALID_COMMAND));
    }
}

#[test]
fn a_check_of_1024_bytes_is_accepted_and_1025_refused() {
    let command = "é".repeat(512);
    assert_eq!(check_refusal(&[&command]), None);
    assert_eq!(
        check_refusal(&[command + "a"]).as_deref(),
        Some(INVALID_COMMAND)
    );
}
