//! Contracts: `loom ask --backend agy` counts cached input once, refuses a failed run, and checks
//! the agy model it sends.

use super::agy::reply;
use super::*;
use crate::agy::print::{AgyUsage, PrintOutcome, PrintStatus};

fn outcome(status: PrintStatus, response: &str, error: Option<&str>) -> PrintOutcome {
    PrintOutcome {
        status,
        response: response.to_owned(),
        usage: AgyUsage {
            input_tokens: 1000,
            output_tokens: 50,
            thinking_tokens: 20,
            cache_read_tokens: 400,
            total_tokens: 1050,
        },
        finished_reason: None,
        error: error.map(str::to_owned),
        duration_secs: 1.5,
    }
}

#[test]
fn ask_agy_reply_counts_tokens_once() {
    let answer = reply(&outcome(PrintStatus::Success, "answer", None)).unwrap();
    assert_eq!(answer.answer, "answer");
    assert_eq!(answer.input_tokens, 600);
    assert_eq!(answer.cache_read_tokens, 400);
    assert_eq!(answer.cache_write_tokens, 0);
    assert_eq!(answer.output_tokens, 50);
    assert_eq!(answer.latency_ms, 1500);

    let error = reply(&outcome(PrintStatus::Error, "", Some("quota")))
        .expect_err("a failed agy run is not an answer");
    assert!(format!("{error:#}").contains("quota"), "{error:#}");
}

#[test]
fn ask_agy_model_is_checked() {
    let unknown = AskRequest {
        question: "q".into(),
        backend: Backend::Agy,
        model: Some("gemini-pro".into()),
        effort: "low".into(),
        timeout: Duration::from_secs(1),
    };
    let error = unknown
        .model()
        .expect_err("an unknown agy model must be refused");
    assert!(
        format!("{error:#}").contains("unknown agy model"),
        "{error:#}"
    );

    let default = AskRequest {
        model: None,
        ..unknown
    };
    assert_eq!(default.model().unwrap(), "gemini-helium");
}
