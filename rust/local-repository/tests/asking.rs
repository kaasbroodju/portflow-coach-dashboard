//! Translated from tests/test_ask_page.py, as far as it is about what is kept and about the cards.
//! All names and texts are invented.

use domain::{
    AskedQuestion, AskingStore, Card, CardContent, EvaluationCard, EvidenceCard, Fit, FoundResult,
    QuestionEnd, QuestionState, SearchStep, Settings, Shown, ShownNames, found_lines, plain_text,
    show,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use local_repository::Database;
use rusqlite::Connection;
use tempfile::TempDir;

const NOON: Timestamp = Timestamp::constant(1_797_505_200, 0);

struct Case {
    database: Database,
    sql: Connection,
    _folder: TempDir,
}

impl Case {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let path = folder.path().join("test.sqlite3");
        let database = Database::open(&path).unwrap();
        let sql = Connection::open(&path).unwrap();
        sql.execute_batch(include_str!("asking.sql")).unwrap();
        Self {
            database: database.for_window().unwrap(),
            sql,
            _folder: folder,
        }
    }

    /// An answered question with these results.
    fn answered(&self, answer: &str, found: &[FoundResult]) -> i64 {
        let asked = self.database.add_question(None, "Korthagen?", "m", NOON);
        let (talk, question) = asked.unwrap();
        self.database
            .save_progress(question, &[], found, &[])
            .unwrap();
        let end = QuestionEnd {
            state: QuestionState::Done,
            answer: answer.into(),
            problem: String::new(),
            seconds: 51,
        };
        self.database.end_question(question, &end).unwrap();
        talk
    }

    fn shown(&self, talk: i64) -> Shown {
        let question = self.database.questions(talk).unwrap().remove(0);
        show(&self.database, &TimeZone::UTC, question).unwrap()
    }

    fn count(&self, table: &str) -> i64 {
        let sql = format!("SELECT count(*) FROM {table}");
        self.sql.query_row(&sql, [], |row| row.get(0)).unwrap()
    }
}

fn named(number: &str) -> FoundResult {
    FoundResult {
        number: number.into(),
        fit: None,
    }
}

fn fits(number: &str, is_sure: bool, quote: &str) -> FoundResult {
    FoundResult {
        fit: Some(Fit {
            is_sure,
            quote: quote.into(),
            criterion: "gebaseerd op Korthagen".into(),
        }),
        ..named(number)
    }
}

fn evaluation(card: &Card) -> &EvaluationCard {
    match &card.content {
        CardContent::Evaluation(card) => card,
        other => panic!("{other:?}"),
    }
}

fn evidence(card: &Card) -> &EvidenceCard {
    match &card.content {
        CardContent::Evidence(card) => card,
        other => panic!("{other:?}"),
    }
}

/// "[1]" is a link to the first card.
fn answer(shown: &Shown) -> String {
    let spans = shown.answer.iter().flat_map(|block| &block.spans);
    spans.map(|span| &*span.text).collect()
}

fn marked(text: &[domain::TextBlock]) -> Vec<&str> {
    let spans = text.iter().flat_map(|block| &block.spans);
    let marked = spans.filter(|span| span.is_marked);
    marked.map(|span| &*span.text).collect()
}

#[test]
fn a_question_is_kept_as_it_was() {
    let case = Case::new();
    let steps = [
        SearchStep {
            function: "zoek_evaluaties".into(),
            values: vec![("vaardigheid".into(), "RE".into())],
            total: Some(4),
            not_looked_at: Some("Van 3 studenten …".into()),
            ..SearchStep::default()
        },
        SearchStep {
            function: "beoordeel_teksten".into(),
            total: Some(4),
            read: Some(3),
            without_text: 1,
            has_failed: true,
            ..SearchStep::default()
        },
    ];
    let found = [fits("E101-RE", true, "Korthagen"), named("N1")];
    let (talk, question) = case
        .database
        .add_question(None, "Welke?", "m", NOON)
        .unwrap();
    case.database
        .save_progress(question, &steps, &found, &[])
        .unwrap();
    let saved = case.database.questions(talk).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].state, QuestionState::Running);
    assert_eq!(saved[0].steps, steps);
    assert_eq!(saved[0].found, found);

    case.database.close_unfinished().unwrap();
    let saved = case.database.questions(talk).unwrap();
    assert_eq!(saved[0].state, QuestionState::Stopped);
    assert!(saved[0].problem.contains("afgesloten"));
    assert_eq!(saved[0].found, found, "what was found stays");
}

#[test]
fn a_question_of_the_python_app() {
    let case = Case::new();
    case.sql
        .execute_batch(
            r#"INSERT INTO ask_talks (id, title, used_at)
                   VALUES (5, 'Oud', '2026-12-17T09:05:00.123456+00:00');
               INSERT INTO ask_turns (talk_id, question, state, answer, steps, items, asked_at)
                   VALUES (5, 'Oud', 'done', 'Zie [E101-RE].',
                       '[{"functie": "zoek_evaluaties", "waarden": {"niveau": 2, "x": ["RE", "PL"]},
                          "totaal": 2, "fout": null}]',
                       '[{"nummer": "E101-RE"}, {"voorstel": {"titel": "x"}}]', '2026-12-17');"#,
        )
        .unwrap();
    let saved = case.database.questions(5).unwrap().remove(0);
    assert_eq!(saved.found, [named("E101-RE")]);
    let text = saved.steps[0].text();
    assert_eq!(
        (&*text.how, &*text.count),
        ("niveau 2, RE, PL", "2 gevonden")
    );
    let talks = case.database.asking_talks().unwrap();
    let today = "2026-12-17".parse().unwrap();
    assert_eq!(talks[0].when(today, &TimeZone::UTC), "09:05");
}

#[test]
fn the_last_used_conversation_is_first() {
    let case = Case::new();
    let ask = |talk, question, later| {
        let now = NOON + jiff::SignedDuration::from_secs(later);
        case.database
            .add_question(talk, question, "m", now)
            .unwrap()
            .0
    };
    let (first, second) = (ask(None, "Eerste", 0), ask(None, "Tweede", 1));
    let ids = || {
        let talks = case.database.asking_talks().unwrap();
        talks.iter().map(|talk| talk.id).collect::<Vec<_>>()
    };
    assert_eq!(ids(), [second, first]);
    assert_eq!(ask(Some(first), "Verder", 2), first);
    assert_eq!(ids(), [first, second]);

    case.database.delete_talk(first).unwrap();
    assert_eq!(ids(), [second]);
    assert_eq!(case.count("ask_turns"), 1, "its questions go too");
}

#[test]
fn the_card_of_an_evaluation() {
    let case = Case::new();
    let found = [
        fits("E101-RE", true, "cirkel van Korthagen"),
        fits("E102-RE", false, ""),
        named("E110-PL"),
    ];
    let talk = case.answered("Twee: [E101-RE], [E102-RE]. En [E999-RE].", &found);
    let shown = case.shown(talk);
    assert_eq!(answer(&shown), "Twee: [1], [3]. En.");
    let places = [&shown.sure, &shown.named, &shown.unsure].map(|cards| cards[0].place);
    assert_eq!(places, [1, 2, 3]);

    let lina = evaluation(&shown.sure[0]);
    assert_eq!(lina.student_name, "Lina Post");
    assert_eq!(
        (lina.request, lina.level.as_deref()),
        (Some(101), Some("2"))
    );
    assert_eq!(lina.evidence, ["Retro sprint 3"]);
    assert_eq!(marked(&lina.quote), ["cirkel van Korthagen"]);
    assert_eq!(lina.feedback, "Ga dieper in op wat dit over jou zegt.");
    assert_eq!((lina.is_assessed, &lina.assessor), (true, &None));

    let bram = evaluation(&shown.named[0]);
    assert!(!bram.is_assessed);
    assert_eq!(bram.own_count, (0, 0));
}

/// F14: with the whole conversation at the evidence, in which only the own texts count.
#[test]
fn everything_that_the_user_wrote() {
    let case = Case::new();
    let long = format!(
        "Ga dieper in op wat dit over jou zegt. {}",
        "En meer. ".repeat(60)
    );
    case.sql
        .execute(
            "UPDATE evaluations SET text = ?1 WHERE review_request_id = 101 AND kind = 'assessed'",
            [&long],
        )
        .unwrap();
    let shown = case.shown(case.answered("", &[named("E101-RE")]));
    let lina = evaluation(&shown.named[0]);
    assert!(lina.feedback.ends_with('…'));
    let labels: Vec<&str> = lina.own_texts.iter().map(|text| &*text.label).collect();
    assert_eq!(
        labels,
        [
            "Beoordeling RE · niveau 2",
            "Algemene toelichting bij de evaluatie"
        ]
    );
    assert_eq!(plain_text(&lina.own_texts[0].text).trim(), long.trim());
    assert!(marked(&lina.own_texts[0].text)[0].starts_with("Ga dieper"));
    assert_eq!(
        plain_text(&lina.own_texts[1].text),
        "Een duidelijke stap vooruit."
    );

    let talk = &lina.own_talks[0];
    assert_eq!(talk.name, "Retro sprint 3");
    let said = talk.messages.iter();
    let said: Vec<_> = said
        .map(|said| (&*said.author, said.role, said.is_user))
        .collect();
    assert_eq!(
        said,
        [
            ("Lina Post", "", false),
            ("Marieke Ploeg", "coach", true),
            ("Joost Hendriks", "coach", false),
        ]
    );
    assert_eq!(lina.own_count, (3, 8 + 120 + 4 + 12));
}

/// F15: two remarks about one piece of evidence are one card.
#[test]
fn feedback_as_a_conversation() {
    let case = Case::new();
    let shown = case.shown(case.answered("[F302] en [F303]", &[named("F302"), named("F303")]));
    assert_eq!(shown.named.len(), 1);
    assert_eq!(answer(&shown), "[1] en [1]");
    let card = evidence(&shown.named[0]);
    assert_eq!((card.student, card.evidence), (3, 504));
    assert_eq!(card.found, [302, 303]);
    assert_eq!(card.talk.messages.len(), 3);
}

#[test]
fn notes_students_and_other_evidence() {
    let case = Case::new();
    let found = ["N1", "S4", "B2-502", "B2-999", "F999", "S999", "L1"].map(named);
    let talk = case.answered("", &found);
    let shown = case.shown(talk);
    let content: Vec<_> = shown.named.iter().map(|card| &card.content).collect();
    assert!(matches!(content[0], CardContent::Note(note) if note.text.starts_with("Standup")));
    assert!(matches!(content[1], CardContent::Student(4, line)
        if line.about() == "semester 3 · 11 Lantaarn · coach Joost Hendriks"));
    assert!(evidence(&shown.named[2]).talk.messages.is_empty());
    assert_eq!(content[3], &CardContent::Gone("Dit bewijsstuk"));
    assert_eq!(content[4], &CardContent::Gone("Deze feedback"));
    assert_eq!(content[5], &CardContent::Gone("Deze student"));
    assert_eq!(evaluation(&shown.named[6]).student_name, "Lina Post");

    case.database.set_setting("notes_enabled", "0").unwrap();
    assert_eq!(case.shown(talk).named[0].content, CardContent::NotesOff);
}

/// F11: only the number is kept.
#[test]
fn a_result_that_is_gone() {
    let case = Case::new();
    let talk = case.answered("", &[fits("E101-RE", true, "cirkel van Korthagen")]);
    let sql = "DELETE FROM evaluations WHERE review_request_id = 101";
    case.sql.execute(sql, []).unwrap();
    let content = &case.shown(talk).sure[0].content;
    assert_eq!(content, &CardContent::Gone("Deze evaluatie"));
}

#[test]
fn what_was_found_for_the_next_question() {
    let case = Case::new();
    let numbers = ["E101-RE", "B2-502", "N1", "S4", "E999-RE"].map(String::from);
    let lines = found_lines(&case.database, &TimeZone::UTC, &numbers).unwrap();
    assert_eq!(
        lines,
        [
            "[E101-RE] Lina Post · Reflectie sprint 3 · 2026-11-02",
            "[B2-502] Noor Bakker · Database-ontwerp v2 · 2026-10-20",
            "[N1] 04 Horizon · Notitie · 2026-12-04",
            "[S4] Daan Mol · semester 3 · 11 Lantaarn · coach Joost Hendriks · ",
        ]
    );
}

#[test]
fn names_can_be_hidden() {
    let case = Case::new();
    let asked = "Wat schreef Lina Post?";
    let talk = case
        .database
        .add_question(None, asked, "m", NOON)
        .unwrap()
        .0;
    case.database.hide(true).unwrap();
    let AskedQuestion { question, .. } = case.database.questions(talk).unwrap().remove(0);
    assert!(!question.contains("Lina"), "{question}");
    assert!(
        !case.database.asking_talks().unwrap()[0]
            .title
            .contains("Lina")
    );
    assert_eq!(case.database.real(&question), asked);
}
