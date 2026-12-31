//! Translated from tests/test_evaluation_panel.py and test_general_texts.py. All names and texts
//! are invented.

use super::*;
use crate::LEF;

fn written(
    id: i64,
    skill: &str,
    date: &str,
    request: Option<i64>,
    given: Option<(&str, &str)>,
    text: &str,
) -> WrittenEvaluation {
    let title = match request {
        Some(7) => "OC en KO",
        Some(_) => "Plannen",
        None => "",
    };
    WrittenEvaluation {
        evaluation: Evaluation {
            id,
            skill: skill.into(),
            kind: if given.is_some() {
                Kind::Assessed
            } else {
                Kind::SelfEvaluation
            },
            level: Some(given.map_or("1", |(level, _)| level).into()),
            date: date.into(),
            assessor: given.map(|(_, assessor)| assessor.into()),
            request_id: request,
            request_title: Some(title.into()),
            request_status: Some("scored".into()),
            open_reviewers: Vec::new(),
        },
        text: text.into(),
    }
}

/// Request 7 about OC and KO, of which KO is not assessed yet, and request 9 about PL.
fn stored() -> StoredTexts {
    let joost = |level| Some((level, "Joost Visser"));
    let person = |name: &str, is_guild_master| Roles {
        name: name.into(),
        is_coach: true,
        is_guild_master,
    };
    StoredTexts {
        student_name: "Lotte Bakker".into(),
        staff: vec![person("Joost Visser", true), person("Anke Mol", false)],
        evaluations: vec![
            written(2, "KO", "2026-09-22", Some(7), None, "<p>Bronnen</p>"),
            written(
                1,
                "OC",
                "2026-09-22",
                Some(7),
                None,
                "<p>Ik heb overzicht</p>",
            ),
            written(
                3,
                "OC",
                "2026-10-01",
                Some(7),
                joost("1"),
                "<p>Goed onderbouwd</p>",
            ),
            written(4, "PL", "2026-10-10", Some(9), None, ""),
            written(5, "PL", "2026-10-12", Some(9), joost("2"), ""),
        ],
        ..StoredTexts::default()
    }
}

fn comment(is_student: bool, author: &str, date: &str, text: &str) -> GeneralComment {
    GeneralComment {
        request_id: 7,
        is_student,
        author: author.into(),
        date: date.into(),
        text: text.into(),
    }
}

fn lines(messages: &[Message]) -> Vec<String> {
    let text =
        |message: &Message| -> Vec<String> { message.text.iter().map(TextBlock::text).collect() };
    let lines = messages.iter().map(|message| {
        let (author, about) = (&message.author, message.about());
        format!("{author} · {about}: {}", text(message).join("/"))
    });
    lines.collect()
}

#[test]
fn the_whole_request_per_skill() {
    let [newest, older] = &stored().conversations(&LEF)[..] else {
        panic!("two requests");
    };
    assert_eq!(
        (newest.title.as_deref(), older.title.as_deref()),
        (Some("Plannen"), Some("OC en KO"))
    );
    assert_eq!(older.submitted.map(date_text).as_deref(), Some("22-9-2026"));
    let [oc, ko] = &older.skills[..] else {
        panic!("two skills");
    };
    assert_eq!((oc.skill.code, ko.skill.code), ("OC", "KO"));
    assert_eq!(
        lines(&oc.by_student),
        ["Lotte Bakker · zelfevaluatie · niveau 1 · 22-9-2026: Ik heb overzicht"]
    );
    // Joost is both: OC is a product skill, and PL is not.
    assert_eq!(
        lines(&oc.by_assessors),
        ["Joost Visser · gildemeester · niveau 1 · 1-10-2026: Goed onderbouwd"]
    );
    assert!(ko.by_assessors.is_empty());
    let assessed = &newest.skills[0].by_assessors[0];
    assert_eq!(assessed.role, "coach");
    assert!(assessed.text.is_empty() && older.general.is_empty());
}

#[test]
fn an_evaluation_without_a_request() {
    let mut stored = stored();
    let anke = Some(("1", "Anke Mol"));
    stored.evaluations = vec![
        written(8, "RE", "2026-10-05", None, anke, "<p>Mooi</p>"),
        written(
            9,
            "RE",
            "2026-10-06",
            None,
            Some(("2", "Iemand Anders")),
            "",
        ),
    ];
    let conversations = stored.conversations(&LEF);
    let shown = conversations.iter().map(|conversation| {
        let talk = &conversation.skills[0];
        (
            conversation.title.as_deref().unwrap_or("Evaluatie"),
            lines(&talk.by_assessors).remove(0),
        )
    });
    let shown: Vec<_> = shown.collect();
    assert_eq!(
        shown,
        [
            (
                "Evaluatie",
                "Iemand Anders · overig · niveau 2 · 6-10-2026: ".into()
            ),
            (
                "Evaluatie",
                "Anke Mol · coach · niveau 1 · 5-10-2026: Mooi".into()
            ),
        ]
    );
}

#[test]
fn the_general_texts() {
    let mut stored = stored();
    stored.notes.insert(7, "<p>Zie mijn retro</p>".into());
    stored.comments = vec![
        comment(
            true,
            "Lotte Bakker",
            "2026-09-22T09:00:00Z",
            "<p>Ik reflecteer</p>",
        ),
        comment(
            false,
            "Joost Visser",
            "2026-10-01T09:00:00Z",
            "<p>Algemeen goed</p>",
        ),
        comment(false, "Joost Visser", "", "<p></p>"),
    ];
    let conversations = stored.conversations(&LEF);
    assert_eq!(
        lines(&conversations[1].general),
        [
            "Lotte Bakker · toelichting bij het verzoek: Zie mijn retro",
            "Lotte Bakker · zelfevaluatie · 22-9-2026: Ik reflecteer",
            "Joost Visser · gildemeester · 1-10-2026: Algemeen goed",
        ]
    );
    assert!(conversations[0].general.is_empty());

    // With OC and PL in one request someone who is both has both roles.
    stored.evaluations[3].evaluation.request_id = Some(7);
    let conversations = stored.conversations(&LEF);
    let role = |conversation: &Conversation| Some(conversation.general.last()?.role.clone());
    let role = conversations.iter().find_map(role);
    assert_eq!(role.as_deref(), Some("gildemeester en coach"));
}
