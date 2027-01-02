//! Translated from tests/test_portflow_link.py, and from the parts of test_fetch.py,
//! test_faster_refresh.py and test_simple_start.py about storing. All names are invented.

use std::collections::HashMap;
use std::path::PathBuf;

use domain::{
    Kind, LEF, NewEvaluation, Outcome, ReceivedRequest, SharedStudent, StudentStore, name_key,
};
use jiff::Timestamp;
use local_repository::Database;
use rusqlite::types::FromSql;
use rusqlite::{Connection, params};

struct Case {
    database: Database,
    path: PathBuf,
    _folder: tempfile::TempDir,
}

impl Case {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.sqlite3");
        Self {
            database: Database::open(&path).unwrap(),
            path,
            _folder: folder,
        }
    }

    fn sql(&self) -> Connection {
        Connection::open(&self.path).unwrap()
    }

    fn add(&self, name: &str, portflow_id: Option<i64>) -> i64 {
        let db = self.sql();
        let sql = "INSERT INTO students (name, portflow_user_id) VALUES (?1, ?2)";
        db.execute(sql, params![name, portflow_id]).unwrap();
        db.last_insert_rowid()
    }

    fn one<T: FromSql>(&self, sql: &str) -> T {
        self.sql().query_row(sql, [], |row| row.get(0)).unwrap()
    }

    fn link_of(&self, student: i64) -> (Option<i64>, Vec<i64>) {
        let link = format!("SELECT portflow_user_id FROM students WHERE id = {student}");
        let db = self.sql();
        let sql = "SELECT portfolio_id FROM student_portfolios WHERE student_id = ?1 ORDER BY 1";
        let mut query = db.prepare(sql).unwrap();
        let portfolios = query.query_map([student], |row| row.get(0)).unwrap();
        (self.one(&link), portfolios.map(Result::unwrap).collect())
    }
}

fn now() -> Timestamp {
    "2026-11-09T13:32:00Z".parse().unwrap()
}

fn shared(portflow_id: i64, name: &str, portfolios: &[i64]) -> SharedStudent {
    SharedStudent {
        portflow_id,
        name: name.into(),
        portfolios: portfolios.into(),
    }
}

fn shares() -> Vec<SharedStudent> {
    vec![
        shared(11, "Anna de Böer", &[101, 102]),
        shared(12, "Bram Visser", &[103]),
        shared(13, "Cas Jansen", &[104]),
        shared(14, "Cas Jansen", &[105]),
    ]
}

fn assessed(skill: &'static str, assessor: &str) -> NewEvaluation {
    NewEvaluation {
        skill,
        kind: Kind::Assessed,
        level: Some("1".into()),
        date: "2026-10-01".into(),
        assessor: Some(assessor.into()),
        request_id: Some(1),
        request_title: None,
        request_status: Some("scored".into()),
        text: None,
        open_reviewers: Vec::new(),
    }
}

fn fetched(evaluations: Vec<NewEvaluation>, signature: &str) -> Outcome {
    Outcome::Fetched {
        evaluations,
        signatures: HashMap::from([(101, Some(signature.into()))]),
    }
}

// Linking (spec 015) ---------------------------------------------------------

#[test]
fn links_a_name_without_capitals_spaces_and_accents() {
    let case = Case::new();
    let anna = case.add("anna  de boer", None);
    case.database.link_shared(&shares()).unwrap();
    assert_eq!(case.link_of(anna), (Some(11), vec![101, 102]));
}

#[test]
fn two_shared_students_with_the_same_name_are_not_linked_or_added() {
    let case = Case::new();
    let cas = case.add("Cas Jansen", None);
    case.database.link_shared(&shares()).unwrap();
    assert_eq!(case.link_of(cas), (None, vec![]));
    let sql = "SELECT COUNT(*) FROM students WHERE name = 'Cas Jansen'";
    assert_eq!(case.one::<i64>(sql), 1);
}

#[test]
fn a_shared_student_is_not_linked_twice() {
    let case = Case::new();
    let first = case.add("Bram Visser", Some(12));
    let second = case.add("Bram Visser", None);
    case.database.link_shared(&shares()).unwrap();
    assert_eq!(case.link_of(first), (Some(12), vec![103]));
    assert_eq!(case.link_of(second), (None, vec![]));
}

#[test]
fn adds_who_is_not_in_the_dashboard_yet_only_once() {
    let case = Case::new();
    let added = case.database.link_shared(&shares()).unwrap();
    assert_eq!(added.len(), 4);
    assert_eq!(case.database.link_shared(&shares()).unwrap(), [0; 0]);
    let more = [shared(11, "Anna de Böer", &[101, 102, 109])];
    case.database.link_shared(&more).unwrap();
    assert_eq!(case.link_of(added[0]).1, [101, 102, 109], "a new portfolio");
}

#[test]
fn tracks_the_linked_students_but_no_demo_students() {
    let case = Case::new();
    case.add("Niet Gekoppeld", None);
    case.database.link_shared(&shares()[..2]).unwrap();
    let db = case.sql();
    db.execute(
        "UPDATE students SET is_hidden = 1 WHERE name = 'Bram Visser'",
        [],
    )
    .unwrap();
    let students = case.database.tracked_students().unwrap();
    let names = students
        .iter()
        .map(|student| (name_key(&student.name), student.is_hidden));
    let expected = [
        ("anna de boer".to_string(), false),
        ("bram visser".into(), true),
    ];
    assert_eq!(names.collect::<Vec<_>>(), expected);
    assert_eq!(students[0].portfolios, [(101, None), (102, None)]);
    assert!(!students[0].was_fetched);
    db.execute("UPDATE students SET is_demo = 1", []).unwrap();
    assert_eq!(case.database.tracked_students().unwrap(), []);
}

// Storing what was fetched (specs 005 and 047) -------------------------------

#[test]
fn new_evaluations_replace_the_old_ones() {
    let case = Case::new();
    let student = case.database.link_shared(&shares()[..1]).unwrap()[0];
    let save = |outcome| {
        case.database
            .save_outcome(student, &outcome, now())
            .unwrap()
    };
    let open = NewEvaluation {
        kind: Kind::SelfEvaluation,
        open_reviewers: vec!["Ruben de Haan".into()],
        ..assessed("OC", "")
    };
    save(fetched(vec![assessed("KO", "Joost Hendriks"), open], "a"));
    let reviewers = "SELECT open_reviewers FROM evaluations WHERE kind = 'self'";
    assert_eq!(case.one::<String>(reviewers), r#"["Ruben de Haan"]"#);
    let reviewers = "SELECT open_reviewers FROM evaluations WHERE kind = 'assessed'";
    assert_eq!(case.one::<Option<String>>(reviewers), None);
    let tracked = &case.database.tracked_students().unwrap()[0];
    assert!(tracked.was_fetched);
    assert_eq!(tracked.portfolios, [(101, Some("a".into())), (102, None)]);
    save(fetched(vec![], "b"));
    assert_eq!(case.one::<i64>("SELECT COUNT(*) FROM evaluations"), 0);
}

#[test]
fn a_failure_keeps_the_data_and_clears_the_fingerprint() {
    let case = Case::new();
    let student = case.database.link_shared(&shares()[..1]).unwrap()[0];
    let save = |outcome| {
        case.database
            .save_outcome(student, &outcome, now())
            .unwrap()
    };
    for outcome in [Outcome::Failed, Outcome::NoAccess] {
        save(fetched(vec![assessed("KO", "Joost Hendriks")], "a"));
        assert!(case.one::<bool>("SELECT has_access FROM students"));
        save(outcome);
        assert_eq!(case.one::<i64>("SELECT COUNT(*) FROM evaluations"), 1);
        assert_eq!(
            case.one::<i64>("SELECT COUNT(signature) FROM student_portfolios"),
            0
        );
    }
    assert!(!case.one::<bool>("SELECT has_access FROM students"));
}

#[test]
fn students_with_a_request_after_their_last_fetch() {
    let case = Case::new();
    let added = case.database.link_shared(&shares()).unwrap();
    for student in &added {
        case.database.mark_checked(*student, now()).unwrap();
    }
    let request = |request_id, student: i64, status: &str, created_at: &str| ReceivedRequest {
        request_id,
        invitation_id: None,
        title: "Verzoek".into(),
        student_name: String::new(),
        student_portflow_id: Some(student),
        portfolio_id: None,
        status: status.into(),
        created_at: created_at.into(),
        note: String::new(),
    };
    let requests = [
        request(1, 11, "in_progress", "2026-11-09T14:00:00Z"),
        request(2, 12, "submitted", "2026-11-09T14:00:00Z"),
        request(3, 13, "not_started", "2026-11-09T13:00:00Z"),
        request(4, 14, "not_started", "2026-11-09T13:40:00Z"),
    ];
    case.database.save_received_requests(&requests).unwrap();
    assert_eq!(
        case.database.students_behind().unwrap(),
        [added[3], added[0], added[2]],
        "the last one waits for the self-evaluation (spec 091, F4)"
    );
    case.database
        .save_received_requests(&requests[1..2])
        .unwrap();
    assert_eq!(case.database.students_behind().unwrap(), [0; 0]);
}

// Assessors (spec 019, F11) --------------------------------------------------

#[test]
fn found_assessors_get_a_role_and_are_added_once() {
    let case = Case::new();
    let student = case.database.link_shared(&shares()[..1]).unwrap()[0];
    let names = [
        "Carla Coach",
        "Gerrit  Gildemeester",
        "Kevin Brandsma",
        "Marieke Ploeg",
    ];
    let mut evaluations: Vec<_> = names.iter().map(|name| assessed("SW", name)).collect();
    evaluations.push(assessed("OC", "gerrit gildemeester"));
    case.database
        .save_outcome(student, &fetched(evaluations, "a"), now())
        .unwrap();
    let exclude = "INSERT INTO excluded_assessors VALUES ('kevin brandsma', 'Kevin Brandsma')";
    case.sql().execute(exclude, []).unwrap();
    for _ in 0..2 {
        case.database
            .add_found_assessors(&LEF, Some("Marieke Ploeg"))
            .unwrap();
        let staff = "SELECT group_concat(name || is_coach || is_guild_master) FROM
                     (SELECT * FROM staff ORDER BY name)";
        assert_eq!(
            case.one::<String>(staff),
            "Carla Coach10,Gerrit Gildemeester11"
        );
    }
}
