//! Translated from tests/test_columns_choices.py, test_custom_in_edit.py and test_tribe.py, as far
//! as they are about what is stored. All names are invented.

use std::path::PathBuf;

use domain::{
    ChoiceList, ChoiceListKind, ColumnDetails, ColumnKind, ColumnStore, Direction, Grouping, LEF,
    Overview, OverviewStore, Period, Settings, StudentDetailsStore, StudentField, StudentTable,
};
use jiff::civil::date;
use local_repository::Database;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

struct Case {
    database: Database,
    sql: Connection,
    path: PathBuf,
    _folder: tempfile::TempDir,
}

impl Case {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.sqlite3");
        let database = Database::open(&path).unwrap();
        let sql = Connection::open(&path).unwrap();
        let students =
            "INSERT INTO students (id, name) VALUES (1, 'Lotte Bakker'), (2, 'Sem de Wit')";
        sql.execute(students, []).unwrap();
        Self {
            database,
            sql,
            path,
            _folder: folder,
        }
    }

    fn column(&self, code: &str, name: &str, kind: ColumnKind) -> i64 {
        let details = ColumnDetails {
            code: code.into(),
            name: name.into(),
            description: String::new(),
            kind,
        };
        self.database.save_column(None, &details).unwrap();
        let columns = self.database.own_columns().unwrap();
        columns.last().unwrap().column.id
    }

    fn list(&self, kind: ChoiceListKind) -> ChoiceList {
        let mut lists = self.database.choice_lists().unwrap().into_iter();
        lists.rfind(|list| list.kind == kind).unwrap()
    }

    fn codes(&self, kind: ChoiceListKind) -> Vec<String> {
        let choices = self.list(kind).choices.into_iter();
        choices.map(|listed| listed.choice.code).collect()
    }

    /// Adds a choice, and returns its id.
    fn choice(&self, kind: ChoiceListKind, code: &str) -> i64 {
        let list = self.list(kind).id;
        self.database.add_choice(list, code, "").unwrap();
        self.list(kind).choices.last().unwrap().choice.id
    }

    fn fill(&self, student: i64, column: i64, value: impl ToString) {
        let value = value.to_string();
        let field = StudentField::Custom { column, value };
        self.database.set_field(student, field).unwrap();
    }

    fn overview(&self) -> Overview {
        let period = Period::running_semester(date(2026, 11, 9));
        self.database.overview(&LEF, period).unwrap()
    }

    fn values(&self) -> i64 {
        let sql = "SELECT COUNT(*) FROM custom_values";
        self.sql.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    /// Starts again, as with a database from before the field Tribe existed.
    fn upgrade(&self) {
        let sql = "DELETE FROM settings WHERE key = 'tribe_column_adopted'";
        self.sql.execute(sql, []).unwrap();
        Database::open(&self.path).unwrap();
    }

    fn json(&self, key: &str) -> Value {
        serde_json::from_str(&self.database.setting(key).unwrap()).unwrap()
    }
}

#[test]
fn a_choice_column_has_its_own_list() {
    let case = Case::new();
    let column = case.column("WP", "Werkplek", ColumnKind::Choice);
    let list = case.list(ChoiceListKind::Column(column));
    assert_eq!((&*list.name, list.choices.len()), ("Werkplek", 0));
    case.column("NO", "Notitie", ColumnKind::Text);
    let lists = case.database.choice_lists().unwrap();
    let names: Vec<_> = lists.iter().map(|list| &*list.name).collect();
    assert_eq!(names, ["Invulling", "Rol in de squad", "Tribe", "Werkplek"]);
}

#[test]
fn a_column_changes_but_not_its_kind() {
    let case = Case::new();
    let column = case.column("WP", "Werkplek", ColumnKind::Text);
    let details = ColumnDetails {
        code: "PL2".into(),
        name: "Plek".into(),
        description: "waar".into(),
        kind: ColumnKind::Choice,
    };
    case.database.save_column(Some(column), &details).unwrap();
    let columns = case.database.own_columns().unwrap();
    let expected = ColumnDetails {
        kind: ColumnKind::Text,
        ..details
    };
    assert_eq!(columns[0].column.details, expected);
    assert!(case.database.save_column(Some(99), &expected).is_err());
}

#[test]
fn columns_change_places() {
    let case = Case::new();
    let [a, b, c] = ["A1", "B1", "C1"].map(|code| case.column(code, code, ColumnKind::Text));
    let order = || {
        let columns = case.overview().custom_columns.into_iter();
        columns.map(|column| column.id).collect::<Vec<_>>()
    };
    assert_eq!(order(), [a, b, c]);
    case.database.move_column(c, Direction::Up).unwrap();
    assert_eq!(order(), [a, c, b]);
    case.database.move_column(a, Direction::Up).unwrap();
    case.database.move_column(b, Direction::Down).unwrap();
    assert_eq!(order(), [a, c, b]);
    case.database.move_column(a, Direction::Down).unwrap();
    assert_eq!(order(), [c, a, b]);
}

#[test]
fn a_column_goes_with_its_values_and_list() {
    let case = Case::new();
    let column = case.column("WP", "Werkplek", ColumnKind::Choice);
    let home = case.choice(ChoiceListKind::Column(column), "Thuis");
    case.fill(1, column, home);
    assert_eq!(case.database.own_columns().unwrap()[0].students, 1);
    case.database.delete_column(column).unwrap();
    assert!(case.database.own_columns().unwrap().is_empty());
    assert_eq!(case.values(), 0);
    let sql = "SELECT COUNT(*) FROM choice_items WHERE id = ?1";
    let left: i64 = case
        .sql
        .query_row(sql, params![home], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 0);
    assert_eq!(case.database.choice_lists().unwrap().len(), 3);
}

#[test]
fn a_new_database_has_the_standard_lists() {
    let case = Case::new();
    for kind in [ChoiceListKind::Track, ChoiceListKind::SquadRole] {
        assert!(!case.codes(kind).is_empty());
        assert!(case.list(kind).missing_standard().is_empty());
    }
    assert!(case.codes(ChoiceListKind::Tribe).is_empty());
}

#[test]
fn a_changed_choice_changes_everywhere() {
    let case = Case::new();
    let role = case.list(ChoiceListKind::SquadRole).choices[1].choice.id;
    let field = StudentField::SquadRole(Some(role));
    case.database.set_field(1, field).unwrap();
    case.database
        .change_choice(role, "Scrum", "scrum master")
        .unwrap();
    let role = case.overview().students[0].squad_role.clone().unwrap();
    assert_eq!((&*role.code, &*role.description), ("Scrum", "scrum master"));
    assert!(case.database.change_choice(999, "X", "").is_err());
}

#[test]
fn the_order_of_the_choices_counts_everywhere() {
    let case = Case::new();
    let internship = case.list(ChoiceListKind::Track).choices[2].choice.id;
    for _ in 0..3 {
        case.database
            .move_choice(internship, Direction::Up)
            .unwrap();
    }
    let codes = case.codes(ChoiceListKind::Track);
    assert_eq!(codes[..2], ["Stage", "Open projecten"]);
    assert_eq!(case.overview().tracks[0].code, "Stage");
    assert_eq!(
        case.database.student_choices().unwrap().tracks[0].id,
        internship
    );
    // The other lists stay as they are.
    assert_eq!(case.codes(ChoiceListKind::SquadRole)[0], "PO");
}

#[test]
fn whoever_had_a_deleted_choice_has_none() {
    let case = Case::new();
    let minor = case.list(ChoiceListKind::Track).choices[3].choice.id;
    let column = case.column("WP", "Werkplek", ColumnKind::Choice);
    let home = case.choice(ChoiceListKind::Column(column), "Thuis");
    let office = case.choice(ChoiceListKind::Column(column), "Kantoor");
    // The same text in another column is not that choice.
    let text = case.column("NO", "Notitie", ColumnKind::Text);
    for student in [1, 2] {
        let field = StudentField::Track(Some(minor));
        case.database.set_field(student, field).unwrap();
        case.fill(student, text, home);
    }
    case.fill(1, column, home);
    case.fill(2, column, office);
    let track = &case.list(ChoiceListKind::Track).choices[3];
    assert_eq!((&*track.choice.code, track.students), ("Minor", 2));
    let workplaces = case.list(ChoiceListKind::Column(column)).choices;
    assert_eq!(workplaces[0].students, 1);

    case.database.delete_choice(minor).unwrap();
    case.database.delete_choice(home).unwrap();
    let students = case.overview().students;
    assert!(students.iter().all(|row| row.track.is_none()));
    assert!(!students[0].custom.contains_key(&column));
    assert_eq!(students[1].custom[&column].text(), "Kantoor");
    assert_eq!(case.values(), 3);
}

#[test]
fn the_standard_comes_back_at_the_end() {
    let case = Case::new();
    let tracks = case.list(ChoiceListKind::Track);
    let (first, graduation) = (tracks.choices[0].choice.id, tracks.choices[4].choice.id);
    case.database.delete_choice(graduation).unwrap();
    case.database.change_choice(first, "OP", "Eigen").unwrap();
    let missing = case.list(ChoiceListKind::Track).missing_standard();
    for (code, description) in missing {
        case.database
            .add_choice(tracks.id, code, description)
            .unwrap();
    }
    let expected = [
        "OP",
        "Open innovatieproject",
        "Stage",
        "Minor",
        "Duaal",
        "Open projecten",
        "Afstuderen",
    ];
    assert_eq!(case.codes(ChoiceListKind::Track), expected);
}

#[test]
fn values_are_filled_in_and_cleared() {
    let case = Case::new();
    let column = case.column("AW", "Aanwezigheid", ColumnKind::Percentage);
    let other = case.column("NO", "Notitie", ColumnKind::Text);
    case.fill(1, column, 75);
    case.fill(1, other, "Let op");
    assert_eq!(case.overview().students[0].custom[&column].text(), "75");

    let (mut details, _) = case.database.student_details(1).unwrap().unwrap();
    let filled = [(column, "75".to_string()), (other, "Let op".to_string())];
    assert_eq!(details.custom, filled);
    // What is not in the form stays as it is.
    details.custom = vec![(column, String::new())];
    case.database.save_student(Some(1), &details).unwrap();
    let (details, _) = case.database.student_details(1).unwrap().unwrap();
    assert_eq!(details.custom, filled[1..]);

    let mut new = details.clone();
    new.name = "Noor Smit".into();
    let id = case.database.save_student(None, &new).unwrap();
    let (new, _) = case.database.student_details(id).unwrap().unwrap();
    assert_eq!(new.custom, filled[1..]);
}

/// The choice column "Tribe" that the user made before the field existed, filled in for Lotte.
fn own_tribe_column(case: &Case) -> (i64, i64) {
    let column = case.column("TR", " Tribe", ColumnKind::Choice);
    let item = case.choice(ChoiceListKind::Column(column), "David/Peter");
    case.fill(1, column, item);
    (column, item)
}

#[test]
fn an_own_column_tribe_becomes_the_field() {
    let case = Case::new();
    let (_, item) = own_tribe_column(&case);
    case.upgrade();
    let overview = case.overview();
    let tribes: Vec<_> = overview
        .students
        .iter()
        .map(|row| row.tribe.as_ref().map(|tribe| tribe.id))
        .collect();
    assert_eq!(tribes, [Some(item), None]);
    assert!(overview.custom_columns.is_empty());
    assert_eq!(case.codes(ChoiceListKind::Tribe), ["David/Peter"]);
    assert_eq!(case.values(), 0);
    // It was in sight, so it still is.
    let choices = case.database.column_choices(StudentTable::Overview);
    assert_eq!(choices.get("tribe"), Some(&true));
}

#[test]
fn what_was_remembered_about_an_own_column_tribe_stays() {
    let case = Case::new();
    let (column, item) = own_tribe_column(&case);
    let (filter, key) = (format!("kolom{column}"), format!("custom:{column}"));
    for (name, value) in [
        (
            "filters_overview",
            json!({"groep": filter, &filter: item.to_string()}),
        ),
        (
            "overview_visible_columns",
            json!({&key: false, "track": true}),
        ),
        ("list_hidden_columns", json!({"hidden": [key, "coachfull"]})),
        ("detailed_table_order", json!(["levels", key])),
    ] {
        case.database.set_setting(name, &value.to_string()).unwrap();
    }
    case.upgrade();
    assert_eq!(
        case.json("filters_overview"),
        json!({"groep": "tribe", "tribe": item.to_string()})
    );
    assert_eq!(
        case.json("overview_visible_columns"),
        json!({"tribe": false, "track": true})
    );
    assert_eq!(
        case.json("list_hidden_columns"),
        json!({"hidden": ["tribe", "coachfull"]})
    );
    assert_eq!(
        case.json("detailed_table_order"),
        json!(["levels", "tribe", "squad", "semester", "role"])
    );
    let saved = case.database.saved_filters(StudentTable::Overview);
    let filters = domain::Filters::from_saved(&saved, &case.overview());
    assert_eq!(filters.grouping, Some(Grouping::Tribe));
    assert_eq!(filters.tribe, Some(item));
}

#[test]
fn other_own_columns_stay() {
    let case = Case::new();
    case.column("TR", "Tribe", ColumnKind::Text);
    case.column("WP", "Werkplek", ColumnKind::Choice);
    case.upgrade();
    assert_eq!(case.database.own_columns().unwrap().len(), 2);
    assert!(case.database.setting("overview_visible_columns").is_none());
    // One that was made after the field existed is the user's own.
    own_tribe_column(&case);
    Database::open(&case.path).unwrap();
    assert_eq!(case.database.own_columns().unwrap().len(), 3);
}
