//! Translated from the themes of feature/agentic (spec 089). Invented data.

use domain::{
    AiStore, AskingStore, FoundResult, LEF, SavedOverview, ShownNames, Theme, ThemeDraft,
    ThemeOutcome, ThemeProposal, ThemeResult, ThemeStore, request_themes,
};
use jiff::Timestamp;
use local_repository::Database;
use rusqlite::Connection;
use tempfile::TempDir;

const NOON: Timestamp = Timestamp::constant(1_797_505_200, 0);
const LATER: Timestamp = Timestamp::constant(1_797_505_900, 0);

fn database() -> (TempDir, Database, Connection) {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("test.sqlite3");
    let database = Database::open(&path).unwrap();
    let sql = Connection::open(&path).unwrap();
    sql.execute_batch(include_str!("asking.sql")).unwrap();
    (folder, database, sql)
}

fn draft(title: &str, skills: &[&str]) -> ThemeDraft {
    ThemeDraft {
        title: title.into(),
        description: "Zoals Lina Post het doet".into(),
        skills: skills.iter().map(|code| (*code).into()).collect(),
        is_active: true,
    }
}

fn result(theme: &Theme, version: &str) -> ThemeResult {
    ThemeResult {
        theme: theme.id,
        skill: "RE".into(),
        outcome: ThemeOutcome::Found,
        quote: "cirkel van Korthagen".into(),
        source: "Zelfevaluatie".into(),
        unreadable: vec!["Bewijsstuk \"Retro\"".into()],
        model: "m".into(),
        theme_version: theme.updated_at.clone(),
        material_version: version.into(),
    }
}

#[test]
fn what_was_found_counts_until_something_changes() {
    let (_folder, database, sql) = database();
    let id = database
        .save_theme(None, &draft("Reflectie", &["RE"]), NOON)
        .unwrap();
    database
        .save_theme(None, &draft("Bronnen", &["OC"]), NOON)
        .unwrap();
    let shown = || request_themes(&database, &LEF, 101).unwrap();
    let before = shown();
    assert_eq!((before.skills.len(), before.unchecked()), (1, 1));

    let skill = &before.skills[0];
    let found = result(&skill.themes[0].theme, &skill.material.version);
    database.save_theme_result(101, &found).unwrap();
    assert_eq!(shown().skills[0].themes[0].result, Some(found));
    assert_eq!(shown().unchecked(), 0);

    let sql = |text: &str| sql.execute_batch(text).unwrap();
    sql("UPDATE evaluations SET text = '<p>Anders</p>' WHERE review_request_id = 101");
    assert_eq!(shown().unchecked(), 1, "the text changed");

    let skill = &shown().skills[0];
    let found = result(&skill.themes[0].theme, &skill.material.version);
    database.save_theme_result(101, &found).unwrap();
    assert_eq!(shown().unchecked(), 0);
    database
        .save_theme(Some(id), &draft("Reflectie", &["RE"]), LATER)
        .unwrap();
    assert_eq!(shown().unchecked(), 1, "the theme changed");

    database.delete_theme(id).unwrap();
    assert!(database.theme_results(101).unwrap().is_empty());
    assert!(shown().skills.is_empty() && shown().has_themes);
}

#[test]
fn a_theme_that_is_off_is_not_checked() {
    let (_folder, database, _) = database();
    let off = ThemeDraft {
        is_active: false,
        ..draft("Reflectie", &["RE"])
    };
    database.save_theme(None, &off, NOON).unwrap();
    assert!(!request_themes(&database, &LEF, 101).unwrap().has_themes);
}

#[test]
fn hidden_names_come_back_when_editing() {
    let (_folder, database, _) = database();
    let id = database
        .save_theme(None, &draft("Reflectie", &["RE"]), NOON)
        .unwrap();
    let window = database.for_window().unwrap();
    window.hide(true).unwrap();
    assert!(!window.themes().unwrap()[0].description.contains("Lina"));
    let written = window.theme_as_written(id).unwrap().unwrap();
    assert!(written.description.contains("Lina Post"));
}

#[test]
fn only_the_user_saves_a_proposal() {
    let (_folder, database, _) = database();
    let old = database
        .save_theme(None, &draft("Oud", &["RE"]), NOON)
        .unwrap();
    let (talk, question) = database.add_question(None, "Thema?", "m", NOON).unwrap();
    let proposal = |title, replaces, is_removal| ThemeProposal {
        draft: draft(title, &["OC"]),
        replaces,
        is_removal,
        is_saved: false,
    };
    let proposals = [
        proposal("Nieuw", None, false),
        proposal("Beter", Some(old), false),
        proposal("Weg", Some(old), true),
    ];
    let found = [FoundResult {
        number: "F302".into(),
        fit: None,
    }];
    database
        .save_progress(question, &[], &found, &proposals)
        .unwrap();
    let titles = || -> Vec<String> {
        let themes = database.themes().unwrap().into_iter();
        themes.map(|theme| theme.title).collect()
    };
    assert_eq!(titles(), ["Oud"], "nothing happens by itself");

    let accept = |place| database.accept_proposal(question, place, &LEF, NOON);
    accept(0).unwrap();
    accept(0).unwrap();
    assert_eq!(titles(), ["Nieuw", "Oud"], "only once");
    accept(1).unwrap();
    assert_eq!(titles(), ["Beter", "Nieuw"]);
    accept(2).unwrap();
    assert_eq!(titles(), ["Nieuw"]);
    assert!(accept(3).is_err());

    let question = database.questions(talk).unwrap().remove(0);
    assert_eq!(question.found, found);
    assert!(question.proposals.iter().all(|proposal| proposal.is_saved));
}

#[test]
fn what_waits_for_the_user() {
    let (_folder, database, _) = database();
    let overview = SavedOverview {
        model: "m".into(),
        service: "lokaal".into(),
        ..SavedOverview::default()
    };
    database.save_overview(111, &overview).unwrap();
    let waiting = database.waiting_requests().unwrap().into_iter();
    let waiting: Vec<_> = waiting.map(|one| (one.id, one.has_overview)).collect();
    assert_eq!(waiting, [(110, false), (111, true)]);
}
