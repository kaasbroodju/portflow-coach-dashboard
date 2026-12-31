//! Translated from tests/test_overview_pages.py (TestStaff), test_simple_start.py (TestAssessors)
//! and test_student_guilds.py (F7). All names are invented.

use domain::{
    LEF, MemberDetails, OverviewStore, Period, Role, Settings, Staff, StaffStore, StudentStore,
};
use jiff::civil::date;
use local_repository::Database;
use rusqlite::Connection;

const PERIOD: Period = Period {
    start: date(2026, 9, 1),
    end: date(2027, 1, 31),
};
/// Kevin is the coach, and the guild master for FE, and assessed OC twice, once too early.
const STUDENTS: &str = "
    INSERT INTO staff (id, name, is_coach, is_guild_master) VALUES (1, 'Kevin de Brandsma', 1, 1);
    INSERT INTO guilds (id, code, name) VALUES (1, 'FE', 'Front-end gilde'), (2, 'UX', 'UX gilde');
    INSERT INTO staff_guilds (staff_id, guild_id) VALUES (1, 1);
    INSERT INTO students (id, name, semester, coach_id) VALUES
        (1, 'Sem Bakker', 3, 1), (2, 'anna de Boer', 3, NULL);
    INSERT INTO student_guilds (student_id, guild_id, guild_master_id) VALUES (1, 1, 1), (2, 1, 1),
        (2, 2, 1);
    INSERT INTO evaluations (student_id, skill, kind, level, date, assessor) VALUES
        (1, 'OC', 'assessed', '2', '2026-10-01', 'kevin de  Brandsma'),
        (1, 'OC', 'assessed', '1', '2026-05-01', 'Kevin de Brandsma'),
        (1, 'PL', 'assessed', '1', '2026-10-02', 'B. Coach'),
        (1, 'PL', 'self', '1', '2026-10-03', 'Sem Bakker');
";

struct Case {
    database: Database,
    sql: Connection,
    _folder: tempfile::TempDir,
}

impl Case {
    fn new(sql: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.sqlite3");
        let database = Database::open(&path).unwrap();
        let connection = Connection::open(&path).unwrap();
        connection.execute_batch(sql).unwrap();
        Self {
            database,
            sql: connection,
            _folder: folder,
        }
    }

    fn staff(&self) -> Staff {
        self.database.staff(&LEF, PERIOD).unwrap()
    }

    /// The level of Sem at Overzicht creëren.
    fn level(&self) -> String {
        let overview = self.database.overview(&LEF, PERIOD).unwrap();
        let mut students = overview.students.iter();
        let sem = students.find(|row| row.id == 1).unwrap();
        sem.progress.cell("OC").unwrap().text()
    }

    fn count(&self, sql: &str) -> i64 {
        self.sql.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    fn save(&self, first: &str, last: &str, guilds: Option<Vec<i64>>, is_excluded: bool) {
        let details = MemberDetails {
            first_name: first.into(),
            last_name: last.into(),
            guilds,
            is_excluded,
        };
        self.database.save_member(1, &details).unwrap();
    }
}

fn add(database: &Database, names: &[&str], role: Role) -> usize {
    let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    database.add_staff(&names, role).unwrap()
}

#[test]
fn people_with_their_students_guilds_and_evaluations() {
    let case = Case::new(STUDENTS);
    case.database
        .set_setting("portflow_user_name", "Kevin de Brandsma")
        .unwrap();
    let staff = case.staff();
    let kevin = &staff.members[0];
    assert_eq!(
        (&*kevin.first_name, &*kevin.last_name),
        ("Kevin", "de Brandsma")
    );
    assert!(kevin.is_user && !kevin.is_excluded);
    assert_eq!(kevin.students(Role::Coach), ["Sem Bakker"]);
    let mastered = kevin.students(Role::GuildMaster);
    assert_eq!(mastered, ["anna de Boer", "Sem Bakker"], "each once");
    assert_eq!(kevin.guilds[0].code, "FE");
    assert_eq!(kevin.evaluations, 1, "the other one is too early");
    assert_eq!(staff.without_coach, 1);

    let found: Vec<_> = staff
        .assessors
        .iter()
        .map(|a| (&*a.name, a.total, a.product, a.coach, &*a.last))
        .collect();
    assert_eq!(
        found,
        [
            ("kevin de Brandsma", 2, 2, 0, "2026-10-01"),
            ("B. Coach", 1, 0, 1, "2026-10-02")
        ]
    );
}

#[test]
fn one_person_can_have_two_roles() {
    let case = Case::new("");
    let database = &case.database;
    assert_eq!(
        add(database, &["A. de Vries", "Balsam"], Role::GuildMaster),
        2
    );
    assert_eq!(add(database, &["a. de  vries"], Role::Coach), 1);
    assert_eq!(add(database, &["A. de Vries"], Role::Coach), 0);
    let staff = case.staff();
    let people: Vec<_> = staff
        .members
        .iter()
        .map(|m| (&*m.first_name, &*m.last_name, m.is_coach, m.is_guild_master))
        .collect();
    assert_eq!(
        people,
        [("A.", "de Vries", true, true), ("Balsam", "", false, true)]
    );
}

#[test]
fn removing_a_role_empties_the_field_and_keeps_the_other_role() {
    let case = Case::new(STUDENTS);
    case.database.remove_role(1, Role::GuildMaster).unwrap();
    let staff = case.staff();
    let kevin = &staff.members[0];
    assert!(kevin.is_coach && !kevin.is_guild_master && kevin.guilds.is_empty());
    assert_eq!(kevin.students(Role::Coach).len(), 1);
    assert!(kevin.students(Role::GuildMaster).is_empty());
    assert_eq!(case.count("SELECT COUNT(*) FROM student_guilds"), 3);
    assert_eq!(case.level(), "2");
}

#[test]
fn whoever_is_removed_stays_excluded() {
    let case = Case::new(STUDENTS);
    for role in [Role::GuildMaster, Role::Coach] {
        case.database.remove_role(1, role).unwrap();
    }
    assert_eq!(case.level(), "-/-");
    case.database.add_found_assessors(&LEF, None).unwrap();
    let staff = case.staff();
    let names: Vec<_> = staff.members.iter().map(|m| &*m.name).collect();
    assert_eq!(names, ["B. Coach"], "Kevin is not added again");
    // Whoever the user adds counts again.
    add(&case.database, &["Kevin de Brandsma"], Role::Coach);
    assert_eq!(case.level(), "2");
}

#[test]
fn removing_the_user_does_not_exclude_their_evaluations() {
    let case = Case::new(STUDENTS);
    case.database
        .set_setting("portflow_user_name", "Kevin de Brandsma")
        .unwrap();
    for role in [Role::GuildMaster, Role::Coach] {
        case.database.remove_role(1, role).unwrap();
    }
    assert!(case.staff().members.is_empty());
    assert_eq!(case.level(), "2");
}

#[test]
fn excluding_follows_the_name() {
    let case = Case::new(STUDENTS);
    case.save("Kevin", "de Brandsma", None, true);
    assert_eq!(case.level(), "-/-");
    assert!(case.staff().members[0].is_excluded);
    assert_eq!(case.staff().members[0].guilds.len(), 1, "unchanged");
    // Under another name it is someone else who does not count.
    case.save("Kees", "de Brandsma", Some(vec![2]), true);
    assert_eq!(case.level(), "2");
    let kees = &case.staff().members[0];
    assert_eq!((&*kees.name, kees.is_excluded), ("Kees de Brandsma", true));
    assert_eq!(kees.guilds[0].code, "UX");
    case.save("Kevin", "de Brandsma", Some(vec![]), false);
    assert!(!case.staff().members[0].is_excluded);
    assert_eq!(case.count("SELECT COUNT(*) FROM excluded_assessors"), 0);
}

#[test]
fn guild_masters_of_open_ict_with_their_guilds() {
    let case = Case::new("");
    add(&case.database, &["Peter Snoek"], Role::Coach);
    assert_eq!(case.database.add_open_ict_guild_masters().unwrap(), 16);
    assert_eq!(case.database.add_open_ict_guild_masters().unwrap(), 0);
    let staff = case.staff();
    assert_eq!((staff.members.len(), staff.guilds.len()), (16, 9));
    let member = |name: &str| staff.members.iter().find(|m| m.name == name).unwrap();
    let peter = member("Peter Snoek");
    assert!(peter.is_coach && peter.is_guild_master);
    assert_eq!(peter.guilds[0].code, "FE");
    assert_eq!(member("Rosa van Ree").last_name, "van Ree");
    assert_eq!(case.count("SELECT COUNT(*) FROM staff_guilds"), 16);
}
