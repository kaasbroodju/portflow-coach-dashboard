//! Translated from the parts of tests/test_ask_page.py that need no page.

use super::cards::{marked_part, part_of};
use super::*;

fn step(function: &str, values: &[(&str, &str)]) -> SearchStep {
    let values = values.iter();
    let values = values.map(|(key, value)| ((*key).into(), (*value).into()));
    SearchStep {
        function: function.into(),
        values: values.collect(),
        ..SearchStep::default()
    }
}

#[test]
fn what_was_looked_up() {
    let search = SearchStep {
        total: Some(48),
        ..step(
            "zoek_evaluaties",
            &[("vaardigheid", "RE"), ("beoordelaar", "ik")],
        )
    };
    let text = search.text();
    assert_eq!(
        (text.what, &*text.how),
        ("Evaluaties gezocht", "RE, beoordeeld door jou")
    );
    assert_eq!(text.count, "48 gevonden");

    let read = SearchStep {
        total: Some(12),
        read: Some(5),
        ..step(
            "beoordeel_teksten",
            &[("criterium", "STARR"), ("vanaf", "2026-09-01")],
        )
    };
    let text = read.text();
    assert_eq!(text.how, "\"STARR\", vanaf 2026-09-01");
    assert_eq!(text.count, "5 van 12 gelezen");

    let failed = SearchStep {
        has_failed: true,
        ..step("zoek_alles", &[("nummer", "E1-RE")])
    };
    let text = failed.text();
    assert_eq!((text.what, &*text.how), ("Iets gevraagd dat niet kan", ""));
    assert_eq!(text.count, "niet gelukt");
    assert_eq!(busy_text("zoek_feedback"), "Feedback zoeken");
}

#[test]
fn what_was_not_looked_at() {
    let read = |read, total, without_text| SearchStep {
        read: Some(read),
        total: Some(total),
        without_text,
        ..step("beoordeel_teksten", &[])
    };
    let scope = |steps: &[SearchStep], state| steps::scope(steps, state);
    let (done, stopped) = (QuestionState::Done, QuestionState::Stopped);
    assert_eq!(
        scope(&[read(4, 4, 0)], done),
        ["Alle 4 teksten zijn gelezen."]
    );
    assert_eq!(
        scope(&[read(1, 2, 1)], done),
        [
            "De enige tekst is gelezen.",
            "1 evaluatie heeft geen tekst van de student."
        ]
    );
    let some = ["Gestopt na 20 van 48 teksten; de rest is niet bekeken."];
    assert_eq!(scope(&[read(20, 48, 0), read(20, 48, 0)], stopped), some);
    assert!(scope(&[read(20, 48, 0)], done)[0].starts_with("Gelezen zijn 20 van 48"));
    assert!(scope(&[read(1, 2, 0)], QuestionState::Running).is_empty());
    let evidence = SearchStep {
        not_looked_at: Some("Van 3 van de 6 studenten …".into()),
        ..step("zoek_bewijsstukken", &[])
    };
    assert_eq!(scope(&[evidence], done), ["Van 3 van de 6 studenten …"]);
}

#[test]
fn an_answer_with_links_to_the_cards() {
    let place = |number: &str| match number {
        "E101-RE" => Some(1),
        "N2" => Some(2),
        _ => None,
    };
    let text = |answer| {
        let blocks = shown_answer(answer, place);
        let spans = blocks.iter().flat_map(|block| &block.spans);
        spans.map(|span| &*span.text).collect::<String>()
    };
    assert_eq!(text("Twee: [E101-RE], [N2]."), "Twee: [1], [2].");
    assert_eq!(
        text("Zie [E101-RE, N2] en (N2 en E101-RE)."),
        "Zie [1], [2] en [2] en [1]."
    );
    assert_eq!(text("Ook [E999-RE] is er niet."), "Ook  is er niet.");
    assert_eq!(text("Niets [E999-RE]."), "Niets.");
    assert_eq!(text("(een opmerking) blijft"), "(een opmerking) blijft");
    assert_eq!(
        text("Kijk ![hier](http://voorbeeld.nl/x.png) eens"),
        "Kijk hier eens"
    );

    let blocks = shown_answer("**Kern** N2 https://voorbeeld.nl", place);
    let spans = &blocks[0].spans;
    assert!(spans[0].is_bold);
    let links = spans.iter().filter_map(|span| span.evidence);
    assert_eq!(links.collect::<Vec<_>>(), [2]);
    assert!(spans.iter().all(|span| span.link.is_none()));
}

#[test]
fn a_part_of_a_text() {
    assert_eq!(part_of("kort  en\nbondig", "", 100), "kort en bondig");
    let text = format!(
        "{} Volgens Korthagen {}",
        "a ".repeat(200),
        "b ".repeat(200)
    );
    let part = part_of(&text, "volgens  korthagen", 90);
    assert!(part.starts_with('…') && part.ends_with('…') && part.contains("Volgens Korthagen"));
    assert!(part_of(&text, "staat er niet", 90).starts_with("a a"));
    let found = marked_part(
        "Ik werk volgens de\ncirkel van Korthagen.",
        "Volgens de cirkel",
    );
    assert_eq!(found.as_deref(), Some("volgens de\ncirkel"));
    assert_eq!(marked_part("Een tekst", ""), None);
}

#[test]
fn titles_moments_and_durations() {
    assert_eq!(talk_title("  Welke \n feedback? "), "Welke feedback?");
    let long =
        "Welke reflecties die ik heb nagekeken zijn gebaseerd op Korthagen, en welke feedback?";
    assert_eq!(
        talk_title(long),
        "Welke reflecties die ik heb nagekeken zijn gebaseerd op Korthagen, en…"
    );
    let talk = AskingTalk {
        id: 1,
        title: String::new(),
        used_at: "2026-12-17T09:05:00Z".into(),
    };
    let when = |today: &str| talk.when(today.parse().unwrap(), &TimeZone::UTC);
    assert_eq!(when("2026-12-17"), "09:05");
    assert_eq!(when("2026-12-18"), "17-12-2026");

    let estimates = [20., 61., 2400., 5400., 7200., 9000.].map(estimate);
    let expected = [
        "minder dan een minuut",
        "ongeveer 1 minuut",
        "ongeveer 40 minuten",
        "ongeveer 1,5 uur",
        "ongeveer 2 uur",
        "ongeveer 2,5 uur",
    ];
    assert_eq!(estimates, expected);
}

#[test]
fn what_goes_along_with_the_next_question() {
    let question = |id, state| AskedQuestion {
        proposals: Vec::new(),
        id,
        talk: 1,
        question: String::new(),
        state,
        answer: String::new(),
        problem: String::new(),
        steps: Vec::new(),
        found: Vec::new(),
    };
    let mut questions: Vec<_> = (1..=6)
        .map(|id| question(id, QuestionState::Done))
        .collect();
    questions[4].state = QuestionState::Failed;
    let earlier = AskedQuestion::earlier(&questions, 6);
    let ids: Vec<i64> = earlier.iter().map(|question| question.id).collect();
    assert_eq!(ids, [1, 2, 3, 4]);
    let earlier = AskedQuestion::earlier(&questions, 7);
    assert_eq!(earlier[0].id, 2, "only the last ones");
}
