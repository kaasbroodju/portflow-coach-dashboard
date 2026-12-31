//! Hiding the names of students (spec 033). Translated from tests/test_hide_names.py; all names
//! are invented.

use std::collections::BTreeMap;
use std::fmt::Debug;

use domain::{
    AiStore, AssessmentStore, ColumnStore, Draft, EvaluationStore, EvidenceStore, FeedbackStore,
    LEF, ManagementStore, OverviewStore, Period, Settings, ShownNames, StaffStore,
    StudentDetailsStore,
};
use jiff::civil::date;
use local_repository::Database;
use tempfile::TempDir;

const NAMES: [&str; 5] = [
    "Lotte Bakker",
    "Sem de Wit",
    "Noor van 't Hof",
    "Zoë Jansen",
    "Daan Onbekend",
];

fn database() -> (TempDir, Database, Database) {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("test.sqlite3");
    let database = Database::open(&path).unwrap();
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection
        .execute_batch(
            r#"INSERT INTO settings VALUES ('portflow_user_name', 'Marieke Ploeg');
            INSERT INTO staff (name, is_coach) VALUES ('Joost Visser', 1), ('Sem de Wit', 1);
            INSERT INTO students (id, name, semester, notes) VALUES
                (1, 'Lotte Bakker', 3, 'Werkt met Sem de Wit'), (2, 'Sem de Wit', 3, NULL),
                (3, 'Noor van ''t Hof', 3, NULL), (4, 'Zoë Jansen', 3, NULL);
            INSERT INTO evaluations (student_id, skill, kind, level, date, review_request_id,
                review_request_title, review_request_status, open_reviewers, assessor) VALUES
                (1, 'SW', 'self', '1', '2026-11-03', 5, 'Samenwerken - Lotte Bakker - 3-11-2026',
                 'submitted', '["Zo\u00eb Jansen"]', NULL),
                (1, 'SW', 'coach', '1', '2026-11-03', 5, 'Samenwerken - Lotte Bakker - 3-11-2026',
                 'submitted', NULL, 'Joost Visser');
            INSERT INTO received_requests (review_request_id, title, student_name,
                student_portflow_id, status, created_at) VALUES
                (5, 'Samenwerken - Lotte Bakker - 3-11-2026', 'Lotte Bakker', NULL, 'not_started',
                 '2026-11-03T10:00:00Z'),
                (6, 'Plannen', 'Daan Onbekend', 77, 'not_started', '2026-11-04T10:00:00Z');
            INSERT INTO feedback_invitations (invitation_id, request_id, portfolio_id,
                student_name, resource_name, invitees)
                SELECT 9, 1, 5, 'Daan Onbekend', 'Verslag van Lotte Bakker',
                '[{"id": 1, "name": "Zo\u00eb Jansen"}]';"#,
        )
        .unwrap();
    let window = database.for_window().unwrap();
    (folder, database, window)
}

/// Everything that the window can read.
fn everything(database: &Database) -> String {
    fn read<T: Debug>(result: Result<T, domain::StoreError>) -> String {
        format!("{:#?}\n", result.unwrap())
    }
    let period = Period {
        start: date(2026, 9, 1),
        end: date(2027, 1, 31),
    };
    let students = (1..=4).flat_map(|student| {
        [
            read(database.student_page(&LEF, period, student)),
            read(database.student_details(student)),
            read(EvidenceStore::evidence(database, student)),
        ]
    });
    let mut all: Vec<String> = students.collect();
    all.extend([
        read(OverviewStore::overview(database, &LEF, period)),
        read(database.requests_to_me()),
        read(database.request_histories()),
        read(database.assessment_history()),
        read(database.stored_request(5)),
        read(database.feedback_requests()),
        read(database.lists()),
        read(database.staff(&LEF, period)),
        read(database.student_choices()),
        read(database.own_columns()),
        read(database.choice_lists()),
        read(database.log_lines()),
        read(AiStore::overview(database, 5)),
        read(database.ai_request(5)),
    ]);
    all.concat()
}

#[test]
fn nothing_that_the_window_reads_has_a_name() {
    let (_folder, database, window) = database();
    assert!(!window.are_hidden(), "off at the start");
    let shown = everything(&window);
    for name in NAMES {
        assert!(shown.contains(name), "{name} is in the test");
    }
    window.hide(true).unwrap();
    let hidden = everything(&window);
    for name in NAMES {
        assert!(!hidden.contains(name), "{name}");
    }
    assert!(hidden.contains("Samenwerken - Student 1 - 3-11-2026"));
    assert!(hidden.contains("Student 5"), "a sender who is not followed");
    assert!(hidden.contains("Joost Visser"), "staff stays visible");
    // The rest of the dashboard goes on with the real names.
    assert_eq!(everything(&database), shown);
    window.hide(false).unwrap();
    assert_eq!(everything(&window), shown);
}

#[test]
fn what_is_saved_has_the_real_names() {
    let (_folder, database, window) = database();
    window.hide(true).unwrap();
    let (mut details, _) = window.student_details(1).unwrap().unwrap();
    assert_eq!(details.name, "Student 1");
    assert_eq!(details.notes, "Werkt met Student 2");
    details.notes += ". Demo";
    window.save_student(Some(1), &details).unwrap();
    let (details, _) = database.student_details(1).unwrap().unwrap();
    assert_eq!(details.name, "Lotte Bakker");
    assert_eq!(details.notes, "Werkt met Sem de Wit. Demo");

    let draft = Draft {
        general: "Goed samengewerkt met Student 4.".into(),
        ..Draft::default()
    };
    window.save_draft(5, &draft).unwrap();
    let stored = format!("{:?}", database.stored_request(5).unwrap());
    assert!(stored.contains("Goed samengewerkt met Zoë Jansen."));
    let answer = BTreeMap::from([("comment".to_string(), "Dag Student 5".to_string())]);
    window.save_feedback_draft(9, &answer).unwrap();
    let stored = format!("{:?}", database.feedback_requests().unwrap());
    assert!(stored.contains("Dag Daan Onbekend"));
}

#[test]
fn everyone_keeps_their_number() {
    let (_folder, _, window) = database();
    window.hide(true).unwrap();
    let new = domain::StudentDetails {
        name: "Milan Verzonnen".into(),
        ..Default::default()
    };
    let new = window.save_student(None, &new).unwrap();
    let (details, _) = window.student_details(new).unwrap().unwrap();
    assert_eq!(details.name, "Student 6");
    assert_eq!(window.real("Student 5"), "Daan Onbekend");
    assert_eq!(
        window.shown("Marieke Ploeg en daan onbekend"),
        "Marieke Ploeg en Student 5"
    );
    assert_eq!(
        window.setting("portflow_user_name").as_deref(),
        Some("Marieke Ploeg")
    );
}
