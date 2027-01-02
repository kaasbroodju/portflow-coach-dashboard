//! Translated from tests/test_my_assessments.py. All names are invented.

use jiff::civil::date;

use super::*;
use crate::skills::{Category, LEF};

const USER: &str = "Marieke Ploeg";
const PERIOD: Period = Period {
    start: date(2026, 9, 1),
    end: date(2027, 1, 31),
};

fn row(request: i64, skill: &str, kind: Kind, level: &str) -> Evaluation {
    Evaluation {
        id: 1,
        skill: skill.into(),
        kind,
        level: (!level.is_empty()).then(|| level.into()),
        date: "2026-10-05".into(),
        assessor: (kind == Kind::Assessed).then(|| USER.into()),
        request_id: Some(request),
        request_title: None,
        request_status: Some("scored".into()),
        open_reviewers: Vec::new(),
    }
}

fn asked(request: i64, skill: &str, level: &str) -> Evaluation {
    row(request, skill, Kind::SelfEvaluation, level)
}

fn given(request: i64, skill: &str, level: &str) -> Evaluation {
    row(request, skill, Kind::Assessed, level)
}

fn history(evaluations: Vec<Evaluation>) -> AssessmentHistory {
    AssessmentHistory {
        students: vec![AssessedStudent {
            id: 1,
            portflow_id: Some(11),
            start_date: None,
            evaluations,
        }],
        ..AssessmentHistory::default()
    }
}

fn received(request: i64, status: &str, student: i64) -> SentRequest {
    SentRequest {
        request,
        student_portflow_id: Some(student),
        status: status.into(),
        created_at: "2026-10-01T10:00:00Z".into(),
    }
}

/// "PL 2 1": the skill, the asked and the given level.
fn units(history: &AssessmentHistory, period: Option<Period>) -> (Vec<String>, usize) {
    let (answers, unknown) = history.answers(&LEF, Some(USER), period);
    let texts = answers.iter().map(|unit| {
        let answer = match &unit.answer {
            Answer::Level(level) => level,
            Answer::Denied => "geweigerd",
        };
        let asked = unit.asked.as_deref().unwrap_or("-");
        format!("{} {asked} {answer}", unit.skill.code)
    });
    (texts.collect(), unknown)
}

#[test]
fn what_was_asked_and_given() {
    // Level 0 counts, and an answer without a level is left out.
    let history = history(vec![
        asked(1, "PL", "1"),
        asked(1, "FO", "2"),
        asked(1, "RE", ""),
        given(1, "PL", "1"),
        given(1, "FO", "0"),
        given(1, "RE", ""),
    ]);
    assert_eq!(units(&history, Some(PERIOD)).0, ["PL 1 1", "FO 2 0"]);
}

#[test]
fn only_what_the_user_gave() {
    let colleague = Evaluation {
        assessor: Some("Ander Persoon".into()),
        ..given(1, "PL", "2")
    };
    let mut history = history(vec![asked(1, "PL", "1"), colleague]);
    assert_eq!(units(&history, Some(PERIOD)), (vec![], 0));
    // Asked of the user, and submitted without a level.
    history.received = vec![received(1, "submitted", 11)];
    assert_eq!(units(&history, Some(PERIOD)), (vec![], 0));
}

#[test]
fn open_and_unknown_requests() {
    let mut history = history(vec![asked(1, "PL", "1"), given(1, "PL", "2")]);
    history.received = vec![received(1, "in_progress", 11), received(2, "submitted", 99)];
    assert_eq!(units(&history, Some(PERIOD)), (vec![], 1));
}

#[test]
fn denied_requests() {
    let mut history = history(vec![asked(1, "PL", "2")]);
    history.denials = vec![Denial {
        request: 1,
        student: 1,
        created: "2026-10-02".into(),
        skills: vec!["PL".into(), "FO".into()],
    }];
    let expected = ["PL 2 geweigerd", "FO - geweigerd"];
    assert_eq!(units(&history, Some(PERIOD)).0, expected);
}

#[test]
fn this_semester_or_everything() {
    let before = |start: Option<&str>| {
        let evaluation = Evaluation {
            date: "2026-03-01".into(),
            ..given(1, "PL", "1")
        };
        let mut history = history(vec![evaluation]);
        history.students[0].start_date = start.map(Into::into);
        history
    };
    assert!(units(&before(None), Some(PERIOD)).0.is_empty());
    assert_eq!(units(&before(None), None).0, ["PL - 1"]);
    // The student began earlier.
    let earlier = before(Some("2026-02-01"));
    assert_eq!(units(&earlier, Some(PERIOD)).0, ["PL - 1"]);
}

#[test]
fn a_self_assessment_never_counts() {
    let all = LEF.iter();
    let all = all.flat_map(|skill| [asked(1, skill.code, "2"), given(1, skill.code, "2")]);
    let mut history = history(all.collect());
    history.received = vec![received(1, "submitted", 11)];
    assert_eq!(units(&history, None), (vec![], 0));
}

fn unit(skill: &str, asked: Option<&str>, given: Option<&str>) -> AskedAndGiven {
    let mut skills = LEF.into_iter();
    AskedAndGiven {
        skill: skills.find(|known| known.code == skill).unwrap(),
        asked: asked.map(Into::into),
        answer: given.map_or(Answer::Denied, |level| Answer::Level(level.into())),
    }
}

fn some_answers() -> [AskedAndGiven; 4] {
    [
        unit("PL", Some("2"), Some("1")),
        unit("PL", Some("1"), Some("1")),
        unit("OC", Some("1"), Some("1")),
        unit("OC", None, None),
    ]
}

#[test]
fn the_deviations_from_what_was_asked() {
    let counts = AnswerCounts::new(&LEF, &some_answers());
    let sides = (counts.same, counts.lower, counts.higher);
    assert_eq!((counts.given, counts.denied, sides), (3, 1, (2, 1, 0)));
    assert_eq!(
        counts.text(),
        "3 niveaus gegeven · 2 zoals gevraagd · 1 lager · 1 geweigerd"
    );

    let lower = || unit("PL", Some("2"), Some("1"));
    let higher = unit("KO", Some("1"), Some("3"));
    let mut answers = vec![lower(), higher, lower(), unit("OC", Some("2"), Some("1"))];
    answers.extend((0..6).map(|_| unit("OC", Some("2"), Some("2"))));
    let counts = AnswerCounts::new(&LEF, &answers);
    let shown = counts.deviations.iter().map(|found| {
        let skills = found.skills.iter();
        let skills: Vec<_> = skills.map(|(skill, count)| (skill.code, *count)).collect();
        (&*found.asked, &*found.given, found.count, skills)
    });
    let expected = [
        ("1", "3", 1, vec![("KO", 1)]),
        ("2", "1", 3, vec![("OC", 1), ("PL", 2)]),
    ];
    assert_eq!(shown.collect::<Vec<_>>(), expected);
    assert_eq!(
        counts.text(),
        "10 niveaus gegeven · 6 (60%) zoals gevraagd · 3 (30%) lager · 1 (10%) hoger"
    );
}

#[test]
fn an_answer_is_one_block_per_skill() {
    let chart = sankey(&LEF, &some_answers()[..3]).unwrap();
    let given = chart.nodes.iter().filter(|node| node.label == "gegeven 1");
    let given: Vec<_> = given.map(|node| (node.count, node.category)).collect();
    let expected = [(1, Some(Category::Product)), (2, Some(Category::Social))];
    assert_eq!(given, expected);
    let texts: Vec<&str> = chart.ribbons.iter().map(|ribbon| &*ribbon.text).collect();
    assert!(texts.contains(&"PL · gevraagd 2 · gegeven 1: 1"));
}

#[test]
fn the_blocks_are_in_the_chart() {
    let chart = sankey(&LEF, &some_answers()).unwrap();
    let all = chart.nodes.iter().find(|node| node.category.is_none());
    assert_eq!(all.unwrap().count, 3, "without the denied one");
    for node in &chart.nodes {
        assert!((0. ..=chart.height).contains(&node.y), "{node:?}");
    }
    assert_eq!(sankey(&LEF, &[]), None);
    let unasked = [unit("OC", None, Some("1")), unit("OC", Some("1"), None)];
    assert_eq!(sankey(&LEF, &unasked), None);
}

#[test]
fn a_point_on_a_ribbon() {
    let ribbon = Ribbon {
        from: (0., 0.),
        to: (100., 40.),
        height: 10.,
        category: Category::Product,
        text: String::new(),
    };
    for (x, y) in [(0., 1.), (50., 25.), (100., 49.)] {
        assert!(ribbon.contains(x, y), "{x} {y}");
    }
    for (x, y) in [(0., 11.), (50., 5.), (100., 39.), (-1., 5.), (101., 45.)] {
        assert!(!ribbon.contains(x, y), "{x} {y}");
    }
}
