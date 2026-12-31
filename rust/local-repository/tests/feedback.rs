//! Translated from tests/test_feedback_requests.py, as far as it is about what is stored. All
//! names are invented.

use domain::{
    AskedGoal, EvidenceComment, FeedbackComment, FeedbackDetails, FeedbackInvitation,
    FeedbackStore, Invitee, Settings, use_feedback_requests, uses_feedback_requests,
};
use local_repository::Database;
use rusqlite::Connection;
use tempfile::TempDir;

fn database() -> (Database, Connection, TempDir) {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("test.sqlite3");
    let database = Database::open(&path).unwrap();
    (database, Connection::open(path).unwrap(), folder)
}

fn invitation(id: i64, is_completed: bool) -> FeedbackInvitation {
    FeedbackInvitation {
        id,
        request: 70 + id,
        comment: Some(710),
        portfolio: 101,
        recipient: Some(500),
        student_portflow_id: Some(11),
        student_name: "Sanne de Vries".into(),
        resource_type: "EvidenceVersion".into(),
        resource: Some(900),
        resource_name: "Pitch".into(),
        is_completed,
        created_at: format!("2026-12-{:02}T10:00:00Z", 20 - id),
        due_date: Some("2026-12-30".into()),
    }
}

fn details() -> FeedbackDetails {
    FeedbackDetails {
        question: "<p>Hoe?</p>".into(),
        evidence: Some(77),
        version: Some(2),
        goals: vec![AskedGoal {
            id: 5,
            name: "Boodschap Delen".into(),
            sub_goals: vec![41],
        }],
        invitees: vec![Invitee {
            id: 600,
            name: "Ruud Collega".into(),
            role: "assessor".into(),
            is_completed: true,
        }],
        comments: vec![FeedbackComment {
            is_reply: true,
            comment: EvidenceComment {
                id: 900,
                parent_id: Some(710),
                text: "<p>Sterk</p>".into(),
                created_at: "2026-12-12T10:00:00Z".into(),
                author_id: Some(600),
                author_name: "Ruud Collega".into(),
                author_role: "assessor".into(),
                ..EvidenceComment::default()
            },
        }],
    }
}

fn ids(database: &Database) -> Vec<i64> {
    let stored = database.feedback_requests().unwrap().requests;
    stored.iter().map(|request| request.invitation.id).collect()
}

#[test]
fn it_is_on_unless_turned_off() {
    let (database, _sql, _folder) = database();
    assert!(uses_feedback_requests(&database));
    use_feedback_requests(&database, false).unwrap();
    assert!(!uses_feedback_requests(&database));
    use_feedback_requests(&database, true).unwrap();
    assert!(uses_feedback_requests(&database));
}

#[test]
fn everything_comes_back_as_it_was_stored() {
    let (database, sql, _folder) = database();
    let empty = database.feedback_requests().unwrap();
    assert!(!empty.were_fetched);
    database
        .set_setting("portflow_user_name", "Pim Docent")
        .unwrap();
    sql.execute_batch(
        "INSERT INTO staff (id, name, is_coach) VALUES (1, 'Pim Docent', 1);
         INSERT INTO students (id, name, semester, portflow_user_id, coach_id)
         VALUES (8, 'Sanne de Vries', 3, 11, 1);",
    )
    .unwrap();
    database
        .save_feedback_invitations(&[invitation(2, false), invitation(1, false)], false)
        .unwrap();
    database.save_feedback_details(1, &Ok(details())).unwrap();
    let stored = database.feedback_requests().unwrap();
    assert!(stored.were_fetched);
    assert_eq!(stored.user.as_deref(), Some("Pim Docent"));
    assert_eq!(stored.staff.len(), 1);
    let first = &stored.requests[0];
    assert_eq!(first.invitation, invitation(1, false), "the newest first");
    assert_eq!(first.fetched, Some(Ok(())));
    assert_eq!(first.details, details());
    assert_eq!(
        (first.student, first.coach.as_deref()),
        (Some(8), Some("Pim Docent"))
    );
    assert_eq!(stored.requests[1].fetched, None);

    // A problem keeps the older details, and a new list too.
    database
        .save_feedback_details(1, &Err("Niet te openen".into()))
        .unwrap();
    database
        .save_feedback_invitations(&[invitation(1, false)], false)
        .unwrap();
    let stored = database.feedback_requests().unwrap().requests;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].fetched, Some(Err("Niet te openen".into())));
    assert_eq!(stored[0].details, details());
}

#[test]
fn a_request_that_is_gone_takes_its_draft_along() {
    let (database, sql, _folder) = database();
    let all = [
        invitation(1, false),
        invitation(2, false),
        invitation(3, true),
    ];
    database.save_feedback_invitations(&all, false).unwrap();
    let draft = [("algemeen", " Goed "), ("5", "  ")];
    let draft = draft.map(|(part, text)| (part.to_string(), text.to_string()));
    database.save_feedback_draft(1, &draft.into()).unwrap();
    let kept = &database.feedback_requests().unwrap().requests[0].draft;
    let kept: Vec<_> = kept.iter().map(|(part, text)| (&**part, &**text)).collect();
    assert_eq!(kept, [("algemeen", "Goed")], "an empty text is not stored");

    // The completed ones could not be fetched.
    database
        .save_feedback_invitations(&[invitation(2, false)], true)
        .unwrap();
    assert_eq!(ids(&database), [2, 3]);
    let count = "SELECT COUNT(*) FROM feedback_drafts";
    let drafts: i64 = sql.query_row(count, [], |row| row.get(0)).unwrap();
    assert_eq!(drafts, 0);
    database
        .save_feedback_invitations(&[invitation(2, false)], false)
        .unwrap();
    assert_eq!(ids(&database), [2]);
}

#[test]
fn completing_keeps_the_draft() {
    let (database, _sql, _folder) = database();
    let all = [invitation(1, false)];
    database.save_feedback_invitations(&all, false).unwrap();
    let draft = [("algemeen".to_string(), "Half af".to_string())];
    database.save_feedback_draft(1, &draft.into()).unwrap();
    database.mark_feedback_completed(1).unwrap();
    let stored = &database.feedback_requests().unwrap().requests[0];
    assert!(stored.invitation.is_completed);
    assert_eq!(stored.draft["algemeen"], "Half af");
}
