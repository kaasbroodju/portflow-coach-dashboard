//! One database for both apps (spec 085, F4). Invented data.

use std::fs;
use std::path::PathBuf;

use domain::{IndexStore, LEF, Piece, Source, ThemeOutcome, ThemeStore, request_themes};
use jiff::Timestamp;
use local_repository::Database;
use rusqlite::{Connection, types::FromSql};
use tempfile::TempDir;

const NOON: Timestamp = Timestamp::constant(1_797_505_200, 0);

/// As it was when the Rust app made its copy.
const BEFORE: &str = "
    INSERT INTO settings VALUES ('portflow_token', 'geheim.nep.token'),
        ('ai_claude_api_key', 'geheime-sleutel'), ('semester_start', '2026-09-01');
    INSERT INTO staff (id, name, is_coach) VALUES (1, 'Marieke Ploeg', 1);
    INSERT INTO squads (id, number, name, full_name) VALUES (1, '01', 'Horizon', '01 Horizon');
    INSERT INTO guilds (id, code, name) VALUES (1, 'FE', 'Front-end'), (2, 'BE', 'Back-end');
    INSERT INTO custom_columns (id, code, name, type) VALUES (1, 'K', 'Keuze', 'choice');
    INSERT INTO choice_lists (id, kind, column_id) VALUES (90, 'column', 1);
    INSERT INTO choice_items (id, list_id, code) VALUES (900, 90, 'Ja'), (901, 90, 'Nee');
    INSERT INTO students (id, name, semester, portflow_user_id, fetched_at) VALUES
        (1, 'Bram Kok', 3, 11, '2026-12-01T10:00:00Z'),
        (2, 'Eva Jansen', 3, NULL, '2026-12-01T10:00:00Z');
    INSERT INTO student_guilds (student_id, guild_id) VALUES (1, 1);
    INSERT INTO custom_values VALUES (1, 1, '900');
    INSERT INTO evaluations (id, student_id, skill, kind, date, review_request_id, text) VALUES
        (1, 1, 'PL', 'self', '2026-12-01', 110, '<p>Volgens de cirkel van Korthagen.</p>');
    INSERT INTO received_requests (review_request_id, title, student_portflow_id, status) VALUES
        (110, 'PL Bram', 11, 'not_started');
    INSERT INTO review_drafts VALUES (110, 'PL', 1, 'Eerst', '2026-12-01T10:00:00Z');
    INSERT INTO ask_talks VALUES (1, 'Wie?', '2026-12-01T10:00:00Z');
    INSERT INTO ask_turns (talk_id, question, state, asked_at) VALUES
        (1, 'Wie?', 'done', '2026-12-01T10:00:00Z');
    INSERT INTO notes (student_id, text, created_at) VALUES (1, 'Notitie', '2026-12-01');
";

/// Later in the Python app. Student 3 and project 2 are others than in the Rust app.
const PYTHON: &str = "
    INSERT INTO students (id, name, portflow_user_id) VALUES (3, 'Noor Bakker', 13);
    INSERT INTO squads (id, number, name, full_name) VALUES (2, '02', 'Lantaarn', '02 Lantaarn');
    UPDATE students SET student_number = '123' WHERE id = 1;
    INSERT INTO review_drafts VALUES (111, 'SW', 2, 'In Python', '2026-12-05T10:00:00Z');
    INSERT INTO ask_talks VALUES (2, 'Python?', '2026-12-05T10:00:00Z');
    INSERT INTO ask_turns (talk_id, question, state, asked_at) VALUES
        (2, 'Python?', 'done', '2026-12-05T10:00:00Z');
    INSERT INTO themes VALUES (1, 'Reflectie', 'Een methode', 'PL', 1, 'a', '2026-12-05T10:00:00Z');
    CREATE TABLE theme_results (theme_id, review_request_id, skill, outcome, quote, source,
        unreadable, model, theme_updated, checked_at);
    INSERT INTO theme_results VALUES (1, 110, 'PL', 'gevonden', 'cirkel van Korthagen',
        'Zelfevaluatie', '[]', 'm', '2026-12-05T10:00:00Z', 'x');
";

/// Later in the Rust app.
const RUST: &str = "
    UPDATE settings SET value = '2026-09-07' WHERE key = 'semester_start';
    INSERT INTO squads (id, number, name, full_name) VALUES (2, '03', 'Zeilen', '03 Zeilen');
    INSERT INTO students (id, name, portflow_user_id, squad_id) VALUES (3, 'Daan Mol', 14, 2);
    UPDATE students SET semester = 4, squad_id = 2, is_hidden = 1, portflow_user_id = 12,
        fetched_at = '2026-12-06T10:00:00Z' WHERE id = 2;
    DELETE FROM student_guilds;
    INSERT INTO student_guilds (student_id, guild_id, guild_master_id) VALUES (1, 2, 1);
    INSERT INTO choice_items (id, list_id, code) VALUES (950, 90, 'Misschien');
    UPDATE custom_values SET value = '950';
    INSERT INTO evaluations (student_id, skill, kind, date, review_request_id) VALUES
        (2, 'SW', 'self', '2026-12-06', 111);
    UPDATE review_drafts SET level = 2, text = 'Later', updated_at = '2026-12-06T10:00:00.5Z';
    INSERT INTO review_draft_extras (review_request_id, general) VALUES (110, 'Goed bezig');
    INSERT INTO ask_turns (talk_id, question, state, asked_at) VALUES
        (1, 'En toen?', 'done', '2026-12-06T10:00:00Z');
    INSERT INTO ask_talks VALUES (2, 'Rust?', '2026-12-06T10:00:00Z');
    INSERT INTO ask_turns (talk_id, question, state, asked_at) VALUES
        (2, 'Rust?', 'done', '2026-12-06T10:00:00Z');
    INSERT INTO themes VALUES (1, 'Bronnen', 'APA', 'OC', 1, 'b', '2026-12-06T10:00:00Z');
";

struct Case {
    folder: TempDir,
    shared: PathBuf,
    own: PathBuf,
}

impl Case {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let shared = folder.path().join("dashboard.sqlite3");
        let own = folder.path().join("rust/dashboard.sqlite3");
        for (path, later) in [(&shared, PYTHON), (&own, RUST)] {
            Database::open(path).unwrap();
            let sql = Connection::open(path).unwrap();
            sql.execute_batch(BEFORE).unwrap();
            sql.execute_batch(later).unwrap();
        }
        Self {
            folder,
            shared,
            own,
        }
    }

    fn open(&self) -> Database {
        Database::open_shared(&self.shared, &self.own, NOON).unwrap()
    }

    fn rows<T: FromSql>(&self, sql: &str) -> Vec<T> {
        let connection = Connection::open(&self.shared).unwrap();
        let mut rows = connection.prepare(sql).unwrap();
        let rows = rows.query_map([], |row| row.get(0)).unwrap();
        rows.collect::<Result<_, _>>().unwrap()
    }

    fn texts(&self, sql: &str) -> Vec<String> {
        self.rows(sql)
    }
}

#[test]
fn what_was_made_in_both_apps_is_there() {
    let case = Case::new();
    case.open();
    let students = "SELECT s.name || '|' || COALESCE(semester, '-') || '|' || is_hidden || '|'
                        || COALESCE(q.name, '-') || '|' || COALESCE(student_number, '-')
                    FROM students s LEFT JOIN squads q ON q.id = s.squad_id ORDER BY s.name";
    assert_eq!(
        case.texts(students),
        [
            "Bram Kok|3|0|-|123",
            "Daan Mol|-|0|Zeilen|-",
            "Eva Jansen|4|1|Zeilen|-",
            "Noor Bakker|-|0|-|-",
        ],
        "student 3 and project 2 were others in each app"
    );
    let guilds = "SELECT s.name || g.code || COALESCE(t.name, '') FROM student_guilds x
                  JOIN students s ON s.id = x.student_id JOIN guilds g ON g.id = x.guild_id
                  LEFT JOIN staff t ON t.id = x.guild_master_id";
    assert_eq!(case.texts(guilds), ["Bram KokBEMarieke Ploeg"]);
    let choice = "SELECT i.code FROM custom_values v JOIN choice_items i
                  ON CAST(i.id AS TEXT) = v.value";
    assert_eq!(case.texts(choice), ["Misschien"]);
    let drafts = "SELECT text FROM review_drafts ORDER BY review_request_id";
    assert_eq!(case.texts(drafts), ["Later", "In Python"]);
    let extras = "SELECT general FROM review_draft_extras";
    assert_eq!(case.texts(extras), ["Goed bezig"]);
    let questions = "SELECT t.title || ' ' || u.question FROM ask_turns u
                     JOIN ask_talks t ON t.id = u.talk_id ORDER BY u.asked_at";
    assert_eq!(
        case.texts(questions),
        [
            "Wie? Wie?",
            "Python? Python?",
            "Wie? En toen?",
            "Rust? Rust?"
        ]
    );
    let themes = "SELECT title FROM themes ORDER BY title";
    assert_eq!(case.texts(themes), ["Bronnen", "Reflectie"]);
    let evaluations = "SELECT s.name || e.skill FROM evaluations e
                       JOIN students s ON s.id = e.student_id ORDER BY 1";
    assert_eq!(case.texts(evaluations), ["Bram KokPL", "Eva JansenSW"]);
    assert_eq!(case.texts("SELECT text FROM notes"), ["Notitie"]);
    let start = "SELECT value FROM settings WHERE key = 'semester_start'";
    assert_eq!(case.texts(start), ["2026-09-07"], "the choice in this app");
    let wrong: Vec<String> = case.texts("SELECT \"table\" FROM pragma_foreign_key_check");
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn it_is_done_once_with_backups_without_secrets() {
    let case = Case::new();
    case.open();
    assert!(!case.own.exists());
    let backups = fs::read_dir(case.folder.path().join("reservekopieen")).unwrap();
    let backups: Vec<PathBuf> = backups.map(|file| file.unwrap().path()).collect();
    assert_eq!(backups.len(), 2);
    for path in backups {
        let bytes = fs::read(path).unwrap();
        for secret in ["geheim.nep.token", "geheime-sleutel"] {
            let secret = secret.as_bytes();
            assert!(!bytes.windows(secret.len()).any(|part| part == secret));
        }
    }
    let token = "SELECT value FROM settings WHERE key = 'portflow_token'";
    assert_eq!(case.texts(token), ["geheim.nep.token"], "still logged in");
}

/// As when the program stopped before the old file was gone.
#[test]
fn doing_it_again_changes_nothing() {
    let case = Case::new();
    let copy = fs::read(&case.own).unwrap();
    let everything = |case: &Case| {
        let tables = "SELECT name FROM sqlite_master WHERE type = 'table'
                      AND name NOT LIKE 'index_words%' ORDER BY name";
        let tables = case.texts(tables).into_iter();
        let count = |table: String| {
            let count = case.rows::<i64>(&format!("SELECT COUNT(*) FROM \"{table}\""))[0];
            (table, count)
        };
        tables.map(count).collect::<Vec<_>>()
    };
    case.open();
    let once = everything(&case);
    fs::write(&case.own, copy).unwrap();
    Database::open_shared(
        &case.shared,
        &case.own,
        NOON + jiff::SignedDuration::from_secs(1),
    )
    .unwrap();
    assert_eq!(everything(&case), once);
}

#[test]
fn a_mistake_changes_nothing() {
    let case = Case::new();
    fs::write(&case.own, "geen database").unwrap();
    assert!(Database::open_shared(&case.shared, &case.own, NOON).is_err());
    assert!(case.own.exists());
    assert_eq!(case.texts("SELECT name FROM students").len(), 3);
}

#[test]
fn with_only_one_of_both() {
    let case = Case::new();
    fs::remove_file(&case.shared).unwrap();
    case.open();
    assert_eq!(
        case.texts("SELECT name FROM students WHERE id = 3"),
        ["Daan Mol"]
    );
    assert!(!case.own.exists());
    case.open();
}

#[test]
fn what_python_found_about_a_theme_still_counts() {
    let case = Case::new();
    let database = case.open();
    let shown = request_themes(&database, &LEF, 110).unwrap();
    let mut found = shown.skills[0].with(ThemeOutcome::Found);
    assert_eq!(found.next().unwrap().1.quote, "cirkel van Korthagen");
    assert_eq!(shown.unchecked(), 0);

    let theme = database.themes().unwrap();
    let theme = theme.iter().find(|theme| theme.title == "Reflectie");
    database.delete_theme(theme.unwrap().id).unwrap();
    case.open();
    assert!(database.theme_results(110).unwrap().is_empty(), "only once");
}

#[test]
fn a_vector_of_the_same_text_is_taken_over() {
    let case = Case::new();
    let database = case.open();
    let sql = Connection::open(&case.shared).unwrap();
    sql.execute_batch(
        "CREATE TABLE emb_chunks (item, source, part, context, text, model, search_vector);
         INSERT INTO emb_chunks VALUES
             ('L1', 'self', 0, 'Van Coach 2.', 'Met Medestudent 13 in 2026.', 'bge-m3', x'0000803F00000000'),
             ('L2', 'self', 0, '', 'Was anders', 'bge-m3', x'0000803F00000000');",
    )
    .unwrap();
    let piece = |item: &str, context: &str, text: &str| Piece {
        student: 1,
        item: item.into(),
        source: Source::SelfEvaluation,
        part: 0,
        context: context.into(),
        text: text.into(),
    };
    let pieces = [
        piece("L1", "Van Coach.", "Met Medestudent in 2026."),
        piece("L2", "", "Is nu dit"),
    ];
    database.save_pieces(&pieces).unwrap();
    let counts = database.index_counts("bge-m3").unwrap();
    assert_eq!((counts.total, counts.ready), (2, 1));
    let left = database.without_vector("bge-m3").unwrap();
    assert!(left[0].1.ends_with("Is nu dit"));
}
