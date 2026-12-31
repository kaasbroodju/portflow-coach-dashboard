//! Translated from tests/test_earlier_evaluations.py, and from `TestMaterial` in
//! tests/test_ai_advice.py. All names are invented.

use jiff::civil::date;

use super::*;
use crate::{
    Evaluation, Evidence, EvidenceComment, GeneralComment, Kind, LEF, Roles, StoredTexts,
    StudentEvidence, WrittenEvaluation, plain_text,
};

const PERIOD: Period = Period {
    start: date(2026, 9, 1),
    end: date(2027, 1, 31),
};

fn mention(id: i64, label: &str) -> String {
    format!(
        "<span data-type=\"mention\" data-id=\"{id}\" data-label=\"{label}\" \
         data-mention-type=\"evidence\">@{label}</span>"
    )
}

/// The level of an assessment is by Noor Smit.
fn written(
    id: i64,
    request: Option<(i64, &str, &str)>,
    (skill, kind, level): (&str, Kind, &str),
    day: &str,
    text: String,
) -> WrittenEvaluation {
    WrittenEvaluation {
        evaluation: Evaluation {
            id,
            skill: skill.into(),
            kind,
            level: Some(level.into()),
            date: day.into(),
            assessor: (kind == Kind::Assessed).then(|| "Noor Smit".into()),
            request_id: request.map(|(id, ..)| id),
            request_title: request.map(|(_, title, _)| title.into()),
            request_status: request.map(|(.., status)| status.into()),
            open_reviewers: Vec::new(),
        },
        text,
    }
}

fn evidence(id: i64, name: &str, kind: &str, created: &str, updated: &str) -> Evidence {
    Evidence {
        id,
        name: name.into(),
        kind: kind.into(),
        created_at: format!("{created}T10:00:00Z"),
        updated_at: format!("{updated}T10:00:00Z"),
        ..Evidence::default()
    }
}

fn comment(id: i64, evidence_id: i64, parent_id: Option<i64>, text: &str) -> EvidenceComment {
    EvidenceComment {
        id,
        evidence_id,
        parent_id,
        kind: if id == 1 {
            "feedback_request"
        } else {
            "comment"
        }
        .into(),
        text: text.into(),
        created_at: format!("2026-{:02}-05T10:00:00Z", id + 1),
        author_name: "Noor Smit".into(),
        ..EvidenceComment::default()
    }
}

/// Request 70 on 10 December, about PL and BD. The evaluations before it are 60 (PL), 62 (KO),
/// 65 (PL, denied), and 50 of last semester; 75 is after it.
fn stored() -> AiRequest {
    let now = Some((70, "PL & BD 2e evaluatie", "not_started"));
    let first = Some((60, "PL 1e evaluatie", "scored"));
    let denied = Some((65, "PL tussendoor", "denied"));
    let (own, assessed) = (Kind::SelfEvaluation, Kind::Assessed);
    let planning = mention(501, "Sprintplanning");
    let evaluations = vec![
        written(1, now, ("PL", own, "2"), "2026-12-10", {
            format!(
                "<p>Plant met {planning} en {}</p>",
                mention(999, "Oud verslag")
            )
        }),
        written(2, now, ("BD", own, "1"), "2026-12-10", String::new()),
        written(3, first, ("PL", own, "1"), "2026-11-10", {
            format!(
                "<p>Gepland met {planning} en {}</p>",
                mention(503, "Planning oud")
            )
        }),
        written(
            4,
            first,
            ("PL", assessed, "1"),
            "2026-11-12",
            "<p>Goed begin</p>".into(),
        ),
        written(
            5,
            denied,
            ("PL", own, "2"),
            "2026-11-20",
            "<p>Te vroeg</p>".into(),
        ),
        written(
            6,
            Some((50, "PL vorig semester", "scored")),
            ("PL", assessed, "3"),
            "2026-05-01",
            planning.clone(),
        ),
        written(
            7,
            Some((75, "PL later", "not_started")),
            ("PL", own, "3"),
            "2026-12-12",
            planning.clone(),
        ),
        written(
            8,
            Some((62, "KO 1e evaluatie", "scored")),
            ("KO", own, "1"),
            "2026-11-15",
            planning.clone(),
        ),
        written(
            9,
            None,
            ("BD", assessed, "2"),
            "2026-10-01",
            "<p>Los</p>".into(),
        ),
    ];
    AiRequest {
        id: 70,
        student: 1,
        texts: StoredTexts {
            student_name: "Lotte Bakker".into(),
            staff: vec![Roles {
                name: "Noor Smit".into(),
                is_coach: true,
                is_guild_master: false,
            }],
            evaluations,
            notes: [60, 70]
                .map(|request| (request, format!("<p>Zie {}</p>", mention(502, "Retro"))))
                .into(),
            comments: vec![GeneralComment {
                request_id: 70,
                is_student: false,
                author: "Noor Smit".into(),
                date: "2026-12-11".into(),
                text: mention(504, "Boek"),
            }],
        },
        evidence: StudentEvidence {
            items: vec![
                evidence(501, "Sprintplanning v2", "file", "2026-11-01", "2026-12-01"),
                evidence(502, "Retro", "free_text", "2026-11-02", "2026-11-02"),
                evidence(505, "Niet genoemd", "free_text", "2026-12-02", "2026-12-02"),
            ],
            comments: vec![
                comment(1, 501, None, "Klopt mijn planning?"),
                comment(2, 501, Some(1), "Ja, mooi"),
                comment(3, 501, None, "Oude opmerking"),
                comment(4, 505, None, "Bij een niet genoemd stuk"),
            ],
            ..StudentEvidence::default()
        },
        ..AiRequest::default()
    }
}

fn reading(stored: &AiRequest) -> AiReading {
    stored.reading(&LEF, PERIOD, &TimeZone::UTC).unwrap()
}

fn names(evidence: &[(i64, String)]) -> Vec<&str> {
    evidence.iter().map(|(_, name)| &**name).collect()
}

#[test]
fn earlier_evaluations_of_the_skill_in_the_semester() {
    let reading = reading(&stored());
    let [planning, sharing] = &reading.skills[..] else {
        panic!("{:?}", reading.skills);
    };
    let earlier = planning.earlier.iter();
    let earlier: Vec<_> = earlier.map(|one| (&*one.title, one.status)).collect();
    let expected = [
        ("PL tussendoor", "geweigerd"),
        ("PL 1e evaluatie", "beoordeeld"),
    ];
    assert_eq!(earlier, expected);
    let first = &planning.earlier[1];
    let own = first.own.as_ref().unwrap();
    assert_eq!(own.level.as_deref(), Some("1"));
    assert_eq!(
        plain_text(&own.text),
        "Gepland met @Sprintplanning en @Planning oud"
    );
    assert_eq!(
        names(&first.evidence),
        ["Sprintplanning v2", "Planning oud", "Retro"]
    );
    let given = &first.assessments[0];
    assert_eq!((&*given.author, &*given.role), ("Noor Smit", "coach"));
    assert_eq!((planning.claimed, planning.current), (Some(2), Some(3)));

    let loose = &sharing.earlier[0];
    assert_eq!((loose.request, loose.own.is_none()), (None, true));
}

#[test]
fn evidence_that_was_used_before() {
    let mut stored = stored();
    let planning = &reading(&stored).skills[0];
    let evidence: Vec<&str> = planning.evidence.iter().map(|one| &*one.name).collect();
    assert_eq!(evidence, ["Sprintplanning v2", "Oud verslag", "Retro"]);
    let first = vec![("PL 1e evaluatie".to_string(), date(2026, 11, 10))];
    assert_eq!(planning.evidence[0].used_before, first);
    assert_eq!(planning.evidence[0].changed_after, Some(date(2026, 12, 1)));
    let unknown = &planning.evidence[1];
    assert_eq!((unknown.kind, &unknown.used_before), (None, &vec![]));
    assert_eq!(planning.evidence[2].used_before, first, "in the note");
    assert_eq!(planning.evidence[2].changed_after, None);

    // Then it was only named for another skill.
    stored.texts.evaluations[2].text = "<p>Zonder vermelding</p>".into();
    assert!(
        reading(&stored).skills[0].evidence[0]
            .used_before
            .is_empty()
    );
}

#[test]
fn everything_that_was_said_about_the_named_evidence() {
    let reading = reading(&stored());
    let talks: Vec<i64> = reading.skills[0].talks.iter().map(|talk| talk.id).collect();
    assert_eq!(talks, [3, 1], "also from before the semester");
    assert!(reading.skills[1].talks.is_empty());
    let expected = SentCounts {
        skills: 2,
        evidence: 3,
        files: 1,
        earlier: 3,
        feedback: 2,
        remarks: 1,
        ..SentCounts::default()
    };
    assert_eq!(reading.counts(), expected);
}

#[test]
fn without_skills_there_is_nothing_to_read() {
    let mut stored = stored();
    stored.id = 71;
    assert_eq!(stored.reading(&LEF, PERIOD, &TimeZone::UTC), None);
}
