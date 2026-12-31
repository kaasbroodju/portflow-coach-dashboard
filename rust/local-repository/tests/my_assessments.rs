//! What is stored for "Mijn beoordelingen" (spec 084). All names are invented.

use domain::{
    Denial, EvaluationStore, SharedStudent, StudentStore, show_all_assessments,
    shows_all_assessments,
};
use local_repository::Database;

#[test]
fn the_requests_that_the_user_denied() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("test.sqlite3");
    let database = Database::open(&path).unwrap();
    let shared = [SharedStudent {
        portflow_id: 11,
        name: "Lotte Bakker".into(),
        portfolios: vec![5],
    }];
    let student = database.link_shared(&shared).unwrap()[0];
    let denial = |request| Denial {
        request,
        student,
        created: "2026-10-02".into(),
        skills: vec!["PL".into(), "FO".into()],
    };
    database.save_denial(5, &denial(1), 1, true).unwrap();
    database.save_denial(5, &denial(2), 2, false).unwrap();
    let known = database.known_denials().unwrap();
    assert_eq!((known[&1], known[&2]), (1, 2));
    let history = database.assessment_history().unwrap();
    assert_eq!(history.denials, [denial(1)], "a colleague denied the other");
    assert_eq!(history.students[0].portflow_id, Some(11));

    // As the Python app stored it.
    let connection = rusqlite::Connection::open(&path).unwrap();
    let sql = "UPDATE denied_requests SET created_at = '2026-10-02T08:00:00Z'";
    connection.execute(sql, []).unwrap();
    assert_eq!(database.assessment_history().unwrap().denials, [denial(1)]);

    assert!(!shows_all_assessments(&database));
    show_all_assessments(&database, true).unwrap();
    assert!(shows_all_assessments(&database));
}
