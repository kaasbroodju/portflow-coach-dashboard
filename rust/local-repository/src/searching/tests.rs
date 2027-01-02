//! Translated from tests/test_ask.py: `TestReadOnly`, and what the functions read. Invented data.

use domain::LEF;
use jiff::civil::date;
use tempfile::TempDir;

use super::*;

const DATA: &str = "
INSERT INTO settings (key, value) VALUES
    ('portflow_user_name', 'Marieke Ploeg'), ('portflow_token', 'geheim-token');
INSERT INTO staff (id, name, is_coach) VALUES (1, 'Marieke Ploeg', 1);
INSERT INTO squads (id, number, name, full_name, display_name)
    VALUES (1, '04', 'Horizon', '04 Horizon', 'De Horizon');
INSERT INTO students (id, name, semester, squad_id, coach_id) VALUES
    (1, 'Lina Post', 3, 1, 1), (2, 'Sem Visser', 3, 1, 1);
INSERT INTO evaluations (id, student_id, skill, kind, level, date, assessor, review_request_id, text)
    VALUES (12, 1, 'RE', 'assessed', '2', '2026-11-02', 'Marieke Ploeg', 101, '<p>Ga dieper.</p>'),
           (11, 1, 'RE', 'self', NULL, '2026-11-02', 'Lina Post', 101, '<p>Met Korthagen.</p>'),
           (13, 2, 'PL', 'self', NULL, '2026-10-02', 'Sem Visser', 110, NULL);
INSERT INTO received_requests (review_request_id, status) VALUES (110, 'not_started'),
    (101, 'scored');
INSERT INTO request_notes (review_request_id, student_id, portfolio_id, note)
    VALUES (101, 1, 1, 'Kijk je mee?');
INSERT INTO review_comments (review_id, student_id, portfolio_id, review_request_id, role, author,
        date, text)
    VALUES (1, 1, 1, 101, 'coach', 'Marieke Ploeg', '2026-11-02', 'Een stap vooruit.');
INSERT INTO evidence_items (student_id, evidence_id, name, kind, skills, created_at)
    VALUES (1, 501, 'Retro', 'free_text', 'RE', '2026-10-20');
INSERT INTO evidence_fetches (student_id) VALUES (1);
INSERT INTO evidence_comments (comment_id, student_id, evidence_id, parent_id, created_at,
        author_name, text)
    VALUES (301, 1, 501, NULL, '2026-10-21', 'Lina Post', 'Is dit genoeg?'),
           (302, 1, 501, 301, '2026-10-22', 'Marieke Ploeg', 'Bijna.'),
           (303, 1, 999, NULL, '2026-10-20', 'Lina Post', 'Los');
INSERT INTO notes (id, student_id, squad_id, created_at, text) VALUES
    (1, NULL, 1, '2026-12-04', 'Standup'), (2, 2, NULL, '2026-12-05', 'Stage');
INSERT INTO review_drafts (review_request_id, skill, level, text, updated_at) VALUES
    (110, 'PL', 2, 'Goed.', '2026-12-11'), (120, 'PL', NULL, 'Al weg.', '2026-12-12'),
    (130, 'BD', NULL, 'Onbekend.', '2026-12-10');
INSERT INTO review_draft_extras (review_request_id, submitted_at) VALUES (120, '2026-12-13');
INSERT INTO meetings (id, name, date, start_time, end_time)
    VALUES (1, 'Standup', '2026-12-01', '09:00', '09:15');";

fn search() -> (SearchDatabase, Database, TempDir) {
    let folder = TempDir::new().unwrap();
    let database = Database::open(&folder.path().join("test.sqlite3")).unwrap();
    database.connection().execute_batch(DATA).unwrap();
    (database.for_search().unwrap(), database, folder)
}

#[test]
fn nothing_can_be_written() {
    let (search, _database, _folder) = search();
    for connection in [search.guarded(), search.own.connection()] {
        for sql in [
            "DELETE FROM notes",
            "UPDATE students SET name = 'x'",
            "INSERT INTO settings VALUES ('a', 'b')",
            "DROP TABLE notes",
            "CREATE TABLE x (y)",
        ] {
            assert!(connection.execute_batch(sql).is_err(), "{sql}");
        }
    }
    assert!(search.own.set_setting("a", "b").is_err());
}

#[test]
fn the_secrets_and_the_attendance_cannot_be_read() {
    let (search, _database, _folder) = search();
    for sql in [
        "SELECT value FROM settings",
        "SELECT count(*) FROM settings",
        "SELECT * FROM meetings",
        "SELECT * FROM attendance",
        "SELECT (SELECT value FROM settings LIMIT 1) FROM notes",
        "ATTACH DATABASE ':memory:' AS other",
        "PRAGMA query_only = OFF",
    ] {
        assert!(search.guarded().prepare(sql).is_err(), "{sql}");
    }
}

#[test]
fn what_can_be_searched() {
    let (search, database, _folder) = search();
    let evaluations = search.evaluations().unwrap();
    let found = evaluations.iter().map(|found| {
        let evaluation = &found.written.evaluation;
        (evaluation.id, &*found.student_name, &*found.written.text)
    });
    let found: Vec<_> = found.collect();
    assert_eq!(
        found,
        [
            (13, "Sem Visser", ""),
            (11, "Lina Post", "<p>Met Korthagen.</p>"),
            (12, "Lina Post", "<p>Ga dieper.</p>"),
        ]
    );
    assert_eq!(search.waiting().unwrap(), HashSet::from([110]));
    let note = search.request_note(101).unwrap();
    assert_eq!(note.as_deref(), Some("Kijk je mee?"));
    assert_eq!(search.request_note(110).unwrap(), None);
    let general = search.general_comments(101).unwrap();
    assert_eq!((general.len(), general[0].is_student), (1, false));

    let comments = search.comments().unwrap();
    let ids: Vec<i64> = comments.iter().map(|comment| comment.id).collect();
    assert_eq!(ids, [302, 301, 303]);
    assert_eq!(comments[0].question.as_deref(), Some("Is dit genoeg?"));
    assert_eq!(
        (&*comments[0].evidence, &*comments[2].evidence),
        ("Retro", "")
    );
    assert_eq!(search.evidence().unwrap()[0].name, "Retro");
    assert_eq!(search.with_evidence().unwrap(), HashSet::from([1]));

    let notes = search.notes().unwrap();
    let about: Vec<&str> = notes.iter().map(|note| &*note.about).collect();
    assert_eq!(about, ["Sem Visser", "De Horizon"]);
    assert!(notes[1].names.contains("04 Horizon"));
    assert!(search.uses_notes());
    database.set_setting("notes_enabled", "0").unwrap();
    assert!(!search.uses_notes());

    let drafts = search.drafts().unwrap();
    assert_eq!(drafts.len(), 2, "not what was submitted");
    assert_eq!(drafts[0].student, Some((2, "Sem Visser".into())));
    assert_eq!((drafts[0].level, &drafts[1].student), (Some(2), &None));
}

#[test]
fn the_dashboard_itself_knows_the_user_and_the_levels() {
    let (search, _database, _folder) = search();
    let period = search.period(date(2026, 12, 17));
    assert_eq!(period.text(), "1 september 2026 – 31 januari 2027");
    let overview = search.overview(&LEF, period).unwrap();
    assert_eq!(overview.user.as_deref(), Some("Marieke Ploeg"));
    let cell = overview.students[0].progress.cell("RE").unwrap();
    assert_eq!(cell.text(), "2");
}

/// The window can hide names; the model on this computer gets the real ones.
#[test]
fn hidden_names_are_real_here() {
    let (_, database, _folder) = search();
    let window = database.for_window().unwrap();
    let search = window.for_search().unwrap();
    assert_eq!(search.notes().unwrap()[0].about, "Sem Visser");
}
