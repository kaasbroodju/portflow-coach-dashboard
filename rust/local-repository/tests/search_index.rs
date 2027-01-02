//! Translated from tests/test_search_index.py (spec 088, F12 and F13). Invented data; the fake
//! vector counts the words of a text.

use std::collections::HashSet;

use domain::{
    IndexStore, LEF, Piece, ReadEvidence, SearchStore, ShownNames, Source, StoreError, name_key,
};
use local_repository::{Database, SearchDatabase};
use rusqlite::Connection;
use tempfile::TempDir;

const MODEL: &str = "bge-m3";

fn vector(text: &str) -> Vec<f32> {
    let mut vector = vec![0.; 64];
    vector[0] = 0.01;
    let text = name_key(text);
    let words = text.split(|letter: char| !letter.is_alphanumeric());
    for word in words.filter(|word| word.len() > 3) {
        let place = word.bytes().fold(7_u32, |sum, byte| {
            sum.wrapping_mul(31).wrapping_add(byte.into())
        });
        vector[place as usize % 64] += 1.;
    }
    vector
}

struct Case {
    database: Database,
    search: SearchDatabase,
    sql: Connection,
    folder: TempDir,
}

impl Case {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let path = folder.path().join("test.sqlite3");
        let database = Database::open(&path).unwrap();
        let sql = Connection::open(&path).unwrap();
        sql.execute_batch(include_str!("asking.sql")).unwrap();
        Self {
            search: database.for_search().unwrap(),
            database,
            sql,
            folder,
        }
    }

    /// Returns the texts that got a vector.
    fn index(&self) -> Vec<String> {
        self.index_with(MODEL)
    }

    fn index_with(&self, model: &str) -> Vec<String> {
        let source = self.database.index_source().unwrap();
        let read = self.database.read_evidence().unwrap();
        let pieces = source.pieces(&LEF, &read);
        self.database.save_pieces(&pieces).unwrap();
        let todo = self.database.without_vector(model).unwrap();
        let vectors: Vec<_> = todo.iter().map(|(id, text)| (*id, vector(text))).collect();
        self.database.save_vectors(model, &vectors).unwrap();
        todo.into_iter().map(|(_, text)| text).collect()
    }

    fn piece(&self, item: &str, source: Source) -> Piece {
        let all = self.database.index_source().unwrap();
        let pieces = all.pieces(&LEF, &self.database.read_evidence().unwrap());
        let mut pieces = pieces.into_iter();
        let piece = pieces.find(|piece| piece.item == item && piece.source == source);
        piece.expect(item)
    }

    fn ranked(&self, query: &str, source: Source) -> Vec<String> {
        let vector = vector(query);
        let found = self.search.ranked(query, Some((MODEL, &vector)), &[source]);
        found.unwrap()
    }

    fn by_words(&self, query: &str, source: Source) -> Vec<String> {
        self.search.ranked(query, None, &[source]).unwrap()
    }

    fn run(&self, sql: &str) {
        self.sql.execute_batch(sql).unwrap();
    }
}

fn contains(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part} in {text}");
    }
}

#[test]
fn every_kind_of_text_has_its_context() {
    let case = Case::new();
    contains(
        &case.piece("B1-501", Source::Evidence).context,
        &[
            "Bewijsstuk \"Retro sprint 3\" (tekst)",
            "RE (Reflecteren)",
            "Genoemd in \"Reflectie sprint 3\"",
            "Feedback van coach: \"Welk punt raakte jou het meest?",
        ],
    );
    contains(
        &case.piece("E101-RE", Source::SelfEvaluation).context,
        &[
            "Zelfevaluatie bij \"Reflectie sprint 3\". Vaardigheid RE (Reflecteren). \
             Bewijsstukken: \"Retro sprint 3\".",
            "Beoordeling: \"Ga dieper in",
        ],
    );
    let assessment = case.piece("E101-RE", Source::Assessment);
    contains(&assessment.context, &["De student schreef:"]);
    contains(
        &case.piece("F302", Source::Feedback).context,
        &[
            "Reactie van coach bij bewijsstuk \"Testrapport API\"",
            "Antwoord op: \"Zijn mijn tests zo voldoende?\"",
        ],
    );
}

#[test]
fn no_names_and_not_too_long() {
    let case = Case::new();
    let long = "Lang verhaal over de sprint. ".repeat(100);
    case.run(&format!(
        "UPDATE evaluations SET review_request_title = 'RE Lina Post',
             text = '<p>Lina Post werkte samen met Noor Bakker. {long}</p>'
         WHERE review_request_id = 101"
    ));
    let source = case.database.index_source().unwrap();
    for piece in source.pieces(&LEF, &[]) {
        // Replacing a name can make it a little longer.
        assert!(piece.context.chars().count() <= 460, "{}", piece.context);
        for name in [
            "Lina Post",
            "Noor Bakker",
            "Marieke Ploeg",
            "Joost Hendriks",
        ] {
            let text = format!("{} {}", piece.context, piece.text);
            assert!(!text.contains(name), "{name} in {text}");
        }
    }
}

#[test]
fn nothing_changed_nothing_again() {
    let case = Case::new();
    assert!(!case.index().is_empty());
    assert!(case.index().is_empty());
    let counts = case.database.index_counts(MODEL).unwrap();
    assert_eq!(counts.ready, counts.total);
    assert!(case.search.has_vectors(MODEL).unwrap());
    assert!(!case.search.has_vectors("ander").unwrap());
}

#[test]
fn new_feedback_changes_only_what_belongs_to_it() {
    let case = Case::new();
    case.index();
    case.run(
        "INSERT INTO evidence_comments
             (comment_id, student_id, evidence_id, created_at, author_name, author_role, text)
         VALUES (399, 2, 502, '2026-12-01', 'Marieke Ploeg', 'coach',
             'Normaliseer je tabellen nog verder.')",
    );
    let again = case.index();
    assert_eq!(again.len(), 2, "the reply, and its evidence: {again:?}");
}

#[test]
fn a_new_person_changes_nothing() {
    let case = Case::new();
    case.run(
        "UPDATE evaluations SET text = '<p>Sem Visser hielp mij.</p>'
         WHERE review_request_id = 102 AND kind = 'self'",
    );
    case.index();
    case.run("INSERT INTO students (id, name) VALUES (7, 'Anna Appel')");
    assert!(case.index().is_empty());
}

#[test]
fn another_model_does_everything_again_with_the_evidence_that_was_read() {
    let case = Case::new();
    let read = ReadEvidence {
        student: 1,
        evidence: 501,
        version: "1".into(),
        text: "Inhoud van het stuk".into(),
    };
    case.database.save_read_evidence(&read).unwrap();
    assert_eq!(case.database.read_evidence().unwrap(), [read]);
    let first = case.index();
    assert!(
        first
            .iter()
            .any(|text| text.contains("Inhoud van het stuk"))
    );
    assert_eq!(case.index_with("ander"), first);
    assert!(!case.search.has_vectors(MODEL).unwrap());
    case.database.forget_read_evidence(&[(1, 501)]).unwrap();
    assert_eq!(case.index_with("ander").len(), 1);
}

#[test]
fn what_is_gone_disappears() {
    let case = Case::new();
    case.index();
    case.run("PRAGMA foreign_keys = ON; DELETE FROM students WHERE id = 2");
    let found = case.by_words("essentiële aspecten", Source::SelfEvaluation);
    assert!(!found.contains(&"E102-RE".into()), "at once");
    case.run("DELETE FROM evidence_comments WHERE comment_id = 303");
    case.index();
    assert!(case.by_words("snelheid", Source::Feedback).is_empty());
    case.run("INSERT INTO index_words (index_words) VALUES ('integrity-check')");
}

#[test]
fn the_words_leave_the_file() {
    let case = Case::new();
    case.index();
    case.run(
        "PRAGMA foreign_keys = ON; DELETE FROM students; VACUUM; PRAGMA wal_checkpoint(TRUNCATE)",
    );
    assert!(
        case.by_words("Korthagen", Source::SelfEvaluation)
            .is_empty()
    );
    let Case {
        database,
        search,
        sql,
        folder,
    } = case;
    drop((database, search, sql));
    let file = std::fs::read(folder.path().join("test.sqlite3")).unwrap();
    let file = String::from_utf8_lossy(&file).to_lowercase();
    assert!(!file.contains("korthagen"));
}

#[test]
fn vague_evidence_is_found_by_its_feedback() {
    let case = Case::new();
    case.run(
        "INSERT INTO evidence_items (student_id, evidence_id, name, kind, skills)
         VALUES (2, 510, 'Dit heb ik daarna aangepast en opnieuw getest', 'free_text', 'KPM');
         INSERT INTO evidence_comments
             (comment_id, student_id, evidence_id, created_at, author_name, author_role, text)
         VALUES (398, 2, 510, '2026-12-01', 'Marieke Ploeg', 'coach',
             'Het normaliseren van je tabellen kan beter.')",
    );
    case.index();
    let query = "normaliseren van tabellen";
    assert_eq!(case.ranked(query, Source::Evidence)[0], "B2-510");
    assert_eq!(case.by_words(query, Source::Evidence)[0], "B2-510");
}

#[test]
fn an_order_and_not_a_filter() {
    let case = Case::new();
    case.index();
    assert_eq!(case.ranked("STARR", Source::SelfEvaluation)[0], "E103-RE");
    let found = case.ranked("Korthagen", Source::SelfEvaluation);
    let all = case.database.index_source().unwrap().pieces(&LEF, &[]);
    let all = all.into_iter();
    let all = all.filter(|piece| piece.source == Source::SelfEvaluation);
    let all: HashSet<String> = all.map(|piece| piece.item).collect();
    assert_eq!(found.into_iter().collect::<HashSet<_>>(), all);
}

#[test]
fn words_work_without_a_model() {
    let case = Case::new();
    let source = case.database.index_source().unwrap();
    case.database
        .save_pieces(&source.pieces(&LEF, &[]))
        .unwrap();
    let mut found = case.by_words("Korthagen", Source::SelfEvaluation);
    found.sort();
    assert_eq!(found, ["E101-RE", "E105-RE"]);
    for query in ["", "\"", "* OR (", "NEAR(", "a", "AND", "-"] {
        case.by_words(query, Source::SelfEvaluation);
    }
}

#[test]
fn hidden_names_do_not_touch_the_index() -> Result<(), StoreError> {
    let case = Case::new();
    case.index();
    let window = case.database.for_window()?;
    window.hide(true)?;
    assert_eq!(case.by_words("Korthagen", Source::SelfEvaluation).len(), 2);
    assert_eq!(
        window.index_counts(MODEL)?,
        case.database.index_counts(MODEL)?
    );
    Ok(())
}
