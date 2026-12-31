//! Translated from tests/test_evidence.py, about storing. All names are invented.

use domain::{Evidence, EvidenceComment, EvidenceStore, SharedStudent, StudentStore};
use local_repository::Database;
use tempfile::TempDir;

#[test]
fn a_new_fetch_replaces_the_evidence_of_one_student() {
    let folder = TempDir::new().unwrap();
    let database = Database::open(&folder.path().join("test.sqlite3")).unwrap();
    let shared = [(11, "Lotte Bakker"), (12, "Sem de Wit")].map(|(id, name)| SharedStudent {
        portflow_id: id,
        name: name.into(),
        portfolios: vec![id * 10],
    });
    let students = database.link_shared(&shared).unwrap();
    assert_eq!(database.portfolios(students[0]).unwrap(), [110]);
    let empty = database.evidence(students[0]).unwrap();
    assert_eq!((empty.fetched, empty.own_id), (None, Some(11)));

    let item = |id| Evidence {
        id,
        name: "Verslag".into(),
        kind: "file".into(),
        created_at: "2026-10-07T09:00:00Z".into(),
        updated_at: "2026-10-08T09:00:00Z".into(),
        collections: "Semester 3; Gilde".into(),
        skills: vec!["PL".into(), "SW".into()],
    };
    let comment = |id, evidence_id| EvidenceComment {
        id,
        evidence_id,
        parent_id: Some(5),
        kind: "comment".into(),
        text: "Mooi".into(),
        created_at: "2026-10-09T09:00:00Z".into(),
        author_id: Some(50),
        author_name: "Joost Visser".into(),
        author_role: "coach".into(),
        version: Some(2),
    };
    let save = |student: usize, moment: &str, items: &[Evidence], comments: &[EvidenceComment]| {
        database
            .save_evidence(students[student], moment, 2, items, comments)
            .unwrap();
    };
    save(0, "eerst", &[item(1), item(2)], &[comment(7, 1)]);
    save(1, "eerst", &[item(1)], &[comment(8, 1)]);
    let stored = database.evidence(students[0]).unwrap();
    assert_eq!(stored.items, [item(1), item(2)]);
    assert_eq!(stored.comments, [comment(7, 1)]);
    assert_eq!(stored.fetched, Some(("eerst".into(), 2)));

    save(0, "later", &[], &[]);
    let stored = database.evidence(students[0]).unwrap();
    assert!(stored.items.is_empty() && stored.comments.is_empty());
    assert_eq!(stored.fetched, Some(("later".into(), 2)));
    assert_eq!(database.evidence(students[1]).unwrap().comments.len(), 1);
}
