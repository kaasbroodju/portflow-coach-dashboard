use super::*;
use crate::{Evaluation, Evidence, LEF, StoredTexts, StudentEvidence};

fn draft(title: &str, description: &str, skills: &[&str]) -> ThemeDraft {
    ThemeDraft {
        title: title.into(),
        description: description.into(),
        skills: skills.iter().map(|code| (*code).into()).collect(),
        is_active: true,
    }
}

#[test]
fn a_theme_needs_everything() {
    let checked = |title, description, skills| draft(title, description, skills).checked(&LEF);
    assert!(checked(" ", "x", &["OC"]).unwrap_err().contains("titel"));
    assert!(checked("x", "", &["OC"]).unwrap_err().contains("Beschrijf"));
    assert!(
        checked("x", "x", &["XX"])
            .unwrap_err()
            .contains("vaardigheid")
    );
    let saved = checked(" APA ", "Bronnen", &["JKO", "OC", "XX"]).unwrap();
    assert_eq!(saved, draft("APA", "Bronnen", &["OC", "JKO"]));
}

#[test]
fn outcomes_as_they_are_stored() {
    use ThemeOutcome::{Found, Missing, Unknown};
    for outcome in [Found, Missing, Unknown] {
        assert_eq!(ThemeOutcome::of(outcome.key()), outcome);
    }
}

#[test]
fn a_long_text_in_parts() {
    assert_eq!(text_parts("kort", 10), ["kort"]);
    assert_eq!(text_parts("", 10), [""; 0]);
    let text = "abcdefghijklmnopqrstuvwxyz";
    assert_eq!(
        text_parts(text, 10),
        ["abcdefghij", "jklmnopqrs", "stuvwxyz"]
    );
}

#[test]
fn a_quote_is_literal_or_it_does_not_count() {
    let text = "Eerst keek ik\nterug op mijn Handelen.";
    assert!(is_literal("keek ik terug op mijn handelen", text));
    assert!(!is_literal("Korthagen", text));
    assert!(!is_literal(" ", text));
}

fn request(text: &str, evidence: &[(i64, &str)]) -> AiRequest {
    let evaluation = |id, request, skill: &str, kind, date: &str, text: &str| WrittenEvaluation {
        evaluation: Evaluation {
            id,
            skill: skill.into(),
            kind,
            level: None,
            date: date.into(),
            assessor: None,
            request_id: Some(request),
            request_title: None,
            request_status: None,
            open_reviewers: Vec::new(),
        },
        text: text.into(),
    };
    let own = Kind::SelfEvaluation;
    let items = evidence.iter().map(|(id, updated_at)| Evidence {
        id: *id,
        updated_at: (*updated_at).into(),
        ..Evidence::default()
    });
    AiRequest {
        id: 5,
        student: 1,
        texts: StoredTexts {
            evaluations: vec![
                evaluation(1, 5, "RE", own, "2026-11-01", "<p>Oud</p>"),
                evaluation(2, 5, "RE", own, "2026-11-02", text),
                evaluation(3, 5, "OC", own, "2026-11-02", "<p>Bronnen</p>"),
                evaluation(4, 5, "PL", Kind::Assessed, "2026-11-02", "<p>Goed</p>"),
                evaluation(5, 6, "SW", own, "2026-11-02", "<p>Anders</p>"),
            ],
            ..StoredTexts::default()
        },
        evidence: StudentEvidence {
            items: items.collect(),
            ..StudentEvidence::default()
        },
        ..AiRequest::default()
    }
}

const TEXT: &str = "<p>Zie <span data-type=\"mention\" data-mention-type=\"evidence\" data-id=\"501\" \
                    data-label=\"Retro\">@Retro</span></p>";

#[test]
fn reads_what_was_handed_in() {
    let material = ThemeMaterial::of_request(&request(TEXT, &[]), &LEF);
    let codes: Vec<&str> = material.iter().map(|one| one.skill.code).collect();
    assert_eq!(codes, ["OC", "RE"]);
    assert!(material[1].text.starts_with("Zie"), "the last one");
    assert_eq!(material[1].evidence[0].0, 501);
}

#[test]
fn notices_that_something_changed() {
    let of = |text, evidence: &[(i64, &str)]| {
        ThemeMaterial::of_request(&request(text, evidence), &LEF).remove(1)
    };
    let before = of(TEXT, &[(501, "2026-11-01")]);
    assert!(before.is_same(&before.version));
    assert!(!before.is_same(&of(TEXT, &[(501, "2026-11-05")]).version));
    assert!(!before.is_same(&of("<p>Nieuw</p>", &[]).version));
    // The list of evidence was fetched later.
    assert!(before.is_same(&of(TEXT, &[]).version));
}
