//! Where a text belongs, in at most about 100 tokens so that the text itself stays the main thing.
//! Student, date, level and assessor are not in it: the dashboard filters on those exactly.

use super::{Evaluated, IndexedStudent};
use crate::evidence::REQUEST;
use crate::{Evidence, EvidenceComment, FeedbackRole, Skill, name_key, plain_text, rich_text};

const LONGEST: usize = 400;

pub struct Contexts<'a> {
    pub skills: &'a [Skill],
    pub student: &'a IndexedStudent,
    pub evaluated: &'a [Evaluated<'a>],
}

/// At the end of a word.
pub fn cut(text: &str, size: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some((end, _)) = text.char_indices().nth(size) else {
        return text;
    };
    let start = &text[..end];
    let start = start.rsplit_once(' ').map_or(start, |(start, _)| start);
    format!("{start}…")
}

fn quote(text: &str, size: usize) -> String {
    format!("\"{}\"", cut(text, size))
}

fn joined(parts: impl IntoIterator<Item = String>) -> String {
    let parts = parts.into_iter().filter(|part| !part.is_empty());
    cut(&parts.collect::<Vec<_>>().join(" "), LONGEST)
}

/// "Beoordeling: ", with the start of the text, or nothing without a text.
fn about(what: &str, text: &str, size: usize) -> String {
    if text.is_empty() {
        return String::new();
    }
    format!("{what}: {}", quote(text, size))
}

impl Contexts<'_> {
    fn of_skills<'a>(&self, codes: impl IntoIterator<Item = &'a str>) -> String {
        let codes = codes.into_iter();
        let skills = codes.filter_map(|code| self.skills.iter().find(|skill| skill.code == code));
        let skills: Vec<String> = skills
            .map(|skill| format!("{} ({})", skill.code, skill.name))
            .collect();
        match skills.len() {
            0 => String::new(),
            1 => format!("Vaardigheid {}.", skills[0]),
            _ => format!("Vaardigheden {}.", skills.join(", ")),
        }
    }

    pub fn self_evaluation(&self, one: &Evaluated) -> String {
        let names = one.named.iter().take(3);
        let names = names.map(|(_, name)| quote(name.trim_start_matches('@'), 40));
        let names = names.collect::<Vec<_>>().join(", ");
        joined([
            title("Zelfevaluatie", one),
            self.of_skills([one.skill]),
            if names.is_empty() {
                String::new()
            } else {
                format!("Bewijsstukken: {names}.")
            },
            about("Beoordeling", given(one), 120),
        ])
    }

    pub fn assessment(&self, one: &Evaluated) -> String {
        joined([
            title("Beoordeling", one),
            self.of_skills([one.skill]),
            about("De student schreef", &one.text, 160),
        ])
    }

    pub fn evidence(&self, item: &Evidence) -> String {
        let names_it = |one: &&Evaluated| one.named.iter().any(|(id, _)| *id == item.id);
        let named: Vec<&Evaluated> = self.evaluated.iter().filter(names_it).collect();
        let last = &named[named.len().saturating_sub(2)..];
        let titles = last.iter().filter(|one| !one.title.is_empty());
        let titles: Vec<String> = titles.map(|one| quote(one.title, 40)).collect();
        let mut assessment = named.iter().rev().map(|one| given(one));
        let assessment = assessment.find(|text| !text.is_empty());
        let kind = item.kind().text();
        let start = format!("Bewijsstuk {} ({kind}).", quote(&item.name, 60));
        let comments = self.student.evidence.comments.iter().rev();
        let feedback = comments.filter(|comment| comment.evidence_id == item.id);
        let feedback = feedback.map(|comment| (self.role(comment), comment));
        let feedback = feedback.filter(|(role, _)| !matches!(*role, "student" | "medestudent"));
        let feedback = feedback.take(2).map(|(role, comment)| {
            let text = plain_text(&rich_text(&comment.text));
            format!("Feedback van {role}: {}", quote(&text, 100))
        });
        let skills = self.of_skills(item.skills.iter().map(|code| &**code));
        let named = if titles.is_empty() {
            String::new()
        } else {
            format!("Genoemd in {}.", titles.join(", "))
        };
        let end = [
            named,
            about("Beoordeling", assessment.unwrap_or_default(), 80),
        ];
        joined([start, skills].into_iter().chain(feedback).chain(end))
    }

    pub fn comment(&self, comment: &EvidenceComment) -> String {
        let evidence = &self.student.evidence;
        let item = evidence.item(comment.evidence_id);
        let name = item.map_or("onbekend", |item| &item.name);
        let question = evidence
            .comments
            .iter()
            .find(|known| Some(known.id) == comment.parent_id);
        let question = question.map(|question| plain_text(&rich_text(&question.text)));
        let what = match (comment.parent_id, &*comment.kind) {
            (Some(_), _) => "Reactie",
            (None, REQUEST) => "Feedbackvraag",
            _ => "Opmerking",
        };
        let skills = item.into_iter().flat_map(|item| &item.skills);
        let (role, name) = (self.role(comment), quote(name, 60));
        joined([
            format!("{what} van {role} bij bewijsstuk {name}."),
            self.of_skills(skills.map(|code| &**code)),
            about("Antwoord op", &question.unwrap_or_default(), 160),
        ])
    }

    fn role(&self, comment: &EvidenceComment) -> &'static str {
        let is_student = name_key(&comment.author_name) == name_key(&self.student.name);
        match self.student.evidence.role(comment) {
            _ if is_student => "student",
            FeedbackRole::Student => "student",
            FeedbackRole::Other => "begeleider",
            role => role.text(),
        }
    }
}

/// The start of an assessment: the one of the user, if there is one.
fn given<'a>(one: &'a Evaluated) -> &'a str {
    let mut given = one.given.iter().filter(|text| !text.is_empty());
    given.next().map_or("", |text| text)
}

fn title(what: &str, one: &Evaluated) -> String {
    let title = match one.title {
        "" => "een evaluatie",
        title => title,
    };
    format!("{what} bij {}.", quote(title, 60))
}
