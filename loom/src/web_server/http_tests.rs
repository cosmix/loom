use super::http::reason_phrase;

#[test]
fn success_phrases() {
    assert_eq!(reason_phrase(200), "OK");
    assert_eq!(reason_phrase(201), "Created");
    assert_eq!(reason_phrase(204), "No Content");
}

#[test]
fn redirect_phrases() {
    assert_eq!(reason_phrase(302), "Found");
}

#[test]
fn client_error_phrases() {
    assert_eq!(reason_phrase(400), "Bad Request");
    assert_eq!(reason_phrase(401), "Unauthorized");
    assert_eq!(reason_phrase(403), "Forbidden");
    assert_eq!(reason_phrase(404), "Not Found");
    assert_eq!(reason_phrase(405), "Method Not Allowed");
    assert_eq!(reason_phrase(408), "Request Timeout");
    assert_eq!(reason_phrase(409), "Conflict");
    assert_eq!(reason_phrase(411), "Length Required");
    assert_eq!(reason_phrase(413), "Content Too Large");
    assert_eq!(reason_phrase(415), "Unsupported Media Type");
    assert_eq!(reason_phrase(422), "Unprocessable Content");
    assert_eq!(reason_phrase(429), "Too Many Requests");
    assert_eq!(reason_phrase(431), "Request Header Fields Too Large");
}

#[test]
fn server_error_phrases() {
    assert_eq!(reason_phrase(500), "Internal Server Error");
    assert_eq!(reason_phrase(503), "Service Unavailable");
    assert_eq!(reason_phrase(507), "Insufficient Storage");
}

#[test]
fn unlisted_statuses_use_the_group_fallback() {
    assert_eq!(reason_phrase(499), "Unknown");
    assert_eq!(reason_phrase(501), "Internal Server Error");
    assert_eq!(reason_phrase(600), "Internal Server Error");
}
