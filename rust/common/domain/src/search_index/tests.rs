//! What needs no database; the rest is tested in `local-repository` and in the dashboard.

use jiff::civil::date;

use super::*;
use crate::{Evaluation, Evidence, LEF};

const ME: &str = "Marieke Ploeg";

fn written(
    id: i64,
    request: i64,
    skill: &str,
    day: &str,
    assessor: Option<&str>,
) -> WrittenEvaluation {
    let kind = match assessor {
        Some(_) => Kind::Assessed,
        None => Kind::SelfEvaluation,
    };
    WrittenEvaluation {
        evaluation: Evaluation {
            id,
            skill: skill.into(),
            kind,
            level: None,
            date: day.into(),
            assessor: assessor.map(Into::into),
            request_id: Some(request),
            request_title: Some("Mijn verzoek".into()),
            request_status: None,
            open_reviewers: Vec::new(),
        },
        text: "<p>Een tekst.</p>".into(),
    }
}

fn evidence(id: i64, skill: &str, created: &str) -> Evidence {
    Evidence {
        id,
        name: format!("Stuk {id}"),
        created_at: format!("{created}T10:00:00Z"),
        updated_at: format!("{created}T10:00:00Z"),
        skills: vec![skill.into()],
        ..Evidence::default()
    }
}

fn source(evaluations: Vec<WrittenEvaluation>, items: Vec<Evidence>) -> IndexSource {
    IndexSource {
        people: KnownPeople {
            user: Some(ME.into()),
            students: vec!["Lina Post".into()],
            ..KnownPeople::default()
        },
        students: vec![IndexedStudent {
            id: 1,
            name: "Lina Post".into(),
            evaluations,
            evidence: StudentEvidence {
                items,
                ..StudentEvidence::default()
            },
        }],
        waiting: HashSet::new(),
    }
}

#[test]
fn cuts_between_paragraphs() {
    assert_eq!(in_pieces("", 10), [""; 0]);
    assert_eq!(
        in_pieces("een\n\ntwee\n\n\n\ndrie", 9),
        ["een\n\ntwee", "drie"]
    );
}

#[test]
fn a_long_paragraph_overlaps() {
    let text: String = ('a'..='z').cycle().take(1000).collect();
    let pieces = in_pieces(&text, 600);
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0].len(), 600);
    assert_eq!(pieces[0][400..], pieces[1][..200]);
}

#[test]
fn one_order_out_of_two() {
    let order = |items: &[&str]| items.iter().map(|item| (*item).into()).collect();
    let joined = joined_order([order(&["a", "b", "b", "c"]), order(&["c", "b"])]);
    assert_eq!(joined, ["c", "b", "a"]);
    assert_eq!(joined_order([order(&["a", "b"]), order(&[])]), ["a", "b"]);
}

#[test]
fn a_model_for_vectors_cannot_write() {
    for name in [
        "bge-m3",
        "bge-m3:latest",
        "qwen3-embedding:0.6b",
        "nomic-embed-text",
    ] {
        assert!(is_index_model(name), "{name}");
    }
    assert!(!is_index_model("qwen3:8b"));
}

#[test]
fn reads_the_evidence_of_that_semester_and_skill() {
    let evaluations = vec![
        written(1, 101, "RE", "2026-11-02", None),
        written(2, 101, "RE", "2026-11-03", Some(ME)),
    ];
    let items = vec![
        evidence(1, "RE", "2026-10-20"),
        evidence(2, "PL", "2026-10-20"),
        evidence(3, "RE", "2026-03-01"),
        evidence(4, "RE", "2026-12-01"),
    ];
    let source = source(evaluations, items);
    let to_read = |source: &IndexSource, period| {
        let found = source.to_read(&LEF, period, &TimeZone::UTC).into_iter();
        found.map(|(_, evidence, _)| evidence).collect::<Vec<_>>()
    };
    assert_eq!(to_read(&source, None), [1]);
    let longer = Period {
        start: date(2026, 2, 1),
        end: date(2027, 1, 31),
    };
    assert_eq!(to_read(&source, Some(longer)), [1, 3]);
}

#[test]
fn only_students_with_work_of_the_user() {
    let of = |assessor, waiting: bool| {
        let evaluations = vec![
            written(1, 101, "RE", "2026-11-02", None),
            written(2, 101, "RE", "2026-11-03", Some(assessor)),
        ];
        let mut source = source(evaluations, Vec::new());
        source.students[0].evidence.fetched = Some(("2026-12-01".into(), 1));
        if waiting {
            source.waiting.insert(101);
        }
        source
    };
    let other = of("Joost Hendriks", false);
    assert!(other.to_fetch(&LEF, true).is_empty());
    let own = of(ME, false);
    assert!(
        own.to_fetch(&LEF, false).is_empty(),
        "it was fetched already"
    );
    assert_eq!(own.to_fetch(&LEF, true), [1]);
    assert_eq!(of("Joost Hendriks", true).to_fetch(&LEF, false), [1]);
}

#[test]
fn leaves_out_the_end_of_a_semester() {
    let all = LEF.iter().zip(1..);
    let all = all.map(|(skill, id)| written(id, 101, skill.code, "2026-11-02", Some(ME)));
    let source = source(all.collect(), vec![evidence(1, "RE", "2026-10-20")]);
    assert!(source.to_read(&LEF, None, &TimeZone::UTC).is_empty());
}
