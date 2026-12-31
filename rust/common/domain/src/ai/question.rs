//! The question for the AI, and what may come back (spec 040, F3, F5, F8, F21, F36 and F39; spec
//! 067, F2 and F5; spec 075, F1, F2 and F4).

#[cfg(test)]
mod tests;

use std::cmp::Reverse;

use super::{AiReading, AiSkill, EarlierEvaluation, NamedEvidence, Turn};
use super::{SavedOverview, SavedSkill, SavedText, SentCounts};
use crate::{
    Category, Message, NameReplacements, Skill, Talk, TextBlock, date_text, level_text, plain_text,
    replace_names, skill_intro,
};

/// Careful: plain Dutch text has about 4 letters per token, the text of files fewer.
const LETTERS_PER_TOKEN: usize = 3;
/// Measured: an image of 1600 by 1200 takes about 830.
const TOKENS_PER_IMAGE: usize = 850;
/// Room for the answer.
const ANSWER_TOKENS: usize = 1000;
const ANSWER_TOKENS_PER_SKILL: usize = 700;
/// Room for the headings.
const SPARE_LETTERS: usize = 2000;
/// Of evidence that is shortened, at least.
const LEAST_LETTERS: usize = 2000;

/// The model only sees the names of the fields, so this says what belongs in them. Without it, a
/// model filled in just the name of the skill.
const ANSWER_FORMAT: &str = "Zet per vaardigheid in het veld \"code\" de code en in het veld \
    \"tekst\" het volledige overzicht, in Markdown met de hoofdstukken uit de opdracht. Alleen de \
    naam van de vaardigheid is geen overzicht.";

const FOLLOW_UP: &str = "Hieronder volgen vervolgvragen van de coach over jouw overzicht. \
    Antwoord in het Nederlands, kort en concreet, op basis van hetzelfde materiaal. Verzin niets; \
    zeg het als het materiaal geen antwoord geeft. Antwoord in gewone tekst, zonder JSON.";

const LEFT_OUT: &str = "(tekst weggelaten)";

/// A part of what is in a piece of evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContentPart {
    Text(String),
    /// The name of the file. Its image is the next one in `Material::images`.
    Image(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceContent {
    pub name: String,
    pub parts: Vec<ContentPart>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterialImage {
    pub name: String,
    pub data: Vec<u8>,
}

/// Everything about a request, with the real names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Material {
    pub reading: AiReading,
    /// What the user wants to pay attention to, per skill.
    pub additions: Vec<(&'static str, String)>,
    /// In the order of the evidence.
    pub contents: Vec<EvidenceContent>,
    pub images: Vec<MaterialImage>,
    /// What could not be read.
    pub names_only: Vec<String>,
}

/// A question of which the names were replaced, and that fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiQuestion {
    pub text: String,
    /// How many of the images go along, from the first.
    pub images: usize,
    pub counts: SentCounts,
}

/// Earlier evaluations and feedback go without their text when there is no room.
struct Shortenable {
    full: String,
    short: String,
    is_short: bool,
}

impl Shortenable {
    fn new(text: impl Fn(&dyn Fn(&[TextBlock]) -> String) -> String) -> Self {
        Self {
            full: text(&|blocks| or(plain_text(blocks), "(geen tekst)")),
            short: text(&|_| LEFT_OUT.into()),
            is_short: false,
        }
    }

    fn text(&self) -> &str {
        if self.is_short {
            &self.short
        } else {
            &self.full
        }
    }
}

struct Section {
    core: String,
    /// The newest first, like the feedback.
    earlier: Vec<Shortenable>,
    evidence: String,
    feedback: Vec<Shortenable>,
}

impl Section {
    fn new(skill: &AiSkill, addition: Option<&str>) -> Self {
        let evidence = if skill.evidence.is_empty() {
            "Bewijsstukken die de student bij deze vaardigheid noemt: geen.".into()
        } else {
            let lines: Vec<String> = skill.evidence.iter().map(evidence_line).collect();
            format!(
                "Bewijsstukken die de student bij deze vaardigheid noemt (de inhoud staat \
                 verderop):\n{}",
                lines.join("\n")
            )
        };
        let talks = skill.talks.iter();
        let talks = talks.map(|talk| {
            let mut evidence = skill.evidence.iter();
            let evidence = evidence.find(|named| named.id == talk.evidence_id);
            let name = evidence.map_or("een bewijsstuk", |named| &named.name);
            Shortenable::new(|text| talk_text(talk, name, text))
        });
        let earlier = skill.earlier.iter();
        Self {
            core: core(skill, addition),
            earlier: earlier
                .map(|one| Shortenable::new(|text| earlier_text(one, text)))
                .collect(),
            evidence,
            feedback: talks.collect(),
        }
    }

    fn text(&self) -> String {
        let list = |texts: &[Shortenable]| {
            let texts: Vec<&str> = texts.iter().map(Shortenable::text).collect();
            texts.join("\n")
        };
        let earlier = if self.earlier.is_empty() {
            "Eerdere evaluaties van deze vaardigheid dit semester: geen.".into()
        } else {
            format!(
                "Eerdere evaluaties van deze vaardigheid dit semester (nieuwste eerst):\n{}",
                list(&self.earlier)
            )
        };
        let mut parts = vec![self.core.clone(), earlier, self.evidence.clone()];
        if !self.feedback.is_empty() {
            parts.push(format!(
                "Feedbackvragen, opmerkingen en reacties op deze bewijsstukken:\n{}",
                list(&self.feedback)
            ));
        }
        parts.join("\n\n")
    }
}

impl Material {
    /// Within `tokens`, together with the instruction and the answer. What does not fit is left
    /// out in this order: images, from the last; the contents of the evidence; the texts of the
    /// oldest earlier evaluations and feedback.
    pub fn question(
        &self,
        names: &NameReplacements,
        instruction: &str,
        tokens: usize,
    ) -> AiQuestion {
        let skills = &self.reading.skills;
        let codes: Vec<&str> = skills.iter().map(|skill| skill.skill.code).collect();
        let last = format!(
            "Geef nu per vaardigheid ({}) het overzicht.\n\n{ANSWER_FORMAT}",
            codes.join(", ")
        );
        let answer = ANSWER_TOKENS + ANSWER_TOKENS_PER_SKILL * skills.len();
        let limit = tokens.saturating_sub(answer) * LETTERS_PER_TOKEN;
        let limit = limit.saturating_sub(length(instruction) + length(&last) + 4);

        let head = self.head();
        let sections = skills.iter().map(|skill| {
            let mut additions = self.additions.iter();
            let addition = additions.find(|(code, _)| *code == skill.skill.code);
            Section::new(skill, addition.map(|(_, text)| &**text))
        });
        let mut sections: Vec<Section> = sections.collect();
        let known = |sections: &[Section]| {
            let texts = sections.iter().map(Section::text);
            let texts: Vec<String> = [head.clone()].into_iter().chain(texts).collect();
            replace_names(&texts.join("\n\n"), names)
        };
        let mut fixed = known(&sections);

        let image_letters = TOKENS_PER_IMAGE * LETTERS_PER_TOKEN;
        let mut images = self.images.len();
        let mut contents = self.contents(names, images);
        while images > 0 {
            let letters = contents
                .iter()
                .map(|(name, text)| length(name) + length(text) + 20);
            let letters = letters.sum::<usize>() + SPARE_LETTERS;
            if length(&fixed) + letters + images * image_letters <= limit {
                break;
            }
            images -= 1;
            contents = self.contents(names, images);
        }
        let mut shortened = 0;
        if length(&fixed) + images * image_letters + SPARE_LETTERS > limit {
            for (section, is_feedback, place) in oldest_first(&sections) {
                if length(&fixed) + SPARE_LETTERS <= limit {
                    break;
                }
                let section = &mut sections[section];
                let texts = if is_feedback {
                    &mut section.feedback
                } else {
                    &mut section.earlier
                };
                texts[place].is_short = true;
                shortened += 1;
                fixed = known(&sections);
            }
        }
        let taken = length(&fixed) + images * image_letters + SPARE_LETTERS;
        let (shown, cut) = self.fitted(&contents, limit.saturating_sub(taken));

        let mut parts = vec![fixed];
        if !shown.is_empty() {
            let shown = shown.join("\n\n");
            parts.push(format!("# Inhoud van de bewijsstukken\n\n{shown}"));
        }
        if !cut.is_empty() {
            let names = cut.join(", ");
            parts.push(format!(
                "Van deze bewijsstukken past de inhoud niet; alleen de naam: {names}"
            ));
        }
        let mut dropped = self.images[images..].iter().map(|image| &*image.name);
        if images < self.images.len() {
            let dropped: Vec<&str> = dropped.by_ref().rev().collect();
            let dropped = replace_names(&dropped.join(", "), names);
            parts.push(format!(
                "Deze afbeeldingen zijn niet meegestuurd (te weinig ruimte): {dropped}"
            ));
        }
        parts.push(last);
        let names_only = self.names_only.iter();
        AiQuestion {
            text: parts.join("\n\n"),
            images,
            counts: SentCounts {
                cut: cut.len(),
                names_only: names_only.map(|name| replace_names(name, names)).collect(),
                images,
                images_dropped: self.images.len() - images,
                shortened,
                ..self.reading.counts()
            },
        }
    }

    fn head(&self) -> String {
        let reading = &self.reading;
        let submitted = reading.submitted.map_or("onbekend".into(), date_text);
        let first = format!(
            "Evaluatieverzoek \"{}\" van {}, ingediend {submitted}.",
            reading.title, reading.student
        );
        let general = reading.general.iter().map(|message| {
            format!(
                "Algemene toelichting bij de evaluatie, door {} ({}):\n{}",
                message.author,
                message.role,
                plain_text(&message.text)
            )
        });
        let lines: Vec<String> = [first].into_iter().chain(general).collect();
        lines.join("\n")
    }

    /// Per piece of evidence its name and its text, when this many images go along.
    fn contents(&self, names: &NameReplacements, images: usize) -> Vec<(String, String)> {
        let mut number = 0;
        let contents = self.contents.iter().map(|content| {
            let parts = content.parts.iter().map(|part| match part {
                ContentPart::Text(text) => text.clone(),
                ContentPart::Image(file) => {
                    number += 1;
                    if number <= images {
                        format!("[afbeelding {file}: meegestuurd als afbeelding {number}]")
                    } else {
                        format!("[afbeelding {file}: niet meegestuurd, te weinig ruimte]")
                    }
                }
            });
            let text = or(parts.collect::<Vec<_>>().join("\n"), "(geen inhoud)");
            (
                replace_names(&content.name, names),
                replace_names(&text, names),
            )
        });
        contents.collect()
    }

    /// Everything gets the same room. Second are the names of what does not fit at all.
    fn fitted(&self, contents: &[(String, String)], room: usize) -> (Vec<String>, Vec<String>) {
        let room_each = room / contents.len().max(1);
        let (mut shown, mut cut) = (Vec::new(), Vec::new());
        let mut left = room;
        for ((name, text), content) in contents.iter().zip(&self.contents) {
            if left == 0 {
                cut.push(name.clone());
                continue;
            }
            let mut text = text.clone();
            if length(&text) > room_each && contents.len() > 1 {
                text = first_letters(&text, room_each.max(LEAST_LETTERS));
                text += " […ingekort]";
            }
            let text = first_letters(&text, left);
            left -= length(&text);
            let named = |skill: &&AiSkill| skill.evidence.iter().any(|e| e.name == content.name);
            let skills = self.reading.skills.iter().filter(named);
            let skills: Vec<&str> = skills.map(|skill| skill.skill.code).collect();
            shown.push(format!("### {name} (bij {})\n{text}", skills.join(", ")));
        }
        (shown, cut)
    }
}

/// The section, whether it is feedback, and the place in there.
fn oldest_first(sections: &[Section]) -> Vec<(usize, bool, usize)> {
    let texts = sections.iter().enumerate().flat_map(|(number, section)| {
        let earlier = (0..section.earlier.len()).map(move |place| (number, false, place));
        let feedback = (0..section.feedback.len()).map(move |place| (number, true, place));
        earlier.chain(feedback)
    });
    let mut texts: Vec<_> = texts.collect();
    texts.sort_by_key(|(section, is_feedback, place)| Reverse((*place, *section, *is_feedback)));
    texts
}

fn length(text: &str) -> usize {
    text.chars().count()
}

fn first_letters(text: &str, count: usize) -> String {
    text.chars().take(count).collect()
}

fn or(text: String, otherwise: &str) -> String {
    if text.trim().is_empty() {
        otherwise.into()
    } else {
        text
    }
}

fn core(skill: &AiSkill, addition: Option<&str>) -> String {
    let Skill {
        code,
        name,
        category,
    } = skill.skill;
    let assessor = match category {
        Category::Product => "gildemeester",
        Category::Social | Category::Personal => "coach",
    };
    let level = |level: Option<u8>, none: &str| level.map_or(none.into(), |l| l.to_string());
    let mut parts = vec![
        format!("## Vaardigheid {code} ({name})"),
        format!(
            "Beoordeeld door: {assessor}. Hoogste behaalde niveau tot nu toe: {}. De student \
             vraagt niveau: {}.",
            level(skill.current, "nog geen"),
            level(skill.claimed, "niet aangegeven")
        ),
        format!(
            "Zelfevaluatie van de student:\n{}",
            or(plain_text(&skill.text), "(geen tekst)")
        ),
        format!("LEF-teksten (de maatstaf):\n{}", lef_texts(code)),
    ];
    if let Some(addition) = addition {
        parts.push(format!(
            "Waar de beoordelaar bij {code} in het bijzonder op wil letten:\n{addition}"
        ));
    }
    parts.join("\n\n")
}

fn lef_texts(code: &str) -> String {
    let intro = skill_intro(code);
    let intro = (!intro.is_empty()).then(|| format!("Over de vaardigheid:\n{intro}"));
    let levels = (1..=4).filter_map(|level| {
        let text = level_text(code, level)?;
        let title = &text.title;
        Some(format!(
            "Niveau {level} – {title}:\n{}",
            plain_text(&text.text)
        ))
    });
    let parts: Vec<String> = intro.into_iter().chain(levels).collect();
    parts.join("\n\n")
}

fn evidence_line(evidence: &NamedEvidence) -> String {
    let kind = evidence.kind.map_or("onbekend", |kind| kind.text());
    let created = evidence.created.map_or("onbekend".into(), date_text);
    let mut line = format!("- {} ({kind}, toegevoegd {created})", evidence.name);
    if !evidence.used_before.is_empty() {
        let uses = evidence.used_before.iter();
        let uses = uses.map(|(title, day)| format!("evaluatie '{title}' van {}", date_text(*day)));
        line += "; ook genoemd bij ";
        line += &uses.collect::<Vec<_>>().join(", ");
    }
    if let Some(day) = evidence.changed_after {
        line += &format!("; gewijzigd na die evaluatie, op {}", date_text(day));
    }
    line
}

fn earlier_text(earlier: &EarlierEvaluation, text: &dyn Fn(&[TextBlock]) -> String) -> String {
    let level = |message: &Message| match &message.level {
        Some(level) => format!("niveau {level}"),
        None => "niet aangegeven".into(),
    };
    let given = |message: &Message| {
        format!(
            "{} op {} door {} ({}): {}",
            level(message),
            message.date.map_or("onbekend".into(), date_text),
            message.author,
            message.role,
            text(&message.text)
        )
    };
    if earlier.request.is_none() {
        let given = earlier.assessments.iter().map(given);
        let lines = given.map(|given| format!("- Beoordeling zonder evaluatieverzoek, {given}"));
        return lines.collect::<Vec<_>>().join("\n");
    }
    let status = match earlier.status {
        "" => String::new(),
        status => format!(" ({status})"),
    };
    let day = date_text(earlier.day);
    let mut lines = vec![format!(
        "- Evaluatie \"{}\" van {day}{status}:",
        earlier.title
    )];
    if let Some(own) = &earlier.own {
        lines.push(format!(
            "  Zelfevaluatie (de student vroeg {}): {}",
            level(own),
            text(&own.text)
        ));
    }
    let named: Vec<&str> = earlier.evidence.iter().map(|(_, name)| &**name).collect();
    lines.push(format!(
        "  Bewijsstukken die de student toen noemde: {}.",
        or(named.join(", "), "geen")
    ));
    if earlier.assessments.is_empty() {
        lines.push("  Beoordeling: nog geen.".into());
    }
    let given = earlier.assessments.iter().map(given);
    lines.extend(given.map(|given| format!("  Beoordeling, {given}")));
    lines.join("\n")
}

fn talk_text(talk: &Talk, evidence: &str, text: &dyn Fn(&[TextBlock]) -> String) -> String {
    let message = &talk.message;
    let (kind, role) = if talk.is_request {
        ("Feedbackvraag", String::new())
    } else {
        ("Opmerking", format!(" ({})", message.role.text()))
    };
    let version = message.version;
    let version = version.map_or(String::new(), |version| format!(", bij versie {version}"));
    let first = format!(
        "- {kind} bij {evidence} van {}{role}{version}: {}",
        message.author,
        text(&message.text)
    );
    let replies = talk.replies.iter().map(|reply| {
        format!(
            "  - Reactie van {} ({}): {}",
            reply.author,
            reply.role.text(),
            text(&reply.text)
        )
    });
    let lines: Vec<String> = [first].into_iter().chain(replies).collect();
    lines.join("\n")
}

/// The texts per code that are an overview, in the order of the skills. Empty when the answer is
/// not usable.
pub fn checked_answer(skills: &[Skill], found: &[(String, String)]) -> Vec<SavedSkill> {
    let checked = skills.iter().filter_map(|skill| {
        let mut texts = found.iter().filter(|(code, _)| code == skill.code);
        let (_, text) = texts.find(|(_, text)| is_overview(skill, text))?;
        Some(SavedSkill {
            code: skill.code.into(),
            name: skill.name.into(),
            text: SavedText::Overview(text.trim().into()),
        })
    });
    checked.collect()
}

/// More than the code and the name: "## RE" and "**Reflecteren**" say nothing.
fn is_overview(skill: &Skill, text: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        let words = text.split(|c: char| !c.is_alphanumeric());
        let words = words.filter(|word| !word.is_empty());
        words.map(str::to_lowercase).collect()
    };
    let known = words(&format!("{} {}", skill.code, skill.name));
    words(text).iter().any(|word| !known.contains(word))
}

/// A small invented evaluation, to try a model.
pub fn trial_question() -> String {
    format!(
        "Vaardigheid PL (Plannen). De student vraagt niveau 1.\nZelfevaluatie: Ik heb voor mijn \
         eigen taken in sprint 2 een planning gemaakt en die bijgehouden.\nLEF niveau 1 – Plannen \
         van eigen werk: je maakt een planning voor je eigen werk en houdt die \
         bij.\nBewijsstukken: Planning sprint 2 (bestand).\nGeef het overzicht.\n{ANSWER_FORMAT}"
    )
}

/// What was said after the first question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiMessage {
    pub is_ai: bool,
    pub text: String,
}

impl SavedOverview {
    /// The overview and the questions so far, and then a new question. All without names.
    pub fn conversation(&self, question: &str) -> Vec<AiMessage> {
        let overviews = self.skills.iter().map(|skill| {
            let text = match &skill.text {
                SavedText::Overview(text) => text.clone(),
                SavedText::Advice {
                    level,
                    reasoning,
                    missing,
                    difference,
                    ..
                } => {
                    let difference = match &**difference {
                        "" => String::new(),
                        text => format!("\nVerschil: {text}"),
                    };
                    format!(
                        "Niveau: {level}\nOnderbouwing: {reasoning}\nOntbreekt: \
                         {missing}{difference}"
                    )
                }
            };
            format!("## {} ({})\n{text}", skill.code, skill.name)
        });
        let overview = overviews.collect::<Vec<_>>().join("\n\n");
        let mut messages = vec![AiMessage {
            is_ai: true,
            text: overview,
        }];
        let mut ask = |question: &str| {
            let is_first = messages.len() == 1;
            messages.push(AiMessage {
                is_ai: false,
                text: if is_first {
                    format!("{FOLLOW_UP}\n\n{question}")
                } else {
                    question.into()
                },
            });
        };
        for Turn { sent, .. } in &self.turns {
            ask(sent);
        }
        ask(question);
        // Each answer comes right after its question.
        for (place, turn) in self.turns.iter().enumerate() {
            let answer = AiMessage {
                is_ai: true,
                text: turn.answer.clone(),
            };
            messages.insert(2 + 2 * place, answer);
        }
        messages
    }
}
