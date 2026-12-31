//! Translated from tests/test_evaluation_page.py and `test_role` in tests/test_naar_portflow.py.
//! All names are invented.

use super::*;
use crate::{Evaluation, GeneralComment, Kind, LEF, Roles, TextBlock, WrittenEvaluation};

fn mention(id: i64, label: &str) -> String {
    format!(
        "<span data-type=\"mention\" data-id=\"{id}\" data-label=\"{label}\" \
         data-mention-type=\"evidence\">@{label}</span>"
    )
}

fn written(id: i64, skill: &str, given: Option<&str>, text: String) -> WrittenEvaluation {
    WrittenEvaluation {
        evaluation: Evaluation {
            id,
            skill: skill.into(),
            kind: if given.is_some() {
                Kind::Assessed
            } else {
                Kind::SelfEvaluation
            },
            level: Some("2".into()),
            date: "2026-10-10".into(),
            assessor: given.map(Into::into),
            request_id: Some(70),
            request_title: Some("PL & BD 2e evaluatie".into()),
            request_status: Some("not_started".into()),
            open_reviewers: Vec::new(),
        },
        text,
    }
}

/// BD and PL, to the user. The note names 502, and PL names 501 and 999.
fn stored() -> StoredRequest {
    let planning = format!(
        "<p>Ik plan met {} en {}</p>",
        mention(501, "Sprintplanning"),
        mention(999, "Oud verslag")
    );
    StoredRequest {
        id: 70,
        received: Some(ReceivedDetails {
            title: "PL & BD 2e evaluatie".into(),
            student_name: "L. Bakker".into(),
            status: "not_started".into(),
            invitation_id: Some(555),
            portfolio_id: Some(101),
            is_behind: false,
        }),
        student: Some(1),
        texts: StoredTexts {
            student_name: "Lotte Bakker".into(),
            staff: vec![Roles {
                name: "Noor Smit".into(),
                is_coach: true,
                is_guild_master: false,
            }],
            evaluations: vec![
                written(1, "BD", None, "<p>Presentaties</p>".into()),
                written(2, "PL", None, planning),
            ],
            ..StoredTexts::default()
        },
        note: Some(format!("<p>Zie {}</p>", mention(502, "Retro"))),
        draft: Draft {
            general: "Mooi".into(),
            ..Draft::default()
        },
        sent_at: Some("2026-12-14T14:42:00+00:00".into()),
        ..StoredRequest::default()
    }
}

fn page(stored: &StoredRequest) -> EvaluationPage {
    stored.page(&LEF, &TimeZone::UTC).unwrap()
}

fn text(blocks: &[TextBlock]) -> String {
    blocks.iter().map(TextBlock::text).collect()
}

#[test]
fn a_request_to_the_user() {
    let page = page(&stored());
    assert_eq!(page.title, "PL & BD 2e evaluatie");
    assert_eq!(page.student_name, "Lotte Bakker");
    assert_eq!(page.state, RequestState::ToFillIn);
    let skills = page.skills.iter();
    let skills: Vec<_> = skills
        .map(|asked| (asked.skill.code, asked.claimed))
        .collect();
    assert_eq!(skills, [("PL", Some(2)), ("BD", Some(2))]);
    let Note::Text(note) = &page.note else {
        panic!("{:?}", page.note);
    };
    assert_eq!(text(note), "Zie [Retro]");
    assert_eq!(page.draft.general, "Mooi");
    assert_eq!(page.sent.as_deref(), Some("14 december 2026, 14:42"));
    let ids = PortflowIds {
        invitation: 555,
        portfolio: 101,
    };
    assert_eq!(page.ids, Some(ids));
}

#[test]
fn the_evidence_that_the_student_names() {
    let mut stored = stored();
    let comment = |is_student, id, label| GeneralComment {
        request_id: 70,
        is_student,
        author: "Noor Smit".into(),
        date: "2026-10-11".into(),
        text: mention(id, label),
    };
    stored.texts.comments = vec![comment(true, 503, "Planning"), comment(false, 504, "Boek")];
    let named = page(&stored).mentions;
    let ids: Vec<i64> = named.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, [502, 503, 501, 999], "not what the assessor names");
    assert_eq!(named[0].1, "Retro");
}

#[test]
fn once_it_is_assessed() {
    let mut stored = stored();
    stored.received.as_mut().unwrap().status = "scored".into();
    let assessment = written(3, "PL", Some("Noor Smit"), "<p>Sterke planning</p>".into());
    stored.texts.evaluations.push(assessment);
    let page = page(&stored);
    assert_eq!(page.state, RequestState::Assessed);
    let given = &page.skills[0].assessed[0];
    assert_eq!((&*given.author, &*given.role), ("Noor Smit", "coach"));
    assert_eq!(text(&given.text), "Sterke planning");
    assert!(page.skills[1].assessed.is_empty());
    assert_eq!((page.draft, page.sent), (Draft::default(), None));
}

#[test]
fn a_request_to_someone_else() {
    let mut stored = stored();
    stored.received = None;
    let note = stored.note.take();
    let hidden = page(&stored);
    assert_eq!(hidden.state, RequestState::WithColleague);
    assert_eq!((hidden.note, hidden.ids), (Note::Hidden, None));
    // A later fetch round finds the note of any request.
    stored.note = note;
    assert!(matches!(page(&stored).note, Note::Text(_)));
    stored.texts.evaluations[0].evaluation.request_status = Some("denied".into());
    assert_eq!(page(&stored).state, RequestState::Assessed);
}

#[test]
fn the_note_before_and_after_fetching() {
    let mut stored = stored();
    stored.note = None;
    assert_eq!(page(&stored).note, Note::NotFetched);
    stored.note = Some("<p></p>".into());
    assert_eq!(page(&stored).note, Note::Text(Vec::new()));
}

#[test]
fn without_skills_it_says_why() {
    let mut stored = stored();
    stored.texts = StoredTexts::default();
    let why = |stored: &StoredRequest| page(stored).no_skills;
    assert_eq!(why(&stored), Some(NoSkills::NoSelfEvaluation));
    stored.received.as_mut().unwrap().is_behind = true;
    assert_eq!(why(&stored), Some(NoSkills::NotFetched));
    stored.student = None;
    assert_eq!(why(&stored), Some(NoSkills::NotInDashboard));
    let page = page(&stored);
    assert_eq!(page.student_name, "L. Bakker", "as Portflow has it");
    assert!(page.mentions.is_empty());
}

#[test]
fn a_request_that_is_gone() {
    let gone = StoredRequest {
        id: 12345,
        ..StoredRequest::default()
    };
    assert_eq!(gone.page(&LEF, &TimeZone::UTC), None);
}

#[test]
fn the_role_to_submit_with() {
    let role = |coach: Option<&str>, user: Option<&str>| {
        let mut stored = stored();
        (stored.coach, stored.user) = (coach.map(Into::into), user.map(Into::into));
        page(&stored).role
    };
    assert_eq!(role(None, Some("Sam de Vries")), SubmitRole::Assessor);
    let coach = Some("Sam de Vries");
    assert_eq!(role(coach, Some(" sam  de vries ")), SubmitRole::Coach);
    assert_eq!(role(coach, Some("Iemand Anders")), SubmitRole::Assessor);
    assert_eq!(role(coach, None), SubmitRole::Assessor);
    assert_eq!(role(Some(""), Some("")), SubmitRole::Assessor);
}

#[test]
fn an_empty_draft() {
    let part = |level, text: &str| DraftSkill {
        level,
        text: text.into(),
    };
    let mut draft = Draft {
        general: " \n".into(),
        skills: [("PL".into(), part(None, " "))].into(),
    };
    assert!(draft.is_empty());
    draft.skills.insert("BD".into(), part(Some(0), " Goed \n"));
    assert!(!draft.is_empty());
    let trimmed = draft.trimmed();
    assert_eq!(trimmed.general, "");
    assert_eq!(
        trimmed.skills,
        [("BD".into(), part(Some(0), "Goed"))].into()
    );
}
