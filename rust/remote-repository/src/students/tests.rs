//! Translated from the parts of tests/test_fetch.py, test_submitted_to.py, test_waiting_skills.py,
//! test_student_intake.py and test_faster_refresh.py about reading the answers of Portflow. All
//! names are invented.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde_json::json;

use super::*;

fn token() -> Token {
    Token::new("nep.token.x")
}

/// Gives these answers one after the other, and tells what was asked.
fn server(answers: Vec<(u16, Value)>) -> (Portflow, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (asked, questions) = channel();
    std::thread::spawn(move || {
        for (status, body) in answers {
            let (stream, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
            let question = lines.next().unwrap();
            let path = question.split(' ').nth(1).unwrap().to_string();
            asked.send(path).unwrap();
            lines
                .by_ref()
                .take_while(|line| !line.is_empty())
                .for_each(drop);
            let (body, mut stream) = (body.to_string(), &stream);
            let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\n", body.len());
            write!(stream, "{head}Connection: close\r\n\r\n{body}").unwrap();
        }
    });
    (Portflow::at(&address, Duration::ZERO).unwrap(), questions)
}

fn numbered(ids: std::ops::Range<i64>) -> Value {
    ids.map(|id| json!({"id": id, "name": "Plannen"})).collect()
}

fn item(role: &str, level: &str, day: &str) -> Value {
    let levels = json!([
        {"id": "a", "label": "Startniveau"}, {"id": "b", "label": "1"}, {"id": "c", "label": "2"}
    ]);
    json!({
        "type": "criterion_evaluation", "role": role, "date": format!("{day}T10:00:00.000Z"),
        "evaluation": {
            "level": level, "level_set": levels, "review_request_id": 1,
            "review_request_title": "OC 1ste evaluatie", "review_request_scored": true,
            "comment": "<p>Goed gepland</p>", "reviewer": {"name": "Joost  Hendriks "},
        },
    })
}

// Pages and errors -----------------------------------------------------------

#[test]
fn a_page_that_is_not_full_is_the_last_one() {
    let (portflow, asked) = server(vec![(200, numbered(0..2))]);
    assert_eq!(portflow.goals(&token(), 101).unwrap().len(), 2);
    let asked: Vec<String> = asked.iter().collect();
    assert_eq!(asked, ["/portfolios/101/goals?page=1&per_page=50"]);
}

#[test]
fn a_full_page_asks_for_the_next() {
    let (portflow, asked) = server(vec![(200, numbered(0..50)), (200, numbered(50..51))]);
    assert_eq!(portflow.review_requests(&token(), 101).unwrap().len(), 51);
    let asked: Vec<String> = asked.iter().collect();
    assert!(
        asked[1].ends_with("order_direction=desc&page=2&per_page=50"),
        "{asked:?}"
    );
}

#[test]
fn an_error_on_a_later_page() {
    let error = || (500, Value::Null);
    let answers = vec![(200, numbered(0..50)), error(), error(), error()];
    let (portflow, asked) = server(answers);
    assert_eq!(portflow.goals(&token(), 101), Err(FetchError::Failed));
    assert_eq!(
        asked.iter().count(),
        4,
        "three attempts for the second page"
    );
}

#[test]
fn tries_again_but_not_when_refused() {
    let (portflow, asked) = server(vec![(502, Value::Null), (200, json!([]))]);
    assert_eq!(portflow.reviews(&token(), 1), Ok(vec![]));
    assert_eq!(asked.iter().count(), 2);
    for (status, expected) in [(401, FetchError::Unauthorized), (404, FetchError::NotFound)] {
        let (portflow, asked) = server(vec![(status, Value::Null)]);
        assert_eq!(portflow.goals(&token(), 1), Err(expected));
        assert_eq!(asked.iter().count(), 1);
    }
}

#[test]
fn shared_portfolios_go_on_until_an_empty_page() {
    let share = |user: i64, name: &str, portfolio: i64| {
        let inviter = json!({"id": user, "name": name, "current_role": "student"});
        json!({"portfolio_id": portfolio, "inviter": inviter})
    };
    let coach =
        json!({"portfolio_id": 9, "inviter": {"id": 5, "name": "C", "current_role": "coach"}});
    let first = json!([
        share(12, "noor Peters", 202),
        coach,
        share(11, " Anna Bos ", 201)
    ]);
    let second = json!([share(12, "noor Peters", 203), share(12, "noor Peters", 202)]);
    let (portflow, asked) = server(vec![(200, first), (200, second), (200, json!([]))]);
    let student = |portflow_id, name: &str, portfolios| SharedStudent {
        portflow_id,
        name: name.into(),
        portfolios,
    };
    let expected = vec![
        student(11, "Anna Bos", vec![201]),
        student(12, "noor Peters", vec![202, 203]),
    ];
    assert_eq!(portflow.shared_students(&token()), Ok(expected));
    assert_eq!(asked.iter().count(), 3);
}

/// Translated from tests/test_general_texts.py.
#[test]
fn the_general_texts_of_a_request() {
    let reviews = json!([{
        "id": 1, "role": "self", "comment": "<p>Algemeen</p>", "updated_at": "2026-11-01T10:00:00Z",
        "created_at": "2026-11-02T10:00:00Z", "reviewer": {"id": 5, "name": "Anna de Boer"},
        "invitation": {"review_request_id": 7, "submitted_at": "2026-11-25T10:00:00Z"},
    }, {"id": 2, "created_at": "2026-11-02T10:00:00Z", "comment": null}]);
    let requests = json!([{"id": 7, "note": "<p>Zie mijn retro</p>"}, {"id": 8, "note": null}]);
    let (portflow, _asked) = server(vec![(200, reviews), (200, requests)]);
    let reviews = portflow.reviews(&token(), 1).unwrap();
    let expected = Review {
        id: 1,
        updated_at: "2026-11-01T10:00:00Z".into(),
        request_id: Some(7),
        role: "self".into(),
        author: "Anna de Boer".into(),
        date: "2026-11-25T10:00:00Z".into(),
        comment: "<p>Algemeen</p>".into(),
    };
    assert_eq!(reviews[0], expected);
    assert_eq!(
        (&*reviews[1].date, &*reviews[1].comment),
        ("2026-11-02T10:00:00Z", "")
    );
    let requests = portflow.review_requests(&token(), 1).unwrap();
    let notes: Vec<&str> = requests.iter().map(|request| &*request.note).collect();
    assert_eq!(notes, ["<p>Zie mijn retro</p>", ""]);
}

#[test]
fn a_review_without_an_id_makes_the_list_of_no_use() {
    let (portflow, _) = server(vec![(200, json!([{"id": 1}, {"id": "x"}]))]);
    assert_eq!(portflow.reviews(&token(), 1), Err(FetchError::Failed));
}

// One evaluation (spec 005, F2) ----------------------------------------------

#[test]
fn level_date_and_assessor() {
    let expected = FeedbackItem {
        kind: Kind::Assessed,
        level: Some("0".into()),
        date: "2026-10-01".into(),
        assessor: Some("Joost Hendriks".into()),
        request_id: Some(1),
        request_title: Some("OC 1ste evaluatie".into()),
        request_scored: true,
        text: Some("<p>Goed gepland</p>".into()),
    };
    assert_eq!(
        feedback_item(&item("teacher", "a", "2026-10-01")),
        Some(expected)
    );
}

#[test]
fn a_self_evaluation_has_no_assessor() {
    let item = feedback_item(&item("self", "b", "2026-10-01")).unwrap();
    assert_eq!((item.kind, item.assessor), (Kind::SelfEvaluation, None));
    assert_eq!(item.level.as_deref(), Some("1"));
}

#[test]
fn professional_tasks_are_skipped() {
    let mut item = item("teacher", "b", "2026-10-01");
    item["type"] = "sub_criterion_evaluation".into();
    assert_eq!(feedback_item(&item), None);
}

#[test]
fn what_is_missing_stays_empty() {
    let item = json!({"type": "criterion_evaluation", "evaluation": {"level": null}});
    let item = feedback_item(&item).unwrap();
    assert_eq!(
        (item.level, item.date.as_str(), item.assessor),
        (None, "", None)
    );
    let elsewhere = json!({"evaluation": {"submitted_at": "2026-03-04T00:00:00Z"}});
    assert_eq!(date(&elsewhere), "2026-03-04");
    assert_eq!(date(&json!({"date": "één dag geleden"})), "");
}

// Requests (spec 046, F10, F11) ----------------------------------------------

#[test]
fn a_request_without_all_counts_has_no_status() {
    let mut request = json!({
        "id": 1, "not_started_invitations_count": 1, "in_progress_invitations_count": 0,
        "submitted_invitations_count": 1, "denied_invitations_count": 0
    });
    let status = |request: &Value| {
        let invitations = review_request(request).unwrap().invitations;
        invitations.map(|counts| counts.status())
    };
    assert_eq!(status(&request), Some("not_started"));
    request["denied_invitations_count"] = Value::Null;
    assert_eq!(status(&request), None);
}

#[test]
fn only_open_reviewers_without_the_student() {
    let reviewer = |id: i64, name: &str, status: &str| json!({"reviewer": {"id": id, "name": name}, "status": status});
    let results = request_results(&json!({
        "title": "SW evaluatie", "created_at": "2026-11-20T09:14:38.478Z",
        "requester": {"id": 11, "name": "Sem Bakker"},
        "reviewers": [
            reviewer(30, "Ruben de Haan", "not_started"), reviewer(31, "Fleur Dijk", "submitted"),
            reviewer(32, "Joost  Visser", "in_progress"), reviewer(11, "Sem Bakker", "not_started"),
        ],
        "criteria": [
            {"name": "Samenwerken", "type": "goal", "excluded": false}, {"name": "Overzicht creëren"},
            {"name": "Plannen", "type": "goal", "excluded": true}, {"name": "X", "type": "rubric"},
        ],
    }));
    assert_eq!(results.open_reviewers, ["Ruben de Haan", "Joost Visser"]);
    assert_eq!(results.goals, ["Samenwerken", "Overzicht creëren"]);
    assert_eq!(results.created, "2026-11-20");
    assert_eq!(request_results(&Value::Null), RequestResults::default());
}

#[test]
fn requests_to_the_user() {
    let answer = json!([
        {"id": 90, "review_request_id": 7, "review_request_title": "Plannen", "status": "not_started",
         "requester": {"id": 11, "name": "Sem Bakker"}, "portfolio_id": 101,
         "created_at": "2026-11-20T09:14:38Z", "review_request_note": null},
        {"id": 91, "status": "not_started"},
    ]);
    let (portflow, asked) = server(vec![(200, answer)]);
    let requests = portflow.received_requests(&token(), "500").unwrap();
    assert!(
        asked
            .recv()
            .unwrap()
            .starts_with("/portfolios/500/progress-review/invitations/received?")
    );
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!((request.request_id, request.invitation_id), (7, Some(90)));
    assert_eq!(
        (request.student_portflow_id, request.portfolio_id),
        (Some(11), Some(101))
    );
    assert_eq!(request.note, "");
}
