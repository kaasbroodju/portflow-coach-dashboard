//! Translated from tests/test_portflow_send.py and the class SummaryTest in
//! tests/test_naar_portflow.py. All data is invented.

use super::*;
use crate::LEF;

fn text(id: &str) -> LevelId {
    LevelId::Text(id.into())
}

/// PL and BD, with nothing filled in yet. Only BD has the start level.
fn review() -> OwnReview {
    let numbers = |most: u8| (1..=most).map(|level| (text(&level.to_string()), level.to_string()));
    let start = (text("s"), "Startniveau".to_string());
    let criterion = |id, name: &str, levels| Criterion {
        id,
        name: name.into(),
        is_excluded: false,
        levels,
    };
    OwnReview {
        id: 900,
        comment: String::new(),
        criteria: vec![
            criterion(31, "Plannen", numbers(5).collect()),
            criterion(
                32,
                "Boodschap Delen",
                [start].into_iter().chain(numbers(4)).collect(),
            ),
        ],
        evaluations: vec![own(41, 31, None, ""), own(42, 32, None, "")],
        sub_evaluations: vec![own(51, 99, Some("2"), "<p>Deeltaak</p>")],
    }
}

fn own(id: i64, criterion: i64, level: Option<&str>, comment: &str) -> CriterionEvaluation {
    CriterionEvaluation {
        id: Some(id),
        criterion: Some(criterion),
        level: level.map(text),
        comment: comment.into(),
    }
}

fn draft(general: &str, skills: &[(&str, Option<u8>, &str)]) -> Draft {
    let skills = skills.iter().map(|(code, level, text)| {
        let part = DraftSkill {
            level: *level,
            text: (*text).into(),
        };
        ((*code).into(), part)
    });
    Draft {
        general: general.into(),
        skills: skills.collect(),
    }
}

#[test]
fn text_becomes_paragraphs() {
    assert_eq!(
        to_html("Goed <werk> & zo\nTweede regel"),
        "<p>Goed &lt;werk&gt; &amp; zo</p><p>Tweede regel</p>"
    );
    assert_eq!(to_html("Een\r\n\r\nTwee "), "<p>Een</p><p></p><p>Twee</p>");
    assert_eq!(to_html("  "), "");
}

#[test]
fn levels_are_found_by_their_label() {
    let review = review();
    let [plannen, boodschap] = &review.criteria[..] else {
        panic!()
    };
    assert_eq!(plannen.level(2), Some(text("2")));
    assert_eq!(plannen.level(0), None, "without a start level");
    assert_eq!(boodschap.level(0), Some(text("s")));
    assert_eq!(boodschap.label(&text("s")), "0");
    assert_eq!(boodschap.label(&LevelId::Number(3)), "3");
}

#[test]
fn only_what_was_filled_in_goes_to_portflow() {
    let mut old = review();
    old.comment = "<p>Al geschreven</p>".into();
    old.evaluations[0].comment = "<p>Oude tekst</p>".into();
    let filled_in = [("PL", Some(2), "Plant goed"), ("BD", None, " ")];
    let plan = old.plan(&LEF, &draft("Algemeen", &filled_in));
    let fields = plan.contents.iter().map(|new| (new.field, new.is_conflict));
    let expected = [(Field::General, true), (Field::Skill("PL"), true)];
    assert_eq!(fields.collect::<Vec<_>>(), expected);
    assert!(plan.remarks.is_empty());
}

#[test]
fn what_portflow_does_not_have_gives_a_remark() {
    let filled_in = [("KO", Some(1), "x"), ("PL", Some(0), "y")];
    let plan = review().plan(&LEF, &draft("", &filled_in));
    assert!(plan.contents.is_empty());
    assert_eq!(
        plan.remarks,
        [
            "KO staat niet in dit verzoek in Portflow; niet verstuurd.",
            "Niveau 0 bestaat in Portflow niet bij PL; PL is niet verstuurd."
        ]
    );
}

#[test]
fn everything_else_goes_back_unchanged() {
    let mut old = review();
    old.comment = "<p>Blijft</p>".into();
    old.evaluations[1] = own(42, 32, Some("s"), "<p>BD blijft</p>");
    let plan = old.plan(&LEF, &draft("", &[("PL", Some(3), "Nieuw")]));
    let mut expected = old.clone();
    expected.evaluations[0] = own(41, 31, Some("3"), "<p>Nieuw</p>");
    assert_eq!(old.filled_in(&plan.contents), expected);
}

/// The user decides here, so what is empty here becomes empty there.
#[test]
fn what_is_empty_here_replaces_what_is_there() {
    let mut old = review();
    old.evaluations[0].comment = "<p>Tekst</p>".into();
    old.evaluations[1] = own(42, 32, Some("1"), "<p>Al iets</p>");
    let filled_in = [("PL", Some(1), ""), ("BD", None, "Zonder niveau")];
    let plan = old.plan(&LEF, &draft("", &filled_in));
    let new = old.filled_in(&plan.contents);
    assert_eq!(new.evaluations[0], own(41, 31, Some("1"), ""));
    assert_eq!(
        new.evaluations[1],
        own(42, 32, None, "<p>Zonder niveau</p>")
    );
    assert_eq!(old.filled_in(&[]), old, "only what the user overwrites");
}

fn asked(code: &str, claimed: u8) -> AskedSkill {
    AskedSkill {
        skill: *LEF.iter().find(|skill| skill.code == code).unwrap(),
        claimed: Some(claimed),
        date: None,
        text: Vec::new(),
        assessed: Vec::new(),
    }
}

#[test]
fn the_summary_warns_and_shows_what_is_there() {
    let mut old = review();
    old.evaluations[1] = own(42, 32, Some("s"), "<p>Al iets</p>");
    let asked = [asked("PL", 2), asked("BD", 1)];
    let summary = old.summary(&LEF, &asked, &draft("", &[("BD", Some(1), "Deelt goed")]));
    let [pl, bd] = &summary.rows[..] else {
        panic!()
    };
    assert_eq!((pl.claimed, pl.level, pl.has_text), (Some(2), None, false));
    assert!(!pl.is_conflict);
    assert_eq!(
        (bd.claimed, bd.level, bd.has_text),
        (Some(1), Some(1), true)
    );
    let there = InPortflow {
        level: Some("0".into()),
        has_text: true,
    };
    assert_eq!((bd.there.as_ref(), bd.is_conflict), (Some(&there), true));
    assert_eq!(
        summary.missing(),
        [
            "Bij 1 vaardigheid ontbreekt een niveau.",
            "Bij 1 vaardigheid ontbreekt een toelichting."
        ]
    );
    assert!(summary.can_send && summary.has_conflicts());

    // The general comment may be missing.
    let all = [("PL", Some(2), "a"), ("BD", Some(1), "b")];
    let summary = review().summary(&LEF, &asked, &draft("", &all));
    assert!(summary.missing().is_empty() && !summary.has_general);

    let summary = review().summary(&LEF, &asked, &Draft::default());
    assert_eq!(
        summary.missing()[0],
        "Bij 2 vaardigheden ontbreekt een niveau."
    );
    assert!(!summary.can_send);
    let summary = old.summary(&LEF, &asked, &draft("", &[("BD", None, "Zonder niveau")]));
    assert!(summary.can_send);
    // It may be on purpose, but also a mistake.
    assert_eq!(
        summary.missing()[0],
        "Bij 2 vaardigheden ontbreekt een niveau."
    );
    assert_eq!(
        summary.remarks,
        ["Bij BD staat in Portflow niveau 0, en hier niet. Met Overschrijven verdwijnt dat."]
    );
}
