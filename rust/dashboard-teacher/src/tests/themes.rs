//! The themes of the user and working ahead (specs 089 and 090). Invented data, a fake model.

use domain::{
    AiStore, AskingStore, INDEX_MODEL, LEF, RECOMMENDED_MODEL, SavedOverview, ShownNames,
    ThemeDraft, ThemeOutcome, ThemeStore, request_themes,
};
use serde_json::json;

use super::ai::{open_ai, with_models};
use super::*;

const DATA: &str = include_str!("../../../local-repository/tests/asking.sql");

fn with_data(data: &Path) -> Database {
    let database = own_database(data);
    database.run(DATA);
    database
}

fn add_theme(database: &Database, title: &str, skill: &str) -> i64 {
    let draft = ThemeDraft {
        title: title.into(),
        description: "Ik wil een reflectiemethode zien".into(),
        skills: vec![skill.into()],
        is_active: true,
    };
    database.save_theme(None, &draft, Timestamp::now()).unwrap()
}

fn write_in(cx: &mut VisualTestContext, field: &'static str, text: &str) {
    click(cx, field);
    cx.simulate_input(text);
    cx.run_until_parked();
}

fn open_themes(cx: &mut VisualTestContext) {
    click(cx, "Instellingen");
    click(cx, "sectie Thema's");
}

#[gpui::test]
fn the_user_makes_changes_and_removes_a_theme(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    let (_, cx) = open_ai(data.path(), with_models(&[RECOMMENDED_MODEL]), cx);
    open_themes(cx);
    click(cx, "+ Thema toevoegen");
    click(cx, "Thema opslaan");
    assert!(is_there(cx, "problem"), "a title is needed");
    write_in(cx, "bijvoorbeeld APA of IEEE", "Bronnen");
    write_in(
        cx,
        "bijvoorbeeld: bronvermelding in de tekst én een bronnenlijst, geen losse links",
        "Bronnen in de tekst",
    );
    click(cx, "OC");
    click(cx, "JKO");
    click(cx, "Thema opslaan");
    let theme = database.themes().unwrap().remove(0);
    assert_eq!((&*theme.title, theme.is_active), ("Bronnen", true));
    assert_eq!(theme.skills, ["OC", "JKO"]);

    click(cx, "Bewerken Bronnen");
    click(cx, "OC");
    click(cx, "Toetsen bij evaluaties");
    click(cx, "Thema opslaan");
    let theme = database.themes().unwrap().remove(0);
    assert_eq!((theme.skills, theme.is_active), (vec!["JKO".into()], false));

    click(cx, "Verwijderen Bronnen");
    assert_eq!(database.themes().unwrap().len(), 1, "first the question");
    click(cx, "Verwijderen");
    assert!(database.themes().unwrap().is_empty());
}

fn open_evaluation(cx: &mut VisualTestContext) {
    click(cx, "Evaluaties");
    click(cx, "verzoek PL Bram");
    click(cx, "tab Thema's");
}

#[gpui::test]
fn shows_what_is_missing_first(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    add_theme(&database, "Reflectiemethode", "PL");
    let (held, cx) = open_ai(data.path(), with_models(&[RECOMMENDED_MODEL]), cx);
    open_evaluation(cx);
    all_there(cx, &["Nog niet getoetst: Reflectiemethode", "Toetsen"]);
    held.hold();
    click(cx, "Toetsen");
    all_there(cx, &["toetsen bezig", "Stoppen"]);
    held.do_it(cx);
    all_there(cx, &["Niet gevonden: Reflectiemethode", "Opnieuw toetsen"]);

    let text = "<p>Ik volgde de cirkel van Korthagen.</p>";
    let sql = format!("UPDATE evaluations SET text = '{text}' WHERE review_request_id = 110");
    database.run(&sql);
    click(cx, "tab Uitleg");
    click(cx, "tab Thema's");
    click(cx, "Toetsen");
    assert!(!is_there(cx, "Niet gevonden: Reflectiemethode"));
    assert!(!is_there(cx, "Gevonden: Reflectiemethode"), "folded");
    click(cx, "Gevonden · 1");
    assert!(is_there(cx, "Gevonden: Reflectiemethode"));
}

#[gpui::test]
fn what_cannot_be_read_is_not_missing(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    add_theme(&database, "Reflectiemethode", "PL");
    let text = "<p>Zie <span data-type=\"mention\" data-mention-type=\"evidence\" \
                data-id=\"777\" data-label=\"Bord\">@Bord</span></p>";
    let sql = format!("UPDATE evaluations SET text = '{text}' WHERE review_request_id = 110");
    database.run(&sql);
    let (_, cx) = open_ai(data.path(), with_models(&[RECOMMENDED_MODEL]), cx);
    open_evaluation(cx);
    click(cx, "Toetsen");
    assert!(is_there(cx, "Niet te zeggen: Reflectiemethode"));
}

#[gpui::test]
fn without_themes_it_goes_to_the_settings(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_data(data.path());
    let (_, cx) = open_ai(data.path(), with_models(&[RECOMMENDED_MODEL]), cx);
    open_evaluation(cx);
    click(cx, "Thema's opstellen");
    assert!(is_there(cx, "+ Thema toevoegen"));
}

#[gpui::test]
fn a_proposal_is_saved_after_a_click(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    let values = json!({"titel": "Bronnen", "beschrijving": "In de tekst", "vaardigheden": "OC"});
    let call = json!({"function": {"name": "stel_thema_voor", "arguments": values}});
    let models = with_models(&[RECOMMENDED_MODEL]);
    *models.messages.lock().unwrap() = vec![
        json!({"role": "assistant", "content": "", "tool_calls": [call]}),
        json!({"role": "assistant", "content": "Ik stel een thema voor."}),
    ];
    let (_, cx) = open_ai(data.path(), models, cx);
    click(cx, "Vragen");
    click(cx, "vraagveld");
    cx.simulate_input("Stel een thema voor");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(is_there(cx, "voorstel 1"));
    assert!(database.themes().unwrap().is_empty(), "nothing by itself");
    click(cx, "Opslaan");
    assert_eq!(database.themes().unwrap()[0].title, "Bronnen");
    assert!(!is_there(cx, "Opslaan"));
    click(cx, "Naar Thema's");
    assert!(is_there(cx, "thema Bronnen"));
    assert_eq!(database.asking_talks().unwrap().len(), 1);
}

fn work_ahead(cx: &mut VisualTestContext) {
    click(cx, "Instellingen");
    click(cx, "sectie Vooruit werken");
    click(cx, "nu vooruit werken");
}

#[gpui::test]
fn works_ahead(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    add_theme(&database, "Reflectiemethode", "PL");
    let models = with_models(&[RECOMMENDED_MODEL, INDEX_MODEL]);
    let (_, cx) = open_ai(data.path(), models.clone(), cx);
    work_ahead(cx);
    all_there(
        cx,
        &[
            "Zoekindex bijwerken",
            "AI-overzicht: PL Bram",
            "AI-overzicht: SW Eva",
            "Thema's: PL Bram",
        ],
    );
    assert!(!is_there(cx, "Thema's: SW Eva"), "no theme for it");
    let first = AiStore::overview(&database, 110).unwrap().unwrap();
    let found = request_themes(&database, &LEF, 110).unwrap();
    let mut missing = found.skills[0].with(ThemeOutcome::Missing);
    assert!(missing.next().is_some());

    // Again: what is ready stays (F4).
    click(cx, "nu vooruit werken");
    assert!(!is_there(cx, "AI-overzicht: PL Bram"));
    assert!(!is_there(cx, "Thema's: PL Bram"));
    assert_eq!(AiStore::overview(&database, 110).unwrap(), Some(first));
}

#[gpui::test]
fn an_error_does_not_stop_the_rest(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    add_theme(&database, "Reflectiemethode", "PL");
    // Without the model of the index, and no usable overview.
    let models = with_models(&[RECOMMENDED_MODEL]);
    models.answer.lock().unwrap().clear();
    let (_, cx) = open_ai(data.path(), models, cx);
    work_ahead(cx);
    let all = [
        "AI-overzicht: PL Bram",
        "AI-overzicht: SW Eva",
        "Thema's: PL Bram",
    ];
    all_there(cx, &all);
    assert!(AiStore::overview(&database, 110).unwrap().is_none());
    let lines = database.log_lines().unwrap();
    assert!(
        lines
            .iter()
            .any(|line| line.text == "Klaar: 1 van 4 gelukt")
    );
}

#[gpui::test]
fn stopping_keeps_what_is_ready(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    let models = with_models(&[RECOMMENDED_MODEL, INDEX_MODEL]);
    let (held, cx) = open_ai(data.path(), models, cx);
    held.hold();
    work_ahead(cx);
    assert!(is_there(cx, "vooruit werken bezig"));
    click(cx, "Stoppen");
    held.do_it(cx);
    assert!(!is_there(cx, "vooruit werken bezig"));
    assert!(AiStore::overview(&database, 110).unwrap().is_none());
    click(cx, "nu vooruit werken");
    assert!(AiStore::overview(&database, 110).unwrap().is_some());
}

/// The example of F4: 3 requests of which 1 has an overview.
#[gpui::test]
fn after_stopping_halfway_only_the_rest_is_made(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    database.run(
        "INSERT INTO received_requests (review_request_id, title, student_name, status, created_at)
           SELECT 112, 'KPM Eva', student_name, status, created_at
           FROM received_requests WHERE review_request_id = 111;
         INSERT INTO evaluations (student_id, skill, kind, date, review_request_id,
                                  review_request_title, review_request_status, text)
           SELECT student_id, 'KPM', kind, date, 112, 'KPM Eva', review_request_status, text
           FROM evaluations WHERE review_request_id = 111",
    );
    let ready = SavedOverview {
        model: "al klaar".into(),
        service: "lokaal".into(),
        ..SavedOverview::default()
    };
    database.save_overview(110, &ready).unwrap();
    let models = with_models(&[RECOMMENDED_MODEL, INDEX_MODEL]);
    *models.stops_at.lock().unwrap() = Some(2);
    let (_, cx) = open_ai(data.path(), models, cx);
    let made = |database: &Database| {
        let overviews = [111, 112].map(|id| AiStore::overview(database, id).unwrap());
        overviews.into_iter().flatten().collect::<Vec<_>>()
    };
    work_ahead(cx);
    let first = made(&database);
    assert_eq!(first.len(), 1, "stopped at the second");
    click(cx, "nu vooruit werken");
    let both = made(&database);
    assert_eq!(both.len(), 2);
    assert!(both.contains(&first[0]), "not made again");
    let ready = AiStore::overview(&database, 110).unwrap().unwrap();
    assert_eq!(ready.model, "al klaar");
}

#[gpui::test]
fn hidden_names_stay_hidden(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_data(data.path());
    database
        .run("UPDATE received_requests SET title = 'PL - Bram Kok' WHERE review_request_id = 110");
    let (_, cx) = open_ai(data.path(), with_models(&[RECOMMENDED_MODEL]), cx);
    work_ahead(cx);
    assert!(is_there(cx, "AI-overzicht: PL - Bram Kok"));
    click(cx, "gebruikersmenu");
    click(cx, "Namen verbergen");
    assert!(!is_there(cx, "AI-overzicht: PL - Bram Kok"));
    assert!(!database.are_hidden(), "only in the window");
}
