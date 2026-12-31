use domain::{FeedbackAnswer, FetchError, GoalAnswer, PortflowFeedback, ReviewError, SubmitRole};
use serde_json::{Value, json};

use crate::testing::{conversation, server, token};

fn invitation(id: i64, completed: bool) -> Value {
    json!({
        "id": id, "portfolio_id": 101, "recipient_id": 500, "completed": completed,
        "created_at": "2026-12-10T10:00:00Z",
        "request": {
            "id": 71, "comment_id": 710, "portfolio_owner_id": 11,
            "portfolio_owner_name": " Sanne de Vries ", "portfolio_id": 101, "resource_id": 900,
            "resource_name": "Pitch", "resource_type": "EvidenceVersion",
            "suggested_due_date": null,
        },
    })
}

#[test]
fn the_open_and_the_completed_requests() {
    let incomplete = json!({"id": 9, "request": {}});
    let (portflow, asked) = server(vec![
        (200, json!([invitation(1, false), incomplete, "?"])),
        (200, json!(vec![invitation(3, true); 50])),
    ]);
    let open = portflow.feedback_invitations(&token(), false).unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(
        (open[0].id, open[0].request, open[0].comment),
        (1, 71, Some(710))
    );
    assert_eq!(open[0].student_name, "Sanne de Vries");
    assert_eq!((open[0].is_completed, &open[0].due_date), (false, &None));
    let order = "&order_by=created_at&order_direction=desc&page=1&per_page=50";
    let path = format!("/feedback-request/invitations?completed=false{order}");
    assert_eq!(asked.recv().unwrap(), path);

    // Only one page, also when it is full.
    let completed = portflow.feedback_invitations(&token(), true).unwrap();
    assert_eq!(completed.len(), 50);
    let path = format!("/feedback-request/invitations?completed=true{order}");
    assert_eq!(asked.recv().unwrap(), path);
}

#[test]
fn a_question_with_what_was_asked_to_whom() {
    let question = json!({
        "id": 710, "comment_type": "feedback_request", "text": "<p>Hoe?</p>", "child_count": 1,
        "evidence_version": {"version_number": 2},
        "feedback_request": {
            "goals": [{"id": 5, "name": "Boodschap Delen", "sub_goals": [{"id": 41}, {}]}, {}],
            "invitees": [
                {"id": 500, "name": "Pim Docent", "current_role": "coach"},
                {"id": 600, "name": "Ruud Collega", "current_role": "assessor"},
            ],
            "invitations": [{"id": 1, "recipient_id": 600, "completed": true}],
        },
    });
    let remark = json!({"id": 800, "comment_type": "comment"});
    let page = json!([question, remark]);
    let (portflow, asked) = server(vec![
        (
            200,
            json!({"commentable_type": "Evidence", "commentable_id": 77}),
        ),
        (
            200,
            json!({"commentable_type": "Collection", "commentable_id": 77}),
        ),
        (200, page.clone()),
        (200, page),
        (403, json!({})),
        (403, json!({})),
        (403, json!({})),
    ]);
    let evidence = portflow.evidence_of_comment(&token(), 101, 710);
    assert_eq!(evidence, Ok(Some(77)));
    assert_eq!(asked.recv().unwrap(), "/portfolios/101/comments/710");
    assert_eq!(portflow.evidence_of_comment(&token(), 101, 710), Ok(None));

    let comments = portflow.comments_on_evidence(&token(), 101, 77).unwrap();
    let question = &comments[0];
    assert!(question.found.has_replies);
    assert_eq!(question.found.comment.version, Some(2));
    assert_eq!(question.goals.len(), 1);
    assert_eq!(question.goals[0].sub_goals, [41]);
    let done: Vec<bool> = question
        .invitees
        .iter()
        .map(|one| one.is_completed)
        .collect();
    assert_eq!(done, [false, true]);
    assert!(comments[1].goals.is_empty());

    let refused = portflow.comments_on_collection(&token(), 102, 300);
    assert_eq!(refused, Err(FetchError::Forbidden));
    let last = asked.iter().last().unwrap();
    assert!(
        last.starts_with("/portfolios/102/collections/300/comments?"),
        "{last}"
    );
}

#[test]
fn an_answer_goes_once_and_as_it_should() {
    let (portflow, asked) = conversation(vec![(204, Value::Null), (500, Value::Null)]);
    let goal = |goal, text: &str, sub_goals: &[i64]| GoalAnswer {
        goal,
        text: text.into(),
        sub_goals: sub_goals.to_vec(),
    };
    let answer = FeedbackAnswer {
        portfolio: 101,
        request: 71,
        role: SubmitRole::Assessor,
        text: "<p>Goed</p>".into(),
        goals: vec![goal(4, "", &[41]), goal(5, "<p>Helder</p>", &[])],
    };
    assert_eq!(portflow.answer_feedback(&token(), &answer), Ok(()));
    let question = asked.recv().unwrap();
    assert_eq!(
        question.line,
        "POST /portfolios/101/feedback-requests/71/responses"
    );
    let expected = json!({
        "text": "<p>Goed</p>", "attachments": [], "created_by_role": "assessor",
        "goal_responses": [
            {
                "requested_goal_id": 4, "text": "",
                "sub_goal_responses": [{"requested_sub_goal_id": 41, "text": ""}],
            },
            {"requested_goal_id": 5, "text": "<p>Helder</p>", "sub_goal_responses": []},
        ],
    });
    assert_eq!(question.body, expected);
    let failed = portflow.answer_feedback(&token(), &answer);
    assert_eq!(failed, Err(ReviewError::Refused(500)));
    assert_eq!(asked.iter().count(), 1, "it does not try again");
}

#[test]
fn completing_without_an_answer() {
    let (portflow, asked) = conversation(vec![(200, json!({})), (401, json!({}))]);
    assert_eq!(portflow.complete_feedback(&token(), 1), Ok(()));
    let question = asked.recv().unwrap();
    assert_eq!(question.line, "PUT /feedback-request/invitations/1");
    assert_eq!(question.body, json!({"completed": true}));
    let failed = portflow.complete_feedback(&token(), 1);
    assert_eq!(failed, Err(ReviewError::Unauthorized));
}
