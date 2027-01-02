//! Translated from tests/test_evaluations_layout.py, test_parts_order.py, test_table_columns.py,
//! test_week_kinds.py and test_workload.py, as far as they are about what is stored.

use domain::{
    BlockKind, ColourScheme, Direction, EvaluationStore, LaidOutPage, OverviewStore, PageLayout,
    PagePart, Settings, StudentTable, SubmittedColours, hidden_kinds, toggle_kind,
};
use local_repository::Database;
use rusqlite::Connection;
use tempfile::TempDir;

fn database() -> (Database, TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open(&folder.path().join("test.sqlite3")).unwrap();
    (database, folder)
}

fn shown(database: &Database, page: LaidOutPage) -> Vec<PagePart> {
    PageLayout::load(database, page).shown()
}

const STANDARD: [PagePart; 3] = [PagePart::ToReview, PagePart::WeekChart, PagePart::Workload];

#[test]
fn the_parts_of_a_new_installation() {
    let (database, _folder) = database();
    assert_eq!(shown(&database, LaidOutPage::Evaluations), STANDARD);
    let overview = PageLayout::load(&database, LaidOutPage::Overview);
    assert_eq!(
        overview.shown(),
        [PagePart::DetailedTable, PagePart::WeekChart]
    );
    assert!(overview.has_filters_in_table());
    assert_eq!(
        overview.summary(),
        "Gedetailleerde tabel, evaluaties per week"
    );
    database.set_setting("evaluations_parts", "kapot").unwrap();
    assert_eq!(shown(&database, LaidOutPage::Evaluations), STANDARD);
}

#[test]
fn the_choices_of_the_python_app_keep_their_meaning() {
    let (database, _folder) = database();
    database
        .set_setting("overview_parts", r#"["table"]"#)
        .unwrap();
    database
        .set_setting(
            "evaluations_parts",
            r#"["colleague", "progress", "onbekend"]"#,
        )
        .unwrap();
    assert_eq!(
        shown(&database, LaidOutPage::Overview),
        [PagePart::DetailedTable]
    );
    let expected = [PagePart::CompactTable, PagePart::WithColleague];
    assert_eq!(shown(&database, LaidOutPage::Evaluations), expected);
}

#[test]
fn moves_and_switches_parts() {
    let (database, _folder) = database();
    let page = LaidOutPage::Evaluations;
    let mut layout = PageLayout::load(&database, page);
    layout.move_part(PagePart::Workload, Direction::Up);
    layout.save(&database).unwrap();
    let moved = [PagePart::ToReview, PagePart::Workload, PagePart::WeekChart];
    assert_eq!(shown(&database, page), moved);

    let mut layout = PageLayout::load(&database, page);
    assert!(layout.uses_who());
    layout.toggle(PagePart::WeekChart);
    layout.move_part(PagePart::CompactTable, Direction::Up);
    layout.save(&database).unwrap();
    let layout = PageLayout::load(&database, page);
    assert_eq!(layout.shown(), [PagePart::ToReview, PagePart::Workload]);
    assert!(!layout.uses_who());
    assert_eq!(layout.summary(), "Te beoordelen door mij, werkvoorraad");
    assert_eq!(
        layout.parts()[0],
        (PagePart::CompactTable, false),
        "above the one that was first"
    );
}

#[test]
fn the_filters_are_above_the_parts_unless_the_detailed_table_is_first() {
    let (database, _folder) = database();
    let mut layout = PageLayout::load(&database, LaidOutPage::Overview);
    layout.toggle(PagePart::CompactTable);
    assert!(!layout.has_filters_in_table());
    layout.toggle(PagePart::CompactTable);
    layout.move_part(PagePart::WeekChart, Direction::Up);
    layout.move_part(PagePart::WeekChart, Direction::Up);
    assert!(!layout.has_filters_in_table());
    for part in layout.shown() {
        layout.toggle(part);
    }
    assert_eq!(layout.summary(), "Niets op Overzicht");
}

#[test]
fn remembers_which_kinds_are_hidden() {
    let (database, _folder) = database();
    assert!(hidden_kinds(&database).is_empty());
    toggle_kind(&database, BlockKind::WithMe).unwrap();
    toggle_kind(&database, BlockKind::Achieved).unwrap();
    assert_eq!(
        hidden_kinds(&database),
        [BlockKind::Achieved, BlockKind::WithMe]
    );
    let stored = database.setting("week_chart_hidden").unwrap();
    assert!(stored.contains("pending") && !stored.contains("pending_other"));
    toggle_kind(&database, BlockKind::Achieved).unwrap();
    assert_eq!(hidden_kinds(&database), [BlockKind::WithMe]);
}

#[test]
fn the_columns_of_the_compact_table_are_taken_over_once() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("test.sqlite3");
    let database = Database::open(&path).unwrap();
    let settings = [
        (
            "compact_table_columns",
            r#"{"on": ["levels", "squad", "coach"], "order": ["coach"]}"#,
        ),
        (
            "overview_visible_columns",
            r#"{"coach": false, "track": true}"#,
        ),
        (
            "detailed_table_order",
            r#"["levels", "track", "guild", "coach"]"#,
        ),
    ];
    for (key, value) in settings {
        database.set_setting(key, value).unwrap();
    }
    for _ in 0..2 {
        let database = Database::open(&path).unwrap();
        assert_eq!(database.setting("compact_table_columns"), None);
        let choices = database.column_choices(StudentTable::Overview);
        let is_on = |key: &str| choices[key];
        assert!(is_on("squad") && is_on("track"));
        assert!(!is_on("coach") && !is_on("semester") && !is_on("role"));
        let order = [
            "levels", "track", "guild", "squad", "semester", "role", "coach",
        ];
        assert_eq!(database.column_order(), order);
    }
}

#[test]
fn every_request_to_the_user_with_its_assessments() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("test.sqlite3");
    let database = Database::open(&path).unwrap();
    let sql = Connection::open(&path).unwrap();
    sql.execute_batch(
        "INSERT INTO students (id, name) VALUES (1, 'Lotte Bakker');
         INSERT INTO received_requests (review_request_id, status, created_at) VALUES
             (1, 'scored', '2026-09-22T10:00:00Z'), (2, 'not_started', '2026-09-23T10:00:00Z');
         INSERT INTO evaluations (student_id, skill, kind, date, assessor, review_request_id) VALUES
             (1, 'OC', 'self', '2026-09-22', NULL, 1),
             (1, 'OC', 'assessed', '2026-09-29', 'Marieke Ploeg', 1),
             (1, 'KO', 'assessed', '2026-09-29', NULL, 1);",
    )
    .unwrap();
    let mut histories = database.request_histories().unwrap();
    histories.sort_by_key(|request| request.created_at.clone());
    let day = "2026-09-29".to_string();
    let expected = [
        (day.clone(), "Marieke Ploeg".to_string()),
        (day, String::new()),
    ];
    assert_eq!(histories[0].assessments, expected);
    assert_eq!(
        (&*histories[1].status, histories[1].assessments.len()),
        ("not_started", 0)
    );
}

/// Translated from tests/test_colour_scheme.py and tests/test_submitted_to.py.
#[test]
fn the_colours_of_the_levels_are_remembered() {
    let (database, _folder) = database();
    assert_eq!(ColourScheme::load(&database), ColourScheme::OpenIct);
    ColourScheme::Hcai.save(&database).unwrap();
    assert_eq!(ColourScheme::load(&database), ColourScheme::Hcai);

    let standard = SubmittedColours::default();
    assert_eq!(SubmittedColours::load(&database), standard);
    let mut chosen = standard.clone();
    chosen.colleague.background = "#FFD9B0".into();
    chosen.me.mark = "rood; x".into();
    chosen.save(&database).unwrap();
    let stored = SubmittedColours::load(&database);
    assert_eq!(stored.colleague.background, "#ffd9b0");
    assert_eq!(
        stored.me, standard.me,
        "what is not a colour is the standard one"
    );
    // As the Python app stored it.
    database
        .set_setting(
            "submitted_colours",
            r##"{"me_bg": "#000000", "other_q": 7}"##,
        )
        .unwrap();
    let stored = SubmittedColours::load(&database);
    assert_eq!(stored.me.background, "#000000");
    assert_eq!(stored.colleague, standard.colleague);
}
