//! Translated from tests/test_simple_start.py, test_filters_remembered.py and
//! test_overview_pages.py, as far as they are about what is stored. All names are invented.

use std::collections::HashMap;

use domain::{
    CellColour, Column, Filters, LEF, Overview, OverviewStore, Period, Settings, StudentTable, Who,
};
use jiff::civil::date;
use local_repository::Database;
use rusqlite::Connection;

const PERIOD: Period = Period {
    start: date(2026, 9, 1),
    end: date(2027, 1, 31),
};

const STUDENTS: &str = "
    INSERT INTO staff (id, name, is_coach, is_guild_master) VALUES
        (1, 'Marieke van Ploeg', 1, 0), (2, 'Gerrit Gilde', 1, 1), (3, 'Oud Student', 1, 0);
    INSERT INTO guilds (id, code, name, color) VALUES
        (1, 'UX', 'UX-gilde', '#123456'), (2, 'FE', 'Front-end gilde', '#654321');
    INSERT INTO staff_guilds (staff_id, guild_id) VALUES (2, 1), (2, 2);
    INSERT INTO squads (id, number, name, full_name, display_name) VALUES
        (1, '04', 'Horizon', '04 Horizon', 'Zorg - Horizon (04)');
    INSERT INTO choice_lists (id, kind) VALUES (91, 'track'), (92, 'squad_role');
    INSERT INTO choice_items (id, list_id, code, description, position) VALUES
        (11, 91, 'Stage', '', 2), (12, 91, 'OP', 'Open projecten', 1),
        (13, 92, 'SM', 'scrum master', 1);
    INSERT INTO custom_columns (id, code, name, type, position) VALUES
        (1, 'NO', 'Notitie', 'text', 2), (2, 'KL', 'Kleur', 'choice', 1);
    INSERT INTO choice_lists (id, kind, column_id) VALUES (93, 'column', 2);
    INSERT INTO choice_items (id, list_id, code) VALUES (14, 93, 'groen');
    INSERT INTO students (id, name, semester, squad_id, squad_role_id, track_id, coach_id) VALUES
        (1, 'bram Visser', 3, 1, 13, 12, 1), (2, 'Anna de Boer', NULL, NULL, NULL, NULL, NULL);
    INSERT INTO student_guilds (student_id, guild_id, guild_master_id) VALUES (1, 1, 2), (1, 2, NULL);
    INSERT INTO custom_values (student_id, column_id, value) VALUES (1, 1, 'Let op'), (1, 2, '14');
    INSERT INTO excluded_assessors (name_key, name) VALUES ('oud student', 'Oud Student');
    INSERT INTO evaluations (student_id, skill, kind, level, date, assessor) VALUES
        (1, 'OC', 'assessed', '1', '2026-10-01', 'Gerrit Gilde'),
        (1, 'OC', 'assessed', '2', '2026-11-01', 'Gerrit Gilde'),
        (1, 'OC', 'assessed', '4', '2026-11-02', 'Oud Student'),
        (1, 'KO', 'assessed', '2', '2026-06-01', 'Gerrit Gilde');
    INSERT INTO evaluations (student_id, skill, kind, date, review_request_id, review_request_title,
                             review_request_status, open_reviewers) VALUES
        (1, 'SW', 'self', '2026-11-03', 7, 'Samenwerken', 'not_started', '[\"Ruben de Haan\"]');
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
        // The lists that every new database has would be in the way.
        sql.execute_batch("DELETE FROM choice_items; DELETE FROM choice_lists;")
            .unwrap();
        sql.execute_batch(STUDENTS).unwrap();
        Self {
            database,
            sql,
            _folder: folder,
        }
    }

    fn overview(&self) -> Overview {
        self.database.overview(&LEF, PERIOD).unwrap()
    }
}

#[test]
fn students_with_everything_about_them() {
    let case = Case::new();
    let overview = case.overview();
    let names: Vec<_> = overview.students.iter().map(|row| &*row.name).collect();
    assert_eq!(names, ["Anna de Boer", "bram Visser"]);

    let bram = &overview.students[1];
    let shown: Vec<_> = overview
        .columns(StudentTable::Overview, &HashMap::new(), &[])
        .into_iter()
        .filter(|column| *column != Column::Levels)
        .map(|column| bram.text(column).unwrap_or_default())
        .collect();
    let expected = [
        "groen",
        "Let op",
        "FE, UX",
        "Zorg - Horizon (04)",
        "3",
        "SM",
        "Gerrit",
    ];
    assert_eq!(shown, expected);
    assert_eq!(bram.text(Column::Coach).as_deref(), Some("Marieke"));
    assert_eq!(overview.students[0].text(Column::Guild), None);
    let tracks: Vec<_> = overview.tracks.iter().map(|track| track.label()).collect();
    assert_eq!(tracks, ["Open projecten", "Stage"]);
    assert_eq!(overview.guilds[0].code, "FE");
}

#[test]
fn progress_follows_the_period_and_excluded_assessors() {
    let case = Case::new();
    let bram = &case.overview().students[1];
    let cell = bram.progress.cell("OC").unwrap();
    assert_eq!(cell.text(), "1/2");
    assert_eq!(cell.colour(), CellColour::TwoOrMore);
    assert!(bram.progress.cell("KO").unwrap().evaluations.is_empty());
}

#[test]
fn an_open_request_is_to_the_user_until_the_list_says_otherwise() {
    let case = Case::new();
    let is_to_me = || {
        let overview = case.overview();
        let cell = overview.students[1].progress.cell("SW").unwrap();
        cell.pending.as_ref().unwrap().to_me
    };
    assert!(is_to_me(), "the list was never fetched");
    case.database
        .set_setting("requests_last_fetched", "2026-11-09T12:00:00Z")
        .unwrap();
    assert!(!is_to_me());
    let request =
        "INSERT INTO received_requests (review_request_id, status) VALUES (7, 'in_progress')";
    case.sql.execute(request, []).unwrap();
    assert!(is_to_me());
    case.sql
        .execute("UPDATE received_requests SET status = 'scored'", [])
        .unwrap();
    assert!(!is_to_me());
}

#[test]
fn the_guilds_of_the_user() {
    let case = Case::new();
    assert!(case.overview().own_guilds.is_empty());
    case.database
        .set_setting("portflow_user_name", " gerrit  GILDE")
        .unwrap();
    let codes = |overview: Overview| overview.own_guilds.into_iter().map(|guild| guild.code);
    assert!(codes(case.overview()).eq(["FE", "UX"]));
    case.sql
        .execute("UPDATE staff SET is_guild_master = 0", [])
        .unwrap();
    assert!(case.overview().own_guilds.is_empty());
}

#[test]
fn hides_a_student_and_shows_them_again() {
    let case = Case::new();
    let shown = || case.overview().shown(&Filters::default(), "").len();
    case.database.set_hidden(1, true).unwrap();
    assert_eq!(shown(), 1);
    case.database.set_hidden(1, false).unwrap();
    assert_eq!(shown(), 2);
    let evaluations = "SELECT COUNT(*) FROM evaluations";
    let count: i64 = case
        .sql
        .query_row(evaluations, [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 5);
}

#[test]
fn remembers_the_filters() {
    let case = Case::new();
    assert!(
        case.database
            .saved_filters(StudentTable::Overview)
            .is_empty()
    );
    let filters = Filters {
        who: Who::Coached,
        semester: Some(3),
        ..Filters::default()
    };
    case.database
        .save_filters(StudentTable::Overview, &filters.changed())
        .unwrap();
    let saved = Filters::from_saved(
        &case.database.saved_filters(StudentTable::Overview),
        &case.overview(),
    );
    assert_eq!(saved, filters);
    for broken in ["", "geen json", "[1]", r#"{"semester": 3}"#] {
        case.database
            .set_setting("filters_overview", broken)
            .unwrap();
        assert!(
            case.database
                .saved_filters(StudentTable::Overview)
                .is_empty(),
            "{broken}"
        );
    }
}

#[test]
fn remembers_the_columns() {
    let case = Case::new();
    assert!(
        case.database
            .column_choices(StudentTable::Overview)
            .is_empty()
    );
    let choices = HashMap::from([("coach".to_string(), true), ("guild".to_string(), false)]);
    case.database
        .save_column_choices(StudentTable::Overview, &choices)
        .unwrap();
    assert_eq!(
        case.database.column_choices(StudentTable::Overview),
        choices
    );

    // A list from before 2026-12-02: Gilde and the columns of spec 082 keep their standard.
    case.database
        .set_setting("overview_visible_columns", r#"["coach"]"#)
        .unwrap();
    let columns = case.overview().columns(
        StudentTable::Overview,
        &case.database.column_choices(StudentTable::Overview),
        &[],
    );
    assert!(columns.contains(&Column::Guild) && columns.contains(&Column::Coach));
    assert!(!columns.contains(&Column::GuildMaster));
}

#[test]
fn remembers_the_colours_that_are_off() {
    let case = Case::new();
    assert!(case.database.colours_off().is_empty());
    let off = ["n0".to_string(), "pending".to_string()];
    case.database.save_colours_off(&off).unwrap();
    assert_eq!(case.database.colours_off(), off);
}

#[test]
fn the_semester_period_of_the_user() {
    let case = Case::new();
    assert_eq!(Period::saved(&case.database), None);
    PERIOD.save(&case.database).unwrap();
    assert_eq!(Period::saved(&case.database), Some(PERIOD));
    assert_eq!(
        case.database.setting("semester_start").as_deref(),
        Some("2026-09-01")
    );
}

#[test]
fn the_student_list_remembers_its_own_choices() {
    let case = Case::new();
    let list = StudentTable::List;
    let off = |keys: &[&str]| keys.iter().map(|key| (key.to_string(), false)).collect();
    let standard: HashMap<_, _> = off(&["coachfull", "guildmasterfull"]);
    assert_eq!(case.database.column_choices(list), standard);
    let mut choices = off(&["track", "portflow"]);
    case.database.save_column_choices(list, &choices).unwrap();
    assert_eq!(case.database.column_choices(list), choices);
    // As the Python app stored it at first.
    let old = r#"["track"]"#;
    case.database
        .set_setting("list_hidden_columns", old)
        .unwrap();
    choices.remove("portflow");
    choices.extend(standard);
    assert_eq!(case.database.column_choices(list), choices);

    let filters = HashMap::from([("semester".to_string(), "3".to_string())]);
    case.database.save_filters(list, &filters).unwrap();
    assert_eq!(case.database.saved_filters(list), filters);
    assert!(
        case.database
            .saved_filters(StudentTable::Overview)
            .is_empty()
    );
}
