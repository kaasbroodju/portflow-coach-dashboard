//! Translated from tests/test_database_upgrade.py: every database of a released version opens, twice,
//! and then has everything a new database has.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use domain::{
    AskingStore, Kind, LEF, NewEvaluation, Outcome, OverviewStore, Period, SharedStudent,
    StudentStore,
};
use jiff::civil::date;
use local_repository::Database;
use rusqlite::Connection;
use tempfile::TempDir;

type Structure = BTreeMap<String, BTreeSet<String>>;

fn names(db: &Connection, sql: &str) -> BTreeSet<String> {
    let mut query = db.prepare(sql).unwrap();
    let rows = query.query_map([], |row| row.get(0)).unwrap();
    rows.map(Result::unwrap).collect()
}

/// Per table its columns, and the names of the indexes and triggers.
fn structure(path: &Path) -> Structure {
    let db = Connection::open(path).unwrap();
    let of_kind = |kind| {
        names(
            &db,
            &format!(
                "SELECT name FROM sqlite_master WHERE type = '{kind}' AND name NOT LIKE 'sqlite_%'"
            ),
        )
    };
    let columns = |table: &String| {
        names(
            &db,
            &format!("SELECT name FROM pragma_table_info('{table}')"),
        )
    };
    let mut found: Structure = of_kind("table")
        .into_iter()
        .map(|table| (table.clone(), columns(&table)))
        .collect();
    found.insert("(index)".into(), of_kind("index"));
    found.insert("(trigger)".into(), of_kind("trigger"));
    found
}

/// Each old database, after two starts with the current code.
fn upgraded(folder: &TempDir) -> Vec<(String, PathBuf)> {
    let dumps = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/old_databases");
    let upgrade = |dump: PathBuf| {
        let version = dump.file_stem().unwrap().to_str().unwrap().to_string();
        let path = folder.path().join(format!("{version}.sqlite3"));
        let old = Connection::open(&path).unwrap();
        // A dump has its tables by name, so a table can come before the one it refers to.
        old.pragma_update(None, "foreign_keys", false).unwrap();
        old.execute_batch(&fs::read_to_string(&dump).unwrap())
            .unwrap();
        drop(old);
        for _ in 0..2 {
            Database::open(&path).unwrap_or_else(|error| panic!("{version}: {error}"));
        }
        (version, path)
    };
    let files = fs::read_dir(dumps)
        .unwrap()
        .map(|file| file.unwrap().path());
    let all: Vec<_> = files
        .filter(|file| file.extension().is_some_and(|e| e == "sql"))
        .map(upgrade)
        .collect();
    assert!(!all.is_empty(), "tests/old_databases is empty");
    all
}

#[test]
fn everything_of_a_new_database_is_there() {
    let folder = TempDir::new().unwrap();
    let new = folder.path().join("new.sqlite3");
    Database::open(&new).unwrap();
    let expected = structure(&new);
    for (version, path) in upgraded(&folder) {
        assert_eq!(structure(&path), expected, "{version}");
    }
}

#[test]
fn no_rows_are_lost() {
    let folder = TempDir::new().unwrap();
    for (version, path) in upgraded(&folder) {
        let dump = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/old_databases");
        let dump = fs::read_to_string(format!("{dump}/{version}.sql")).unwrap();
        let db = Connection::open(&path).unwrap();
        for table in [
            "students",
            "evaluations",
            "staff",
            "squads",
            "guilds",
            "student_guilds",
        ] {
            let before = dump.matches(&format!("INSERT INTO \"{table}\"")).count() as i64;
            let count = format!("SELECT COUNT(*) FROM {table}");
            let after: i64 = db.query_row(&count, [], |row| row.get(0)).unwrap();
            assert_eq!(after, before, "{version}: {table}");
        }
    }
}

#[test]
fn open_ict_guilds_get_their_lef_colour() {
    let folder = TempDir::new().unwrap();
    for (version, path) in upgraded(&folder) {
        let db = Connection::open(path).unwrap();
        let colours = names(
            &db,
            "SELECT code || ' ' || color FROM guilds WHERE is_demo = 0",
        );
        let expected = [
            "AI #4B0082",
            "BE #B71C1C",
            "BIT #9A7300",
            "CI #59C759",
            "CS #085308",
            "FE #D35400",
            "GD #8950C7",
            "TI #001F3F",
            "UX #880E4F",
        ];
        assert_eq!(colours, expected.map(String::from).into(), "{version}");
    }
}

#[test]
fn invulling_gets_duaal_once_at_the_end() {
    let folder = TempDir::new().unwrap();
    for (version, path) in upgraded(&folder) {
        let db = Connection::open(path).unwrap();
        let mut query = db
            .prepare(
                "SELECT i.code FROM choice_items i JOIN choice_lists l ON l.id = i.list_id
                 WHERE l.kind = 'track' ORDER BY i.position, i.id",
            )
            .unwrap();
        let codes: Vec<String> = query
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            codes.iter().filter(|code| *code == "Duaal").count(),
            1,
            "{version}"
        );
        assert_eq!(codes.last().unwrap(), "Duaal", "{version}");
    }
}

/// As long as both apps exist, their tables must be the same.
#[test]
fn the_schema_is_that_of_the_python_app() {
    let python = concat!(env!("CARGO_MANIFEST_DIR"), "/../../dashboard/db.py");
    let python = fs::read_to_string(python).unwrap().replace("\r\n", "\n");
    let schema = include_str!("../src/schema.sql").replace("\r\n", "\n");
    assert!(
        python.contains(&schema),
        "copy SCHEMA of dashboard/db.py to schema.sql"
    );
}

#[test]
fn a_database_from_before_the_first_release_is_refused() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("old.sqlite3");
    let old = Connection::open(&path).unwrap();
    old.execute_batch("CREATE TABLE professional_roles (id INTEGER PRIMARY KEY)")
        .unwrap();
    drop(old);
    let before = fs::read(&path).unwrap();
    assert!(Database::open(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}

/// `test_fetch_round_works`: what a fetch round does with the database. The round itself is tested
/// in `common/sync`.
#[test]
fn a_fetch_round_can_be_stored_and_shown() {
    let folder = TempDir::new().unwrap();
    for (version, path) in upgraded(&folder) {
        let database = Database::open(&path).unwrap();
        let shared = SharedStudent {
            portflow_id: 999_001,
            name: "Test Student".into(),
            portfolios: vec![777],
        };
        let added = database.link_shared(&[shared]).unwrap();
        assert_eq!(added.len(), 1, "{version}");
        let evaluation = NewEvaluation {
            skill: "OC",
            kind: Kind::Assessed,
            level: Some("2".into()),
            date: "2026-10-01".into(),
            assessor: Some("Nieuwe Beoordelaar".into()),
            request_id: None,
            request_title: None,
            request_status: None,
            text: None,
            open_reviewers: vec![],
        };
        let outcome = Outcome::Fetched {
            evaluations: vec![evaluation],
            signatures: HashMap::from([(777, Some("vingerafdruk".into()))]),
            unfinished: Vec::new(),
        };
        let now = "2026-11-09T13:32:00Z".parse().unwrap();
        database.save_outcome(added[0], &outcome, now).unwrap();
        database.add_found_assessors(&LEF, None).unwrap();
        let tracked = database.tracked_students().unwrap();
        let tracked = tracked.iter().find(|student| student.id == added[0]);
        assert!(tracked.unwrap().was_fetched, "{version}");

        let period = Period {
            start: date(2026, 9, 1),
            end: date(2027, 1, 31),
        };
        let overview = database.overview(&LEF, period).unwrap();
        let mut students = overview.students.iter();
        let student = students.find(|student| student.id == added[0]).unwrap();
        assert_eq!(
            student.progress.cell("OC").unwrap().text(),
            "2",
            "{version}"
        );
    }
}

/// Spec 088, F1.
#[test]
fn whoever_asked_something_keeps_the_agent() {
    let folder = TempDir::new().unwrap();
    for has_asked in [false, true] {
        let path = folder.path().join(format!("{has_asked}.sqlite3"));
        let database = Database::open(&path).unwrap();
        assert!(!domain::uses_agent(&database), "off for a new user");
        if has_asked {
            let now = "2026-11-09T13:32:00Z".parse().unwrap();
            database.add_question(None, "Vraag", "m", now).unwrap();
        }
        drop(database);
        let sql = "DELETE FROM settings WHERE key = 'agent_switch_added'";
        Connection::open(&path).unwrap().execute(sql, []).unwrap();
        let database = Database::open(&path).unwrap();
        assert_eq!(domain::uses_agent(&database), has_asked);
    }
}
