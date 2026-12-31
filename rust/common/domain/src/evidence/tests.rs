//! Translated from tests/test_evidence.py, test_feedback.py and test_evidence_detail.py, as far
//! as they are about the rules. All names are invented.

use jiff::civil::date;

use super::*;
use crate::{LEF, Period, TextBlock};

const PERIOD: Period = Period {
    start: date(2026, 9, 1),
    end: date(2027, 1, 31),
};

fn item(id: i64, created: &str, kind: &str, skills: &[&str]) -> Evidence {
    Evidence {
        id,
        name: "Verslag".into(),
        kind: kind.into(),
        created_at: format!("{created}T09:00:00Z"),
        updated_at: format!("{created}T09:00:00Z"),
        collections: "Semester 3; Gilde".into(),
        skills: skills.iter().map(|code| (*code).into()).collect(),
    }
}

fn comment(
    id: i64,
    parent: Option<i64>,
    date: &str,
    author: (i64, &str, &str),
    kind: &str,
) -> EvidenceComment {
    let (author_id, name, role) = author;
    EvidenceComment {
        id,
        evidence_id: 10,
        parent_id: parent,
        kind: kind.into(),
        text: format!("<p>Bericht {id}</p>"),
        created_at: format!("{date}T10:00:00Z"),
        author_id: Some(author_id),
        author_name: name.into(),
        author_role: role.into(),
        version: Some(1),
    }
}

const LOTTE: (i64, &str, &str) = (11, "Lotte Bakker", "student");
const NOOR: (i64, &str, &str) = (21, "Noor Smit", "student");
const JOOST: (i64, &str, &str) = (50, "Joost Visser", "coach");

/// Two requests, of which one is answered, and a remark of the guild master.
fn with_feedback() -> StudentEvidence {
    StudentEvidence {
        own_id: Some(11),
        staff: vec![Roles {
            name: "Joost Visser".into(),
            is_coach: false,
            is_guild_master: true,
        }],
        items: vec![Evidence {
            name: "Sprintverslag".into(),
            ..item(10, "2026-10-01", "file", &["PL"])
        }],
        comments: vec![
            comment(100, None, "2026-10-02", LOTTE, "feedback_request"),
            comment(102, None, "2026-10-03", JOOST, "comment"),
            comment(200, Some(100), "2026-10-04", NOOR, "comment"),
            comment(201, Some(100), "2026-10-06", JOOST, "comment"),
            comment(202, Some(100), "2026-10-06", LOTTE, "comment"),
            comment(101, None, "2026-10-09", LOTTE, "feedback_request"),
        ],
        ..StudentEvidence::default()
    }
}

#[test]
fn dots_per_skill_with_their_number_and_the_others() {
    let evidence = StudentEvidence {
        items: vec![
            item(1, "2026-10-07", "file", &["PL", "SW"]),
            item(2, "2026-10-07", "free_text", &["PL"]),
            item(3, "2026-10-20", "url", &[]),
            item(9, "2026-08-20", "file", &["PL"]),
        ],
        ..StudentEvidence::default()
    };
    let timeline = evidence.timeline(&LEF, PERIOD, &TimeZone::UTC);
    assert_eq!(timeline.total, 3, "one is from before the period");
    let titles: Vec<&str> = timeline.rows.iter().map(EvidenceRow::title).collect();
    let expected = [
        "OC", "KO", "JKO", "KPM", "PL", "BD", "SW", "FO", "PH", "RE", "Overig",
    ];
    assert_eq!(titles, expected);
    let marks = |title: &str| {
        let row = timeline.rows.iter().find(|row| row.title() == title);
        row.unwrap().marks.clone()
    };
    let shown = |title: &str| -> Vec<_> {
        let marks = marks(title).into_iter();
        marks
            .map(|mark| (mark.count, mark.kind, mark.ids))
            .collect()
    };
    assert_eq!(shown("PL"), [(2, None, vec![1, 2])]);
    assert_eq!(shown("SW"), [(1, Some(EvidenceKind::File), vec![1])]);
    assert_eq!(shown("Overig"), [(1, Some(EvidenceKind::Link), vec![3])]);
    assert!(marks("OC").is_empty());
    let dot = &marks("SW")[0];
    assert_eq!(
        dot.lines,
        ["Verslag (bestand), toegevoegd 7-10-2026, collectie Semester 3; Gilde, PL, SW"]
    );
    // Day 37 of the 22 weeks from Monday 31 August.
    assert!((dot.place - 37.5 / 154.).abs() < 0.0001);
}

#[test]
fn the_key_figures_of_feedback() {
    let feedback = with_feedback().feedback(PERIOD, &TimeZone::UTC);
    assert_eq!(
        feedback.summary.text(),
        "2 feedbackvragen · 1 beantwoord · 2 reacties · van 2 mensen · eerste reactie gemiddeld \
         na 2 dagen · 1 opmerking van coaches en gildemeesters"
    );
    let none = FeedbackSummary::default();
    assert_eq!(
        none.text(),
        "Nog geen feedbackvragen in deze semesterperiode."
    );
    let half = FeedbackSummary {
        requests: 1,
        answered: 1,
        replies: 1,
        people: 1,
        days_to_first_reply: Some(2.5),
        staff_remarks: 0,
    };
    assert!(
        half.text()
            .starts_with("1 feedbackvraag · 1 beantwoord · 1 reactie · van 1 persoon")
    );
    assert!(half.text().ends_with("na 2,5 dagen"));
}

#[test]
fn the_rows_with_requests_and_replies() {
    let feedback = with_feedback().feedback(PERIOD, &TimeZone::UTC);
    let requests = feedback.requests.iter().map(|mark| (mark.kind, &*mark.ids));
    let expected: [(_, &[i64]); 2] = [(Some(true), &[100]), (Some(false), &[101])];
    assert_eq!(requests.collect::<Vec<_>>(), expected);
    assert_eq!(
        feedback.requests[0].lines,
        ["Feedbackvraag bij Sprintverslag · 2 reacties"]
    );
    let replies = feedback.replies.iter();
    let replies = replies.map(|mark| (mark.count, mark.kind, &*mark.ids));
    let expected: [(_, _, &[i64]); 3] = [
        (1, Some(FeedbackRole::GuildMaster), &[102]),
        (1, Some(FeedbackRole::FellowStudent), &[100]),
        (2, None, &[100]),
    ];
    assert_eq!(replies.collect::<Vec<_>>(), expected);
    assert_eq!(
        feedback.replies[0].lines,
        ["Opmerking van Joost Visser (gildemeester) bij Sprintverslag"]
    );
}

#[test]
fn own_and_old_remarks_are_not_in_the_timeline() {
    let mut evidence = with_feedback();
    evidence.comments = vec![
        comment(400, None, "2026-08-21", JOOST, "comment"),
        comment(401, None, "2026-09-25", LOTTE, "comment"),
        comment(402, Some(401), "2026-09-26", NOOR, "comment"),
    ];
    let replies = evidence.feedback(PERIOD, &TimeZone::UTC).replies;
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].ids, [401]);
    assert_eq!(
        replies[0].lines,
        ["Reactie op een opmerking van Noor Smit (medestudent) bij Sprintverslag"]
    );
    // But all of them can be read with the evidence.
    let read = evidence.read(&[10], &TimeZone::UTC);
    assert_eq!((read[0].requests.len(), read[0].remarks.len()), (0, 2));
}

#[test]
fn the_role_of_who_wrote_it() {
    let evidence = with_feedback();
    let role = |author| evidence.role(&comment(1, None, "2026-10-01", author, "comment"));
    assert_eq!(role(LOTTE), FeedbackRole::Student);
    assert_eq!(role(JOOST), FeedbackRole::GuildMaster);
    assert_eq!(role(NOOR), FeedbackRole::FellowStudent);
    assert_eq!(role((22, "X", "teacher")), FeedbackRole::Coach);
    assert_eq!(role((22, "X", "")), FeedbackRole::Other);
}

#[test]
fn one_conversation_in_order() {
    let read = with_feedback().read_talks(&[100], &TimeZone::UTC);
    assert_eq!((read.len(), &*read[0].name), (1, "Sprintverslag"));
    let talk = &read[0].requests[0];
    assert_eq!(
        talk.message
            .text
            .iter()
            .map(TextBlock::text)
            .collect::<String>(),
        "Bericht 100"
    );
    let about: Vec<String> = talk.replies.iter().map(TalkMessage::about).collect();
    assert_eq!(
        about,
        [
            "medestudent · 4-10-2026",
            "gildemeester · 6-10-2026",
            "de student zelf · 6-10-2026"
        ]
    );
}

#[test]
fn evidence_that_is_not_stored() {
    let read = with_feedback().read(&[999], &TimeZone::UTC);
    assert_eq!((read[0].evidence_id, read[0].kind), (999, None));
    assert!(read[0].is_empty());
}

#[test]
fn how_a_file_is_shown() {
    let word = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
    assert_eq!(FileDisplay::of(word), FileDisplay::Pdf);
    assert_eq!(FileDisplay::of("application/PDF"), FileDisplay::Pdf);
    assert_eq!(FileDisplay::of("image/png"), FileDisplay::Image);
    assert_eq!(FileDisplay::of("image/svg+xml"), FileDisplay::None);
    assert_eq!(FileDisplay::of("video/mp4"), FileDisplay::Video);
    assert_eq!(FileDisplay::of("application/zip"), FileDisplay::None);
}

#[test]
fn the_skills_of_goals() {
    let goals = ["Samenwerken", "Plannen", "Beroepstaak SW-RE", "Plannen"].map(String::from);
    assert_eq!(skills_of_goals(&LEF, &goals), ["PL", "SW"]);
}
