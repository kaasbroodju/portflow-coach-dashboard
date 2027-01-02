//! The page with questions about the data. Translated from tests/test_ask_page.py, with its
//! invented data and a fake model.

use domain::{AskingStore, RECOMMENDED_MODEL, Settings};
use ollama_agent::Work;
use serde_json::{Value, json};

use super::ai::{FakeModels, Held, open_ai, with_models};
use super::*;

const DATA: &str = include_str!("../../../local-repository/tests/asking.sql");

/// The database of the questions.
fn with_data(data: &Path) -> Database {
    let database = own_database(data);
    database.run(DATA);
    database
}

fn call(name: &str, values: Value) -> Value {
    let call = json!({"function": {"name": name, "arguments": values}});
    json!({"role": "assistant", "content": "", "tool_calls": [call]})
}

fn say(text: &str) -> Value {
    json!({"role": "assistant", "content": text})
}

fn korthagen() -> [Value; 2] {
    let values = json!({"criterium": "gebaseerd op Korthagen", "vaardigheid": "RE",
                        "beoordelaar": "ik"});
    let text = "Er zijn twee reflecties: [E101-RE] en [E102-RE]. En [E999-RE].";
    [call("beoordeel_teksten", values), say(text)]
}

fn open_page<'a>(
    data: &Path,
    messages: impl Into<Vec<Value>>,
    cx: &'a mut TestAppContext,
) -> (Arc<FakeModels>, Held, &'a mut VisualTestContext) {
    let models = with_models(&[RECOMMENDED_MODEL]);
    *models.messages.lock().unwrap() = messages.into();
    let (held, cx) = open_ai(data, models.clone(), cx);
    click(cx, "Agent");
    (models, held, cx)
}

fn ask(cx: &mut VisualTestContext, question: &str) {
    click(cx, "vraagveld");
    cx.simulate_input(question);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

#[gpui::test]
fn opens_without_ollama_and_keeps_earlier_talks(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    let now = Timestamp::now();
    database.add_question(None, "Oude vraag", "m", now).unwrap();
    let (_, cx) = open_ai(data.path(), Arc::default(), cx);
    click(cx, "Agent");
    all_there(cx, &["AI-overzicht instellen", "gesprek Oude vraag"]);
    click(cx, "gesprek Oude vraag");
    all_there(cx, &["vraag", "gestopt"]);
    click(cx, "AI-overzicht instellen");
    assert!(is_there(cx, "stap 2 nu doen"));
}

#[gpui::test]
fn a_question_with_its_answer(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_data(data.path());
    let (_, _, cx) = open_page(data.path(), korthagen(), cx);
    ask(cx, "Welke zijn gebaseerd op Korthagen?");
    all_there(
        cx,
        &[
            "gesprek Welke zijn gebaseerd op Korthagen?",
            "Zelfevaluaties gelezen: beoordeeld door jou, \"gebaseerd op Korthagen\", RE · 4 van 4 gelezen",
            "antwoord",
            "kaart 1",
            "bereik",
        ],
    );
    // F14: literally and complete.
    assert!(!is_there(cx, "Jij · 28-10-2026"));
    click(cx, "Alles wat jij hierbij schreef");
    all_there(
        cx,
        &["Jij · 28-10-2026", "Joost Hendriks · coach · 29-10-2026"],
    );

    assert!(!is_there(cx, "kaart 2"), "the doubtful one is folded");
    click(cx, "mogelijk");
    assert!(is_there(cx, "kaart 2"));

    click(cx, "Evaluatie openen");
    assert!(is_there(cx, "terug"));
    click(cx, "terug");
    assert!(is_there(cx, "kaart 1"), "the conversation is still there");
}

#[gpui::test]
fn an_answer_goes_to_its_card(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_data(data.path());
    let (_, _, cx) = open_page(data.path(), korthagen(), cx);
    ask(cx, "Korthagen?");
    // "Er zijn twee reflecties: [1] en [2]."
    let answer = cx.debug_bounds("antwoord").unwrap();
    for step in 20..40 {
        let place = answer.origin + point(px(10. * step as f32), px(10.));
        cx.simulate_click(place, Modifiers::none());
    }
    cx.run_until_parked();
    assert!(is_there(cx, "kaart 2"), "it unfolds the doubtful ones");
}

#[gpui::test]
fn evidence_notes_and_students(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_data(data.path());
    let messages = [
        call("zoek_feedback", json!({"zoekwoorden": "test"})),
        call("zoek_notities", json!({"over": "Horizon"})),
        call("zoek_studenten", json!({"squad": "Lantaarn"})),
        say("Zie [F302], [F303], [N1] en [S4]."),
    ];
    let (_, _, cx) = open_page(data.path(), messages, cx);
    ask(cx, "Van alles?");
    all_there(
        cx,
        &["Sem Visser · 11-11-2026", "Jij · 12-11-2026", "kaart 3"],
    );
    assert!(
        !is_there(cx, "kaart 4"),
        "one piece of evidence is one card"
    );
    click(cx, "Bewijsstuk openen");
    assert!(is_there(cx, "zijpaneel"));
    click(cx, "paneel sluiten");
    click(cx, "Student openen");
    click(cx, "terug");
    assert!(is_there(cx, "kaart 3"));
}

#[gpui::test]
fn goes_on_in_a_talk_and_starts_a_new_one(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    let (_, _, cx) = open_page(data.path(), [say("Een"), say("Twee"), say("Drie")], cx);
    ask(cx, "Eerste");
    ask(cx, "Verder");
    let talks = database.asking_talks().unwrap();
    assert_eq!(talks.len(), 1);
    assert_eq!(database.questions(talks[0].id).unwrap().len(), 2);
    click(cx, "+ Nieuw gesprek");
    assert!(!is_there(cx, "vraag"));
    click(cx, "Welke evaluaties wachten nog op mijn beoordeling?");
    assert_eq!(database.asking_talks().unwrap().len(), 2);

    click(cx, "verwijder Eerste");
    assert!(is_there(cx, "confirmation"));
    click(cx, "Annuleren");
    assert_eq!(database.asking_talks().unwrap().len(), 2);
    click(cx, "verwijder Eerste");
    click(cx, "Verwijderen");
    assert!(!is_there(cx, "gesprek Eerste"));
    assert_eq!(database.asking_talks().unwrap().len(), 1);
}

#[gpui::test]
fn says_what_is_wrong_with_a_question(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    let (_, held, cx) = open_page(data.path(), [], cx);
    click(cx, "Vraag");
    assert!(is_there(cx, "problem"));
    ask(cx, &"x".repeat(2001));
    assert!(is_there(cx, "problem"));
    assert!(database.asking_talks().unwrap().is_empty());

    cx.simulate_keystrokes("secondary-a backspace");
    held.hold();
    ask(cx, "Goed");
    assert!(!is_there(cx, "problem"));
    all_there(cx, &["bezig", "Stoppen"]);
    ask(cx, "Nog een");
    assert!(is_there(cx, "problem"), "one at a time");
    click(cx, "Stoppen");
    held.do_it(cx);
    assert!(is_there(cx, "gestopt") && !is_there(cx, "bezig"));
}

/// F7: it waits for the choice, so this needs a thread.
#[gpui::test]
fn asks_first_with_many_texts(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    domain::use_agent(&database, true).unwrap();
    database.run(
        "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 29)
         INSERT INTO evaluations (student_id, skill, kind, date, review_request_id,
                                  review_request_title, text)
         SELECT 1, 'FO', 'self', '2026-11-01', 500 + i, 'FO', 'cirkel van Korthagen' FROM n",
    );
    let models = with_models(&[RECOMMENDED_MODEL]);
    let values = json!({"criterium": "gebaseerd op Korthagen", "vaardigheid": "FO"});
    *models.messages.lock().unwrap() = vec![call("beoordeel_teksten", values), say("Klaar.")];
    let browser = Arc::new(FakeBrowser {
        works: false.into(),
        used: Mutex::default(),
        closed: Mutex::default(),
        reviews: Mutex::default(),
    });
    let portflow = Arc::new(FakePortflow::default());
    let spawn = |work: Work| {
        std::thread::spawn(work);
    };
    let dashboard = Dashboard::with(data.path(), portflow, browser, models, spawn).unwrap();
    let cx = show(dashboard, cx);
    cx.simulate_resize(size(px(1400.), px(6000.)));
    let until = |cx: &mut VisualTestContext, selector| {
        for _ in 0..1000 {
            cx.run_until_parked();
            if is_there(cx, selector) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("no {selector}");
    };
    click(cx, "Agent");
    ask(cx, "FO?");
    until(cx, "waarschuwing");
    click(cx, "minder lezen");
    until(cx, "antwoord");
    assert!(is_there(cx, "kaart 20") && !is_there(cx, "kaart 21"));
    assert!(database.setting("ai_ask_seconds_per_text").is_some());
}

/// Spec 033: in the question and in the answer.
#[gpui::test]
fn hidden_names_stay_hidden(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    let message = call("zoek_studenten", json!({"naam": "Lina"}));
    let (_, _, cx) = open_page(data.path(), [message, say("Lina Post, zie [S1].")], cx);
    click(cx, "gebruikersmenu");
    click(cx, "Namen verbergen");
    ask(cx, "Wie is Student 4?");
    let talk = &database.asking_talks().unwrap()[0];
    assert!(talk.title.starts_with("Wie is ") && !talk.title.contains("Student 4"));
    assert!(is_there(cx, "gesprek Wie is Student 4?"));
}
