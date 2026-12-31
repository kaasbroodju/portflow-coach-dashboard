//! Translated from tests/test_overview_pages.py (TestGuilds, TestSemesters, TestProjects), as far
//! as it is about what is stored. All names are invented.

use domain::{ListItem, ListKind, Lists, ManagementStore, open_ict};
use local_repository::Database;
use rusqlite::Connection;

/// Four students in semester 3, in project 1 and in a guild; Iris has a second guild.
const STUDENTS: &str = "
    INSERT INTO staff (id, name, is_guild_master) VALUES (1, 'B. Gilde', 1), (2, 'A. Gilde', 1);
    INSERT INTO staff_guilds (staff_id, guild_id) SELECT s.id, g.id FROM staff s, guilds g
        WHERE g.code = 'FE';
    INSERT INTO students (id, name, semester, squad_id)
        SELECT column1, column2, 3, (SELECT id FROM squads WHERE number = '02')
        FROM (VALUES (1, 'Sem Bakker'), (2, 'Noor Peters'), (3, 'Lars Koster'), (4, 'iris Bouma'));
    INSERT INTO student_guilds (student_id, guild_id)
        SELECT s.id, g.id FROM students s, guilds g WHERE g.code = 'FE';
    INSERT INTO student_guilds (student_id, guild_id) SELECT 4, id FROM guilds WHERE code = 'UX';
    INSERT INTO notes (squad_id, text, created_at)
        SELECT id, 'Demo gezien', '2026-10-01T10:00:00Z' FROM squads WHERE number = '02';
";
const KINDS: [ListKind; 3] = [ListKind::Semesters, ListKind::Guilds, ListKind::Squads];

struct Case {
    database: Database,
    sql: Connection,
    _folder: tempfile::TempDir,
}

impl Case {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.sqlite3");
        let database = Database::open(&path).unwrap();
        for kind in KINDS {
            database.add_missing(&open_ict(kind)).unwrap();
        }
        let sql = Connection::open(&path).unwrap();
        sql.execute_batch(STUDENTS).unwrap();
        Self {
            database,
            sql,
            _folder: folder,
        }
    }

    fn lists(&self) -> Lists {
        self.database.lists().unwrap()
    }

    fn guild(&self, code: &str) -> i64 {
        let guilds = self.lists().guilds;
        guilds.iter().find(|g| g.item.code == code).unwrap().id
    }

    fn squad(&self) -> i64 {
        self.lists().squads[1].id
    }

    fn count(&self, sql: &str) -> i64 {
        self.sql.query_row(sql, [], |row| row.get(0)).unwrap()
    }
}

#[test]
fn a_new_database_has_empty_lists() {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(&folder.path().join("test.sqlite3")).unwrap();
    assert_eq!(database.lists().unwrap(), Lists::default());
}

#[test]
fn open_ict_lists_are_added_once() {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(&folder.path().join("test.sqlite3")).unwrap();
    for (kind, count) in KINDS.into_iter().zip([8, 9, 19]) {
        let items = open_ict(kind);
        assert_eq!(database.add_missing(&items).unwrap(), count, "{kind:?}");
        assert_eq!(database.add_missing(&items).unwrap(), 0, "{kind:?}");
        let lists = database.lists().unwrap();
        assert!(!lists.is_empty(kind));
    }
    let lists = database.lists().unwrap();
    let ListItem::Semester(first) = &open_ict(ListKind::Semesters)[0] else {
        panic!()
    };
    assert_eq!(lists.semesters[0].item, *first);
    let codes: Vec<_> = lists.guilds.iter().map(|g| &*g.item.code).collect();
    assert_eq!(
        codes,
        ["AI", "BE", "BIT", "CI", "CS", "FE", "GD", "TI", "UX"]
    );
}

#[test]
fn students_guild_masters_and_notes() {
    let case = Case::new();
    let lists = case.lists();
    let names: Vec<_> = lists.students.iter().map(|s| &*s.name).collect();
    assert_eq!(
        names,
        ["iris Bouma", "Lars Koster", "Noor Peters", "Sem Bakker"]
    );
    let front_end = case.guild("FE");
    assert_eq!(lists.masters_of(front_end), ["A. Gilde", "B. Gilde"]);
    assert_eq!(lists.students[0].guilds, [front_end, case.guild("UX")]);
    assert_eq!(lists.in_semester(3).len(), 4);
    assert_eq!(lists.squad_notes, [case.squad()]);
}

#[test]
fn squads_without_a_number_come_last() {
    let case = Case::new();
    for name in ["Stage", "Afstuderen"] {
        let squad = case.lists().check_squad(None, "", name, "", "").unwrap();
        case.database
            .save_item(None, &ListItem::Squad(squad))
            .unwrap();
    }
    let squads = case.lists().squads;
    let names: Vec<_> = squads[18..].iter().map(|s| &*s.item.name).collect();
    assert_eq!(names, ["Ultimate Host", "Afstuderen", "Stage"]);
}

#[test]
fn a_new_semester_number_moves_the_students() {
    let case = Case::new();
    case.database.delete_item(ListKind::Semesters, 7).unwrap();
    let lists = case.lists();
    let three = lists.semesters[2].id;
    let texts = ["", "5 op 3, 5 op 2", "", ""];
    let seven = lists.check_semester(Some(three), "7", texts).unwrap();
    let item = ListItem::Semester(seven);
    case.database.save_item(Some(three), &item).unwrap();
    let lists = case.lists();
    assert_eq!(lists.in_semester(7).len(), 4);
    assert_eq!(lists.find(ListKind::Semesters, three), Some(item));
}

#[test]
fn a_deleted_semester_leaves_its_students_without_one() {
    let case = Case::new();
    let three = case.lists().semesters[2].id;
    case.database
        .delete_item(ListKind::Semesters, three)
        .unwrap();
    let lists = case.lists();
    assert_eq!(lists.semesters.len(), 7);
    assert!(lists.students.iter().all(|s| s.semester.is_none()));
}

#[test]
fn a_changed_guild_keeps_its_people_and_a_deleted_one_does_not() {
    let case = Case::new();
    let lists = case.lists();
    let front_end = case.guild("FE");
    let Some(ListItem::Guild(mut guild)) = lists.find(ListKind::Guilds, front_end) else {
        panic!()
    };
    guild.name = "Gilde front-end".into();
    guild.description = "Bouwt interfaces".into();
    let item = ListItem::Guild(guild);
    case.database.save_item(Some(front_end), &item).unwrap();
    let lists = case.lists();
    assert_eq!(lists.find(ListKind::Guilds, front_end), Some(item));
    assert_eq!(lists.in_guild(front_end).len(), 4);
    assert_eq!(lists.masters_of(front_end).len(), 2);

    case.database
        .delete_item(ListKind::Guilds, front_end)
        .unwrap();
    assert_eq!(
        case.count("SELECT COUNT(*) FROM staff WHERE is_guild_master"),
        2
    );
    assert_eq!(case.count("SELECT COUNT(*) FROM staff_guilds"), 0);
    // Iris keeps UX.
    assert_eq!(case.count("SELECT COUNT(*) FROM student_guilds"), 1);
}

#[test]
fn a_changed_squad_keeps_its_students_and_a_deleted_one_does_not() {
    let case = Case::new();
    let squad = case.squad();
    let changed = case.lists().check_squad(
        Some(squad),
        "2",
        "Gamified Learning 2",
        "Condor",
        "Condor (spel)",
    );
    let item = ListItem::Squad(changed.unwrap());
    case.database.save_item(Some(squad), &item).unwrap();
    let full_name: String = case
        .sql
        .query_row(
            "SELECT full_name FROM squads WHERE number = '02'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(full_name, "02 Gamified Learning 2");
    assert_eq!(case.lists().in_squad(Some(squad)).len(), 4);

    case.database.delete_item(ListKind::Squads, squad).unwrap();
    let lists = case.lists();
    assert_eq!(lists.in_squad(None).len(), 4);
    assert!(
        lists.squad_notes.is_empty(),
        "the notes go with the project"
    );
}
