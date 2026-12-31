//! Translated from tests/test_ai_advice.py, test_ai_log.py and test_earlier_evaluations.py, as far
//! as they are about what is stored. All names are invented.

use domain::{
    AiStore, LogLine, LogTopic, PREVIOUS_INSTRUCTION, SavedOverview, SavedSkill, SavedText,
    SentCounts, Settings, Turn, instruction, standard_instruction,
};
use local_repository::Database;
use rusqlite::Connection;
use tempfile::TempDir;

fn database() -> (Database, Connection, TempDir) {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("test.sqlite3");
    let database = Database::open(&path).unwrap();
    (database, Connection::open(path).unwrap(), folder)
}

fn overview(text: &str) -> SavedOverview {
    SavedOverview {
        model: "gemma4:e4b".into(),
        service: "lokaal".into(),
        created_at: "2026-10-09T12:05:00Z".into(),
        seconds: Some(72),
        skills: vec![SavedSkill {
            code: "PL".into(),
            name: "Plannen".into(),
            text: SavedText::Overview(text.into()),
        }],
        counts: SentCounts {
            skills: 1,
            names_only: vec!["demo.mp4".into()],
            images_dropped: 3,
            shortened: 2,
            ..SentCounts::default()
        },
        prompt: Some("Student plant.".into()),
        turns: Vec::new(),
        names: vec![("Lotte Bakker".into(), "Student".into())],
    }
}

#[test]
fn the_last_overview_stays_with_its_questions() {
    let (database, _sql, _folder) = database();
    assert_eq!(database.overview(70).unwrap(), None);
    let mut first = overview("Student \"plant\".");
    database.save_overview(70, &first).unwrap();
    assert_eq!(database.overview(70).unwrap().as_ref(), Some(&first));

    let turn = |question: &str| Turn {
        question: question.into(),
        sent: "En Student?".into(),
        answer: "Ja.".into(),
        date: "9-10-2026 14:05".into(),
        seconds: Some(5),
    };
    first.turns = vec![turn("En Lotte?"), turn("Echt \"waar\"?")];
    for turn in &first.turns {
        database.add_turn(70, turn).unwrap();
    }
    assert_eq!(database.overview(70).unwrap().as_ref(), Some(&first));

    let second = overview("Anders.");
    database.save_overview(70, &second).unwrap();
    assert_eq!(database.overview(70).unwrap(), Some(second));
}

/// Spec 067, F6.
#[test]
fn an_advice_of_the_python_app_stays_as_it_was() {
    let (database, sql, _folder) = database();
    sql.execute_batch(
        r#"INSERT INTO ai_advice (review_request_id, model, created_at, advice, counts, judgment)
           VALUES (70, 'm', '2026-11-20T10:00:00+00:00',
                   '[{"code": "PL", "name": "Plannen", "level": 2, "reasoning": "Plant.",
                      "missing": "Meer.", "difference": "Gelijk."}]',
                   '{}', '{"PL": {"level": 1, "text": "Plant."}}')"#,
    )
    .unwrap();
    let advice = database.overview(70).unwrap().unwrap();
    assert_eq!(advice.prompt, None);
    let expected = SavedText::Advice {
        level: "2".into(),
        reasoning: "Plant.".into(),
        missing: "Meer.".into(),
        difference: "Gelijk.".into(),
        own_level: Some("1".into()),
    };
    assert_eq!(advice.skills[0].text, expected);
}

#[test]
fn everything_about_the_student_of_a_request() {
    let (database, sql, _folder) = database();
    sql.execute_batch(
        "INSERT INTO students (id, name) VALUES (1, 'Lotte Bakker'), (2, 'Daan Visser');
         INSERT INTO staff (name, is_coach) VALUES ('Noor Smit', 1);
         INSERT INTO evaluations (student_id, skill, kind, level, date, review_request_id,
             open_reviewers, text)
         VALUES (1, 'PL', 'self', '2', '2026-10-09', 70, '[\"Eva Mol\"]', 'nu'),
                (1, 'PL', 'self', '1', '2026-09-09', 60, NULL, 'toen'),
                (2, 'PL', 'self', '1', '2026-09-09', 80, 'kapot', 'van Daan');
         INSERT INTO request_notes VALUES (60, 1, 101, 'Zie retro');
         INSERT INTO evidence_items (student_id, evidence_id, name) VALUES (1, 501, 'Retro');
         INSERT INTO evidence_comments (comment_id, student_id, evidence_id, kind, author_name)
         VALUES (5, 2, 600, 'comment', 'Bas Los');
         INSERT INTO feedback_invitations (invitation_id, request_id, portfolio_id, student_name,
             invitees)
         VALUES (1, 1, 1, 'Fem Ver', '[{\"id\": 1, \"name\": \"Gijs Nap\"}]');",
    )
    .unwrap();
    database
        .set_setting("portflow_user_name", "Kees de Wit")
        .unwrap();
    assert_eq!(database.ai_request(71).unwrap(), None);
    let found = database.ai_request(70).unwrap().unwrap();
    assert_eq!((found.id, found.student), (70, 1));
    let mut texts: Vec<_> = found
        .texts
        .evaluations
        .iter()
        .map(|one| &*one.text)
        .collect();
    texts.sort_unstable();
    assert_eq!(texts, ["nu", "toen"]);
    assert_eq!(found.texts.notes[&60], "Zie retro");
    assert_eq!(found.evidence.items[0].name, "Retro");
    assert_eq!(found.people.user.as_deref(), Some("Kees de Wit"));
    assert_eq!(found.people.students, ["Lotte Bakker", "Daan Visser"]);
    let others = ["Bas Los", "Eva Mol", "Fem Ver", "Gijs Nap"];
    assert_eq!(found.people.others, others);
}

fn line(text: &str, repeats: bool) -> LogLine {
    LogLine {
        topic: LogTopic::Ollama,
        is_ok: true,
        text: text.into(),
        detail: String::new(),
        repeats,
    }
}

#[test]
fn the_log_keeps_the_last_lines_and_counts_the_same_check() {
    let (database, _sql, _folder) = database();
    for _ in 0..3 {
        database.log(&line("draait", true)).unwrap();
    }
    let lines = database.log_lines().unwrap();
    assert_eq!((lines.len(), lines[0].times), (1, 3));
    for number in 0..501 {
        database
            .log(&line(&format!("regel {number}"), false))
            .unwrap();
    }
    database.log(&line(&"x\n".repeat(400), false)).unwrap();
    let lines = database.log_lines().unwrap();
    assert_eq!(lines.len(), 500);
    assert_eq!(lines[0].text.chars().count(), 300);
    assert_eq!((&*lines[1].text, &*lines[1].topic), ("regel 500", "Ollama"));
    database.clear_log().unwrap();
    assert!(database.log_lines().unwrap().is_empty());
}

/// Opens again as after an update, with this own instruction.
fn after_update(own: &str) -> (String, Option<String>) {
    let (first, sql, folder) = database();
    drop(first);
    sql.execute_batch("DELETE FROM settings WHERE key LIKE 'ai_prompt%'")
        .unwrap();
    sql.execute("INSERT INTO settings VALUES ('ai_prompt', ?1)", [own])
        .unwrap();
    let path = folder.path().join("test.sqlite3");
    let open = || Database::open(&path).unwrap();
    let after = |database: Database| {
        let previous = database.setting(PREVIOUS_INSTRUCTION);
        (instruction(&database), previous)
    };
    let changed = after(open());
    // Once: who puts the old text back keeps it.
    let put_back = "UPDATE settings SET value = ?1 WHERE key = 'ai_prompt'";
    sql.execute(put_back, [own]).unwrap();
    assert_eq!(after(open()).0, own.trim());
    changed
}

#[test]
fn an_update_changes_an_instruction_that_was_the_standard_one() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../common/domain/src/ai/instructions/"
    );
    let old = |name: &str| std::fs::read_to_string(format!("{folder}{name}.md")).unwrap();
    let with_rules = |text: String| format!("{text}\n\nStijlregels:\n- kort");

    let own = with_rules(old("standard-040"));
    let expected = (standard_instruction().to_string(), Some(own.clone()));
    assert_eq!(after_update(&own), expected);

    let own = with_rules(old("standard-067"));
    let expected = (with_rules(standard_instruction().into()), Some(own.clone()));
    assert_eq!(after_update(&own), expected);

    let own = "Mijn eigen opdracht.";
    assert_eq!(after_update(own), (own.into(), None));
}
