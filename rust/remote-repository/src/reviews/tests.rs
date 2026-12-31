//! Translated from the parts of tests/test_portflow_send.py about what goes to Portflow.

use super::*;
use crate::testing::{conversation, server, token};

fn raw_review() -> Value {
    json!({
        "id": 900, "comment": null, "role": "coach",
        "criteria": [{"id": 31, "name": "Plannen", "excluded": false,
                      "level_set": [{"id": "s", "label": "Startniveau"}, {"id": 1, "label": "1"}]}],
        "criterion_evaluations": [{"id": 41, "criterion_id": 31, "level": 1, "comment": "<p>x</p>"},
                                  {"id": 42, "criterion_id": 32, "level": null, "comment": null}],
        "sub_criterion_evaluations": [{"id": 51, "level": "2", "comment": "<p>Deeltaak</p>"}],
    })
}

#[test]
fn starts_saves_and_submits() {
    let (portflow, asked) = conversation(vec![
        (200, raw_review()),
        (200, json!({})),
        (204, json!(null)),
    ]);
    let review = portflow.start_review(&token(), 555).unwrap();
    assert_eq!(review.criteria[0].levels.len(), 2);
    portflow.save_review(&token(), 101, &review).unwrap();
    portflow
        .submit_review(&token(), 101, &review, SubmitRole::Assessor)
        .unwrap();

    let started = asked.recv().unwrap();
    assert_eq!(
        started.line,
        "POST /progress-review/invitations/555/start-review"
    );
    let saved = asked.recv().unwrap();
    assert_eq!(
        saved.line,
        "PUT /portfolios/101/progress-review/reviews/900"
    );
    let expected = json!({
        "comment": "",
        "criterion_evaluations": [{"id": 41, "level": 1, "comment": "<p>x</p>"},
                                  {"id": 42, "level": null, "comment": ""}],
        "sub_criterion_evaluations": [{"id": 51, "level": "2", "comment": "<p>Deeltaak</p>"}],
    });
    assert_eq!(saved.body, expected);
    let submitted = asked.recv().unwrap();
    assert_eq!(
        submitted.line,
        "POST /portfolios/101/progress-review/reviews/900/submit"
    );
    let mut expected = expected;
    expected["role"] = json!("assessor");
    assert_eq!(submitted.body, expected);
}

#[test]
fn errors_are_not_tried_again() {
    let start = |status, body| {
        let (portflow, asked) = server(vec![(status, body)]);
        let error = portflow.start_review(&token(), 1).unwrap_err();
        assert_eq!(asked.iter().count(), 1);
        error
    };
    assert_eq!(start(401, json!({})), ReviewError::Unauthorized);
    assert_eq!(start(500, json!({})), ReviewError::Refused(500));
    let unexpected = json!({"unexpected": true});
    assert_eq!(start(200, unexpected), ReviewError::Unexpected);
}
