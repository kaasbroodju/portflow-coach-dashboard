//! Translated from tests/test_list_inline.py, test_make_me.py, test_track_from_semester.py,
//! test_student_guilds.py, test_own_period.py, test_portflow_link.py (`TestManualLink`),
//! test_student_intake.py and test_overview_pages.py (`TestStudentEdit`), as far as they are about
//! what is stored. All names are invented.

use domain::{
    Added, LEF, OverviewStore, Period, Settings, SharedStudent, StudentDetails,
    StudentDetailsStore, StudentField, StudentRow,
};
use jiff::civil::date;
use local_repository::Database;
use rusqlite::Connection;

const DATA: &str = "
    INSERT INTO guilds (id, code, name) VALUES (1, 'AI', 'AI-gilde'), (2, 'BE', 'Back-end');
    INSERT INTO squads (id, name, full_name) VALUES (7, 'Zeven', '07 Zeven');
    INSERT INTO staff (id, name, is_coach, is_guild_master) VALUES
        (1, 'Joost Visser', 1, 0), (2, 'Ilse Dekker', 0, 1), (3, 'Ruud Kok', 0, 1);
    INSERT INTO students (id, name, notes, portflow_user_id) VALUES
        (1, 'Lotte Bakker', 'eerste regel
tweede regel', 900), (2, 'Sem de Wit', NULL, NULL);
    INSERT INTO student_portfolios (student_id, portfolio_id) VALUES (1, 32), (1, 31);
    INSERT INTO student_guilds (student_id, guild_id) VALUES (2, 1), (2, 2);
";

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
        let sql = Connection::open(&path).unwrap();
        sql.execute_batch(DATA).unwrap();
        Self {
            database,
            sql,
            _folder: folder,
        }
    }

    fn set(&self, student: i64, field: StudentField) {
        self.database.set_field(student, field).unwrap();
    }

    fn details(&self, student: i64) -> StudentDetails {
        self.database.student_details(student).unwrap().unwrap().0
    }

    fn row(&self, student: i64) -> StudentRow {
        let period = Period::running_semester(date(2026, 11, 9));
        let overview = self.database.overview(&LEF, period).unwrap();
        let mut students = overview.students.into_iter();
        students.find(|row| row.id == student).unwrap()
    }

    fn track(&self, student: i64) -> Option<String> {
        self.row(student).track.map(|track| track.code)
    }
}

#[test]
fn a_field_is_saved_and_emptied() {
    let case = Case::new();
    let choices = case.database.student_choices().unwrap();
    let (stage, sm) = (choices.tracks[2].id, choices.squad_roles[1].id);
    let fields = |is_on: bool| {
        let id = |id: i64| is_on.then_some(id);
        [
            StudentField::Semester(is_on.then_some(5)),
            StudentField::Squad(id(7)),
            StudentField::Track(id(stage)),
            StudentField::SquadRole(id(sm)),
            StudentField::Coach(id(1)),
        ]
    };
    fields(true)
        .into_iter()
        .for_each(|field| case.set(1, field));
    let row = case.row(1);
    assert_eq!(row.semester, Some(5));
    assert_eq!(row.squad.unwrap().full_name, "07 Zeven");
    assert_eq!(row.track.unwrap().code, "Stage");
    assert_eq!(row.squad_role.unwrap().code, "SM");
    assert_eq!(row.coach.unwrap().id, 1);
    fields(false)
        .into_iter()
        .for_each(|field| case.set(1, field));
    let empty = StudentDetails {
        name: "Lotte Bakker".into(),
        notes: "eerste regel\ntweede regel".into(),
        ..StudentDetails::default()
    };
    assert_eq!(case.details(1), empty);
    let unknown = StudentField::Squad(Some(99));
    assert!(case.database.set_field(1, unknown).is_err());
}

#[test]
fn another_guild_drops_the_guild_master() {
    let case = Case::new();
    let master = |guild, master| StudentField::GuildMaster { guild, master };
    case.set(1, StudentField::Guild(Some(1)));
    case.set(1, master(1, Some(2)));
    case.set(1, StudentField::Guild(Some(1)));
    assert_eq!(case.details(1).guilds, [(1, Some(2))], "the same guild");
    case.set(1, StudentField::Guild(Some(2)));
    assert_eq!(case.details(1).guilds, [(2, None)]);
    case.set(1, StudentField::Guild(None));
    assert!(case.details(1).guilds.is_empty());

    // With more guilds only the guild masters change.
    let guild = StudentField::Guild(Some(1));
    assert!(case.database.set_field(2, guild).is_err());
    case.set(2, master(2, Some(3)));
    assert_eq!(case.details(2).guilds, [(1, None), (2, Some(3))]);
}

#[test]
fn a_former_coach_stays_a_choice() {
    let case = Case::new();
    let coaches = || case.database.student_choices().unwrap().coaches.len();
    case.set(1, StudentField::Coach(Some(1)));
    let sql = "UPDATE staff SET is_coach = 0 WHERE id = 1";
    case.sql.execute(sql, []).unwrap();
    assert_eq!(coaches(), 1);
    case.set(1, StudentField::Coach(None));
    assert_eq!(coaches(), 0);
}

#[test]
fn an_empty_track_follows_from_the_semester() {
    let case = Case::new();
    case.set(1, StudentField::Semester(Some(3)));
    assert_eq!(case.track(1).as_deref(), Some("Open projecten"));
    case.set(1, StudentField::Semester(Some(8)));
    assert_eq!(case.track(1).as_deref(), Some("Open projecten"), "it stays");
    case.set(2, StudentField::Semester(Some(5)));
    assert_eq!(case.track(2), None);
    // Someone removed it from the list.
    let sql = "DELETE FROM choice_items WHERE code = 'Afstuderen'";
    case.sql.execute(sql, []).unwrap();
    case.set(2, StudentField::Semester(Some(8)));
    assert_eq!(case.track(2).as_deref(), Some("Afstuderen"));
}

#[test]
fn saves_the_form_and_leaves_the_rest() {
    let case = Case::new();
    let details = StudentDetails {
        name: "Lotte de Bakker".into(),
        number: Some("123".into()),
        semester: Some(4),
        start: Some(date(2026, 2, 2)),
        end: Some(date(2027, 1, 31)),
        squad: Some(7),
        coach: Some(1),
        guilds: vec![(1, Some(2)), (2, None)],
        notes: "eerste regel\nandere regel".into(),
        ..StudentDetails::default()
    };
    assert_eq!(case.database.save_student(Some(1), &details).unwrap(), 1);
    let (saved, extras) = case.database.student_details(1).unwrap().unwrap();
    let filled = StudentDetails {
        track: saved.track,
        ..details.clone()
    };
    assert_eq!(saved, filled);
    assert_eq!(case.track(1).as_deref(), Some("Open projecten"));
    assert_eq!(extras.portflow_id, Some(900));
    assert_eq!(extras.portfolios, [31, 32]);
    assert!(case.row(1).is_linked);

    let new = case.database.save_student(None, &details).unwrap();
    assert_eq!(case.details(new), filled);
    assert!(!case.row(new).is_linked);
    assert!(case.database.save_student(Some(99), &details).is_err());
    assert!(case.database.student_details(99).unwrap().is_none());
}

#[test]
fn the_user_becomes_coach_and_guild_master() {
    let case = Case::new();
    assert!(case.database.make_user_coach(1).is_err(), "no name yet");
    let name = "Marieke Ploeg";
    case.database
        .set_setting("portflow_user_name", name)
        .unwrap();
    case.database.make_user_coach(1).unwrap();
    assert_eq!(case.row(1).coach.unwrap().name, name);
    case.set(2, StudentField::Coach(Some(1)));
    case.database.make_user_coach(2).unwrap();
    assert_eq!(case.details(2).coach, Some(1), "nobody is replaced");

    let user = case.details(1).coach;
    let taken = StudentField::GuildMaster {
        guild: 1,
        master: Some(2),
    };
    case.set(2, taken);
    case.database.make_user_guild_master(2, &[1, 2]).unwrap();
    assert_eq!(case.details(2).guilds, [(1, Some(2)), (2, user)]);
    case.database.make_user_guild_master(1, &[2]).unwrap();
    assert_eq!(case.details(1).guilds, [(2, user)]);
}

fn shared(portflow_id: i64, name: &str, portfolios: &[i64]) -> SharedStudent {
    SharedStudent {
        portflow_id,
        name: name.into(),
        portfolios: portfolios.into(),
    }
}

#[test]
fn another_link_replaces_what_came_from_the_old_one() {
    let case = Case::new();
    let evaluation = "INSERT INTO evaluations (student_id, skill, kind, level, date)
                      VALUES (1, 'OC', 'assessed', '1', '')";
    let link = || {
        let (_, extras) = case.database.student_details(1).unwrap().unwrap();
        (extras.portflow_id, extras.portfolios)
    };
    let evaluations = || {
        let sql = "SELECT COUNT(*) FROM evaluations";
        let count = case.sql.query_row(sql, [], |row| row.get::<_, i64>(0));
        count.unwrap()
    };
    case.sql.execute(evaluation, []).unwrap();
    let other = shared(901, "Lotte B.", &[41, 42]);
    case.database.set_link(1, Some(&other)).unwrap();
    assert_eq!(link(), (Some(901), vec![41, 42]));
    assert_eq!(evaluations(), 0);

    case.sql.execute(evaluation, []).unwrap();
    case.database.set_link(1, None).unwrap();
    assert_eq!(link(), (None, vec![]));
    assert_eq!(evaluations(), 0);
}

#[test]
fn adds_shared_students_or_links_the_ones_with_the_same_name() {
    let case = Case::new();
    case.database
        .set_setting("portflow_user_name", "Anna Coach")
        .unwrap();
    let chosen = [
        shared(900, "Lotte Bakker", &[31]),
        shared(901, "sem  DE wit", &[41]),
        shared(902, "Noor Peters", &[42, 43]),
    ];
    let result = case.database.add_shared(&chosen, true).unwrap();
    assert_eq!(
        result,
        Added {
            added: 1,
            linked: 1
        }
    );
    let sem = case.row(2);
    assert_eq!((&*sem.name, sem.is_linked), ("Sem de Wit", true));
    assert!(sem.coach.is_none(), "only new students get a coach");
    let (noor, extras) = case.database.student_details(3).unwrap().unwrap();
    assert_eq!(noor.name, "Noor Peters");
    assert_eq!(case.row(3).coach.unwrap().name, "Anna Coach");
    assert_eq!((noor.semester, noor.guilds), (None, vec![]));
    assert_eq!(extras.portfolios, [42, 43]);

    let again = case.database.add_shared(&chosen, true).unwrap();
    assert_eq!(again, Added::default());
    let other = [shared(903, "Tim Vos", &[])];
    case.database.add_shared(&other, false).unwrap();
    assert!(case.row(4).coach.is_none());
}
