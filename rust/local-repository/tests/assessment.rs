//! Translated from tests/test_evaluation_page.py and test_portflow_send.py, about storing.
//! All names are invented.

use domain::{AssessmentStore, Draft, DraftSkill, LEF, RequestState, SubmitRole};
use jiff::tz::TimeZone;
use local_repository::Database;
use rusqlite::Connection;
use tempfile::TempDir;

/// Request 70 is to the user and about PL; 90 is of a student who is not in the dashboard.
fn database(folder: &TempDir) -> (Database, Connection) {
    let path = folder.path().join("test.sqlite3");
    let database = Database::open(&path).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "INSERT INTO staff (id, name, is_coach) VALUES (5, 'Sam de Vries', 1);
             INSERT INTO settings (key, value) VALUES ('portflow_user_name', 'sam de vries');
             INSERT INTO students (id, name, portflow_user_id, coach_id)
             VALUES (1, 'Lotte Bakker', 11, 5);
             INSERT INTO evaluations (student_id, skill, kind, level, date, review_request_id,
                 review_request_title, review_request_status, text)
             VALUES (1, 'PL', 'self', '2', '2026-10-10', 70, 'PL', 'not_started', '<p>Plan</p>'),
                    (1, 'KO', 'self', '1', '2026-10-10', 75, 'KO', 'not_started', NULL);
             INSERT INTO request_notes (review_request_id, student_id, portfolio_id, note)
             VALUES (75, 1, 101, '<p>Voor een ander</p>');
             INSERT INTO received_requests (review_request_id, title, student_name,
                 student_portflow_id, portfolio_id, status, created_at, note, invitation_id)
             VALUES (70, 'PL', 'Lotte Bakker', 11, 101, 'not_started', '2026-10-10', NULL, 555),
                    (90, 'Nieuw', 'Iemand Anders', 99, 303, 'not_started', '2026-10-10', '', 556);",
        )
        .unwrap();
    (database, connection)
}

#[test]
fn everything_about_one_request() {
    let folder = TempDir::new().unwrap();
    let (database, _) = database(&folder);
    let page = |request| {
        let stored = database.stored_request(request).unwrap()?;
        stored.page(&LEF, &TimeZone::UTC)
    };
    let mine = page(70).unwrap();
    assert_eq!(
        (mine.student, &*mine.student_name),
        (Some(1), "Lotte Bakker")
    );
    assert_eq!(mine.state, RequestState::ToFillIn);
    assert_eq!(mine.role, SubmitRole::Coach);
    assert_eq!(mine.skills.len(), 1);
    assert_eq!(mine.note, domain::Note::NotFetched);
    let ids = mine.ids.unwrap();
    assert_eq!((ids.invitation, ids.portfolio), (555, 101));

    let other = page(75).unwrap();
    assert_eq!(other.state, RequestState::WithColleague);
    assert!(matches!(other.note, domain::Note::Text(note) if note.len() == 1));

    let unknown_student = page(90).unwrap();
    assert_eq!(unknown_student.student, None);
    assert_eq!(unknown_student.student_name, "Iemand Anders");
    assert_eq!(page(12345), None);
}

#[test]
fn the_draft_is_kept() {
    let folder = TempDir::new().unwrap();
    let (database, connection) = database(&folder);
    let part = |level, text: &str| DraftSkill {
        level,
        text: text.into(),
    };
    let mut draft = Draft {
        general: "Mooi semester".into(),
        skills: [
            ("PL".into(), part(Some(2), " Plant zelfstandig\n")),
            ("KO".into(), part(None, " ")),
        ]
        .into(),
    };
    database.save_draft(70, &draft).unwrap();
    database.mark_sent(70, "2026-12-14T14:42:00Z").unwrap();
    let stored = database.stored_request(70).unwrap().unwrap();
    assert_eq!(stored.draft, draft.trimmed());
    assert_eq!(stored.draft.skills["PL"].text, "Plant zelfstandig");

    draft.skills.clear();
    draft.general = "Anders".into();
    database.save_draft(70, &draft).unwrap();
    database.mark_submitted(70, "2026-12-15T10:00:00Z").unwrap();
    let stored = database.stored_request(70).unwrap().unwrap();
    assert_eq!(stored.draft, draft);
    assert_eq!(stored.sent_at.as_deref(), Some("2026-12-14T14:42:00Z"));
    assert_eq!(stored.submitted_at.as_deref(), Some("2026-12-15T10:00:00Z"));
    let rows = "SELECT COUNT(*) FROM review_drafts";
    let rows: i64 = connection.query_row(rows, [], |row| row.get(0)).unwrap();
    assert_eq!(rows, 0);
}
