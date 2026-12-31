//! Translated from tests/test_ai_advice.py: `TestMaterial`, `TestCheck`, `TestFitsTheModel` and
//! the questions after the overview; and from tests/test_earlier_evaluations.py. All names are
//! invented.

use jiff::civil::date;

use super::*;
use crate::{EvidenceKind, FeedbackRole, LEF, TalkMessage, rich_text, standard_instruction};

const PLANNING: Skill = LEF[4];
const SHARING: Skill = LEF[5];

fn message(author: &str, level: &str, text: &str) -> Message {
    Message {
        author: author.into(),
        role: "coach".into(),
        level: (!level.is_empty()).then(|| level.into()),
        date: Some(date(2026, 11, 10)),
        is_student: false,
        text: rich_text(text),
    }
}

fn evidence(id: i64, name: &str) -> NamedEvidence {
    NamedEvidence {
        id,
        name: name.into(),
        kind: Some(EvidenceKind::File),
        created: Some(date(2026, 11, 1)),
        used_before: Vec::new(),
        changed_after: None,
    }
}

fn earlier(title: &str, text: &str) -> EarlierEvaluation {
    EarlierEvaluation {
        day: date(2026, 11, 10),
        request: Some(60),
        title: title.into(),
        status: "beoordeeld",
        own: Some(message("Lotte Bakker", "1", text)),
        evidence: vec![(501, "Sprintplanning".into())],
        assessments: vec![message("Noor Smit", "1", text)],
    }
}

fn remark(text: &str) -> Talk {
    let message = |author: &str, role, text: &str| TalkMessage {
        author: author.into(),
        role,
        date: None,
        version: Some(2),
        text: rich_text(text),
    };
    Talk {
        id: 1,
        evidence_id: 501,
        is_request: false,
        message: message("Noor Smit", FeedbackRole::Coach, text),
        replies: vec![message("Lotte Bakker", FeedbackRole::Student, "Dank")],
    }
}

fn skill(skill: Skill) -> AiSkill {
    AiSkill {
        skill,
        current: Some(1),
        claimed: Some(2),
        text: rich_text("<p>Lotte plant</p>"),
        earlier: Vec::new(),
        evidence: vec![evidence(501, "Sprintplanning")],
        talks: Vec::new(),
    }
}

fn material(skills: Vec<AiSkill>, contents: Vec<ContentPart>) -> Material {
    let is_image = |part: &&ContentPart| matches!(part, ContentPart::Image(_));
    let images = contents.iter().filter(is_image).map(|part| match part {
        ContentPart::Image(name) => MaterialImage {
            name: format!("Bord – {name}"),
            data: b"abc".to_vec(),
        },
        ContentPart::Text(_) => unreachable!(),
    });
    Material {
        images: images.collect(),
        reading: AiReading {
            title: "PL & BD".into(),
            student: "Lotte Bakker".into(),
            submitted: Some(date(2026, 12, 10)),
            general: vec![message("Noor Smit", "", "Let op de groei")],
            skills,
        },
        additions: vec![("PL", "Let op afstemming.".into())],
        contents: vec![EvidenceContent {
            name: "Sprintplanning".into(),
            parts: contents,
        }],
        names_only: vec!["Sprintplanning – demo Lotte.mp4".into()],
    }
}

fn names() -> NameReplacements {
    [
        ("Lotte Bakker", "Student"),
        ("Lotte", "Student"),
        ("Noor Smit", "Coach 1"),
    ]
    .map(|(name, stands_for)| (name.into(), stands_for.into()))
    .into()
}

#[test]
fn everything_goes_along_without_names() {
    let mut planning = skill(PLANNING);
    planning.earlier = vec![earlier("PL 1e", "<p>Goed begin</p>")];
    planning.talks = vec![remark("Mooi")];
    planning.evidence[0].used_before = vec![("PL 1e".into(), date(2026, 11, 10))];
    planning.evidence[0].changed_after = Some(date(2026, 12, 1));
    let mut sharing = skill(SHARING);
    sharing.evidence.clear();
    let contents = vec![
        ContentPart::Text("[bestand plan.docx]\nVan Lotte".into()),
        ContentPart::Image("bord.png".into()),
    ];
    let question = material(vec![planning, sharing], contents).question(&names(), "", 32768);
    let text = &question.text;
    for part in [
        "Evaluatieverzoek \"PL & BD\" van Student, ingediend 10-12-2026.",
        "door Coach 1 (coach):\nLet op de groei",
        "## Vaardigheid PL (Plannen)",
        "Hoogste behaalde niveau tot nu toe: 1. De student vraagt niveau: 2.",
        "Zelfevaluatie van de student:\nStudent plant",
        "Over de vaardigheid:\nPlannen begint met het bepalen van wat je wilt bereiken",
        "Niveau 1 – Plannen van eigen werk",
        "Niveau 4 – ",
        "Waar de beoordelaar bij PL in het bijzonder op wil letten:\nLet op afstemming.",
        "dit semester (nieuwste eerst):\n- Evaluatie \"PL 1e\" van 10-11-2026 (beoordeeld):\n  \
         Zelfevaluatie (de student vroeg niveau 1): Goed begin\n  \
         Bewijsstukken die de student toen noemde: Sprintplanning.\n  \
         Beoordeling, niveau 1 op 10-11-2026 door Coach 1 (coach): Goed begin",
        "- Sprintplanning (bestand, toegevoegd 1-11-2026); ook genoemd bij evaluatie 'PL 1e' van \
         10-11-2026; gewijzigd na die evaluatie, op 1-12-2026",
        "- Opmerking bij Sprintplanning van Coach 1 (coach), bij versie 2: Mooi\n  \
         - Reactie van Student (de student zelf): Dank",
        "Eerdere evaluaties van deze vaardigheid dit semester: geen.",
        "Bewijsstukken die de student bij deze vaardigheid noemt: geen.",
        "### Sprintplanning (bij PL)\n[bestand plan.docx]\nVan Student\n\
         [afbeelding bord.png: meegestuurd als afbeelding 1]",
        "Geef nu per vaardigheid (PL, BD) het overzicht.",
    ] {
        assert!(text.contains(part), "{part}\n\nis not in\n\n{text}");
    }
    assert!(!text.contains("Lotte") && !text.contains("Noor"));
    assert!(text.ends_with(ANSWER_FORMAT));
    assert_eq!(question.images, 1);
    let sent = question.counts;
    assert_eq!((sent.skills, sent.earlier, sent.remarks), (2, 1, 1));
    assert_eq!(sent.names_only, ["Sprintplanning – demo Student.mp4"]);
}

#[test]
fn an_assessment_without_a_request() {
    let mut loose = earlier("", "Los");
    loose.request = None;
    loose.own = None;
    let mut planning = skill(PLANNING);
    planning.earlier = vec![loose];
    let question = material(vec![planning], Vec::new()).question(&names(), "", 32768);
    let expected = "- Beoordeling zonder evaluatieverzoek, niveau 1 op 10-11-2026 door Coach 1 \
                    (coach): Los";
    assert!(question.text.contains(expected));
    assert!(question.text.contains("(bij PL)\n(geen inhoud)"));
}

/// Too much for "Normaal".
fn large(images: usize, letters: usize, earlier_ones: usize, each: usize) -> Material {
    let skills = [PLANNING, SHARING, LEF[6], LEF[9]].map(|code| {
        let mut skill = skill(code);
        let numbers = || 0..earlier_ones;
        let earlier_ones = numbers().map(|n| earlier(&format!("Nr {n}."), &"E".repeat(each)));
        skill.earlier = earlier_ones.collect();
        let remarks = numbers().map(|n| remark(&format!("Opmerking {n} {}", "F".repeat(each))));
        skill.talks = remarks.collect();
        skill
    });
    let images = (0..images).map(|number| ContentPart::Image(format!("foto{number}.png")));
    let text = ContentPart::Text("C".repeat(letters));
    material(skills.into(), images.chain([text]).collect())
}

fn fits(question: &AiQuestion, instruction: &str, tokens: usize) -> bool {
    let letters = length(&question.text) + length(instruction);
    let asked = letters / LETTERS_PER_TOKEN + question.images * TOKENS_PER_IMAGE;
    asked + ANSWER_TOKENS + 4 * ANSWER_TOKENS_PER_SKILL <= tokens
}

#[test]
fn leaves_out_images_first() {
    let text = standard_instruction();
    let question = large(6, 45_000, 1, 500).question(&names(), text, 32768);
    assert!(fits(&question, text, 32768));
    let counts = &question.counts;
    assert!(counts.images_dropped > 0);
    assert_eq!(counts.images + counts.images_dropped, 6);
    assert_eq!((counts.cut, counts.shortened), (0, 0));
    assert!(question.text.contains(&"C".repeat(45_000)));
    let dropped = "[afbeelding foto5.png: niet meegestuurd, te weinig ruimte]";
    assert!(question.text.contains(dropped));
    assert!(
        question
            .text
            .contains("(te weinig ruimte): Bord – foto5.png")
    );
}

#[test]
fn the_oldest_texts_go_last() {
    let text = standard_instruction();
    let question = large(2, 1000, 4, 2500).question(&names(), text, 24576);
    assert!(fits(&question, text, 24576));
    assert_eq!(question.images, 0);
    assert!(question.counts.shortened > 0);
    let sections: Vec<&str> = question.text.split("## Vaardigheid ").collect();
    let last = sections.last().unwrap();
    assert!(last.contains("van Coach 1 (coach), bij versie 2: (tekst weggelaten)"));
    assert!(last.contains("Opmerking 0 F"), "the newest");
    assert!(!last.contains("Opmerking 3 F"), "the oldest");
}

#[test]
fn evidence_without_room_only_has_its_name() {
    let mut material = large(0, 9000, 0, 0);
    material.contents.push(EvidenceContent {
        name: "Retro van Lotte".into(),
        parts: vec![ContentPart::Text("R".repeat(9000))],
    });
    let whole = material.question(&names(), "", 32768);
    let tokens = (length(&whole.text) - 16_000) / LETTERS_PER_TOKEN + 3800;
    let question = material.question(&names(), "", tokens);
    assert_eq!(question.counts.cut, 1);
    assert!(question.text.contains("[…ingekort]") || question.text.contains("CCC"));
    let expected = "past de inhoud niet; alleen de naam: Retro van Student";
    assert!(question.text.contains(expected));
}

fn answer(texts: &[(&str, &str)]) -> Vec<(String, String)> {
    let texts = texts.iter();
    texts
        .map(|(code, text)| ((*code).into(), (*text).into()))
        .collect()
}

#[test]
fn only_what_was_asked_in_the_order_of_the_skills() {
    let found = answer(&[
        ("BD", " Retro laat het zien. "),
        ("PL", "Sprintplanning laat afstemming zien."),
        ("KO", "Niet gevraagd"),
        ("PL", "Nog eens"),
    ]);
    let checked = checked_answer(&[PLANNING, SHARING], &found);
    let shown: Vec<_> = checked.iter().map(|one| (&*one.code, &one.text)).collect();
    let text = |text: &str| SavedText::Overview(text.into());
    let expected = [
        ("PL", &text("Sprintplanning laat afstemming zien.")),
        ("BD", &text("Retro laat het zien.")),
    ];
    assert_eq!(shown, expected);
}

#[test]
fn only_the_name_is_no_overview() {
    let reflecting = [LEF[9]];
    for text in [
        "",
        "  ",
        "Reflecteren",
        "## RE",
        "RE (Reflecteren)",
        "**Reflecteren**",
    ] {
        let checked = checked_answer(&reflecting, &answer(&[("RE", text)]));
        assert!(checked.is_empty(), "{text}");
    }
    let found = answer(&[("RE", "Reflecteren doet de student wekelijks.")]);
    assert_eq!(checked_answer(&reflecting, &found).len(), 1);
    assert!(trial_question().contains(ANSWER_FORMAT));
}

#[test]
fn a_question_comes_after_the_overview_and_the_earlier_questions() {
    let mut overview = SavedOverview {
        skills: checked_answer(&[PLANNING], &answer(&[("PL", "Student plant.")])),
        ..SavedOverview::default()
    };
    let shown = |overview: &SavedOverview, question| {
        let messages = overview.conversation(question).into_iter();
        let messages = messages.map(|message| (message.is_ai, message.text));
        messages.collect::<Vec<_>>()
    };
    let first = (true, "## PL (Plannen)\nStudent plant.".to_string());
    let asked = format!("{FOLLOW_UP}\n\nWaarom?");
    assert_eq!(
        shown(&overview, "Waarom?"),
        [first.clone(), (false, asked.clone())]
    );
    overview.turns.push(Turn {
        question: "Echt niet voor de AI".into(),
        sent: "Waarom?".into(),
        answer: "Daarom.".into(),
        ..Turn::default()
    });
    let expected = [
        first,
        (false, asked),
        (true, "Daarom.".into()),
        (false, "En nu?".into()),
    ];
    assert_eq!(shown(&overview, "En nu?"), expected);
}
