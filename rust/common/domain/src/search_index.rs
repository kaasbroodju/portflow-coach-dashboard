//! Every text about the students in pieces, to search on words and on meaning (spec 088, F12 and
//! F13). Each piece has a short context, made from what the dashboard knows, that says where it
//! belongs. The outcome of a search is an order, and never a filter.

mod contexts;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::{
    Kind, KnownPeople, Period, Replacer, Settings, Skill, StoreError, StudentEvidence,
    WrittenEvaluation, local_day, mentions, name_key, plain_text, rich_text,
};
use contexts::Contexts;

/// About 400 tokens.
const PIECE: usize = 1600;
const OVERLAP: usize = 200;
/// An assessment stays whole as long as it can.
const ASSESSMENT: usize = 4000;
/// Reciprocal rank fusion, with the usual constant.
const FUSION: f64 = 60.;

const MODEL: &str = "ai_embedding_model";
const UPDATED: &str = "ai_embedding_updated";
pub const INDEX_MODEL: &str = "bge-m3";

/// A model that only makes vectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexModel {
    pub name: &'static str,
    pub size: &'static str,
}

pub const INDEX_MODELS: [IndexModel; 2] = [
    IndexModel {
        name: INDEX_MODEL,
        size: "1,2 GB",
    },
    IndexModel {
        name: "qwen3-embedding:0.6b",
        size: "0,6 GB",
    },
];

/// Such a model cannot write an answer.
pub fn is_index_model(name: &str) -> bool {
    let base = name.split(':').next().unwrap_or_default();
    base.contains("embed") || base.starts_with("bge-")
}

pub fn index_model(settings: &(impl Settings + ?Sized)) -> String {
    let model = settings.setting(MODEL);
    let model = model.filter(|model| !model.trim().is_empty());
    model.unwrap_or_else(|| INDEX_MODEL.into())
}

pub fn save_index_model(
    settings: &(impl Settings + ?Sized),
    model: &str,
) -> Result<(), StoreError> {
    settings.set_setting(MODEL, model)
}

/// When the whole index was last brought up to date.
pub fn index_updated(settings: &(impl Settings + ?Sized)) -> Option<Timestamp> {
    settings.setting(UPDATED)?.parse().ok()
}

pub fn save_index_updated(
    settings: &(impl Settings + ?Sized),
    now: Timestamp,
) -> Result<(), StoreError> {
    settings.set_setting(UPDATED, &now.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Evidence,
    SelfEvaluation,
    Assessment,
    Feedback,
}

impl Source {
    /// As it is stored.
    pub fn key(self) -> &'static str {
        match self {
            Self::Evidence => "evidence",
            Self::SelfEvaluation => "self",
            Self::Assessment => "assessment",
            Self::Feedback => "feedback",
        }
    }
}

/// A part of a text. The names of people are replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub student: i64,
    /// The number that the questions use: E12-RE, L7, B3-45 or F8.
    pub item: String,
    pub source: Source,
    pub part: u32,
    pub context: String,
    pub text: String,
}

/// What is stored about one student.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndexedStudent {
    pub id: i64,
    pub name: String,
    /// The oldest first.
    pub evaluations: Vec<WrittenEvaluation>,
    pub evidence: StudentEvidence,
}

/// Everything that the index is made from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndexSource {
    pub people: KnownPeople,
    pub students: Vec<IndexedStudent>,
    /// The requests in which the part of the user is still to do.
    pub waiting: HashSet<i64>,
}

/// The content of a piece of evidence, as it was read in Portflow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadEvidence {
    pub student: i64,
    pub evidence: i64,
    /// The moment of its last change.
    pub version: String,
    /// Empty when nothing in it can be read.
    pub text: String,
}

/// How many pieces there are, and how many have a vector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IndexCounts {
    pub ready: u32,
    pub total: u32,
}

pub trait IndexStore: Settings {
    fn index_source(&self) -> Result<IndexSource, StoreError>;
    fn read_evidence(&self) -> Result<Vec<ReadEvidence>, StoreError>;
    fn save_read_evidence(&self, read: &ReadEvidence) -> Result<(), StoreError>;
    fn forget_read_evidence(&self, evidence: &[(i64, i64)]) -> Result<(), StoreError>;
    /// Makes the stored pieces equal to these. What stays the same keeps its vector.
    fn save_pieces(&self, pieces: &[Piece]) -> Result<(), StoreError>;
    /// The id and the text of every piece that has no vector of this model.
    fn without_vector(&self, model: &str) -> Result<Vec<(i64, String)>, StoreError>;
    fn save_vectors(&self, model: &str, vectors: &[(i64, Vec<f32>)]) -> Result<(), StoreError>;
    fn forget_vectors(&self) -> Result<(), StoreError>;
    fn index_counts(&self, model: &str) -> Result<IndexCounts, StoreError>;
}

/// An evaluation of one skill: what the student wrote, and the assessments.
struct Evaluated<'a> {
    item: String,
    request: Option<i64>,
    skill: &'a str,
    title: &'a str,
    day: &'a str,
    text: String,
    /// The evidence that the student names.
    named: Vec<(i64, String)>,
    /// The ones of the user first.
    given: Vec<String>,
    is_of_user: bool,
}

impl IndexedStudent {
    fn evaluated(&self, user: Option<&str>) -> Vec<Evaluated<'_>> {
        let user = user.map(name_key);
        let mut all: Vec<Evaluated> = Vec::new();
        for written in &self.evaluations {
            let evaluation = &written.evaluation;
            let item = match evaluation.request_id {
                Some(request) => format!("E{request}-{}", evaluation.skill),
                None => format!("L{}", evaluation.id),
            };
            let place = all.iter().position(|known| known.item == item);
            let place = place.unwrap_or_else(|| {
                all.push(Evaluated {
                    item,
                    request: evaluation.request_id,
                    skill: &evaluation.skill,
                    title: evaluation.request_title.as_deref().unwrap_or_default(),
                    day: "",
                    text: String::new(),
                    named: Vec::new(),
                    given: Vec::new(),
                    is_of_user: false,
                });
                all.len() - 1
            });
            let known = &mut all[place];
            let text = plain_text(&rich_text(&written.text));
            if evaluation.kind == Kind::SelfEvaluation {
                if known.day.is_empty() {
                    known.day = &evaluation.date;
                }
                if known.text.is_empty() {
                    known.named = mentions([&*written.text]);
                    known.text = text;
                }
                continue;
            }
            known.day = &evaluation.date;
            let assessor = evaluation.assessor.as_deref().map(name_key);
            if user.is_some() && assessor == user {
                known.given.insert(0, text);
                known.is_of_user = true;
            } else {
                known.given.push(text);
            }
        }
        all
    }

    /// Every piece of evidence of this skill that was added or changed in the semester of the
    /// evaluation, and not added after it.
    fn of_evaluation(
        &self,
        evaluated: &Evaluated,
        period: Option<Period>,
        zone: &TimeZone,
    ) -> Vec<i64> {
        let day: Option<Date> = evaluated.day.get(..10).and_then(|day| day.parse().ok());
        let period = day.map(|day| {
            let saved = period.filter(|period| period.start <= day && day <= period.end);
            saved.unwrap_or_else(|| Period::running_semester(day))
        });
        let items = self.evidence.items.iter().filter(|item| {
            if evaluated.named.iter().any(|(id, _)| *id == item.id) {
                return true;
            }
            let created = local_day(&item.created_at, zone);
            let in_period = [created, local_day(&item.updated_at, zone)]
                .into_iter()
                .flatten()
                .any(|day| period.is_some_and(|period| period.start <= day && day <= period.end));
            let is_later = created.is_some_and(|created| day.is_some_and(|day| created > day));
            item.skills.iter().any(|code| code == evaluated.skill) && in_period && !is_later
        });
        items.map(|item| item.id).collect()
    }
}

impl IndexSource {
    /// The evaluations of the user: assessed, or still to do. An evaluation of every skill is the
    /// end of a semester, and is left out.
    fn of_user<'a>(&self, student: &'a IndexedStudent, skills: &[Skill]) -> Vec<Evaluated<'a>> {
        let mut all = student.evaluated(self.people.user.as_deref());
        let mut codes: HashMap<i64, HashSet<&str>> = HashMap::new();
        for evaluated in &all {
            if let Some(request) = evaluated.request
                && skills.iter().any(|skill| skill.code == evaluated.skill)
            {
                codes.entry(request).or_default().insert(evaluated.skill);
            }
        }
        all.retain(|evaluated| {
            evaluated.request.is_some_and(|request| {
                let is_whole = codes
                    .get(&request)
                    .is_some_and(|codes| codes.len() >= skills.len());
                (evaluated.is_of_user || self.waiting.contains(&request)) && !is_whole
            })
        });
        all
    }

    /// The students of whom the list of evidence has to be fetched: a request still waits for the
    /// user, or it was never fetched. `all` is everyone with an evaluation of the user.
    pub fn to_fetch(&self, skills: &[Skill], all: bool) -> Vec<i64> {
        let students = self.students.iter().filter(|student| {
            let of_user = self.of_user(student, skills);
            let waits = of_user.iter().any(|evaluated| !evaluated.is_of_user);
            !of_user.is_empty() && (all || waits || student.evidence.fetched.is_none())
        });
        students.map(|student| student.id).collect()
    }

    /// The evidence whose content belongs in the index, with the moment of its last change. Of
    /// other evidence only the name does: reading everything would ask too much of Portflow.
    pub fn to_read(
        &self,
        skills: &[Skill],
        period: Option<Period>,
        zone: &TimeZone,
    ) -> Vec<(i64, i64, String)> {
        let mut found = Vec::new();
        for student in &self.students {
            let wanted = self.of_user(student, skills);
            let wanted = wanted
                .iter()
                .flat_map(|evaluated| student.of_evaluation(evaluated, period, zone));
            let wanted: HashSet<i64> = wanted.collect();
            let items = student.evidence.items.iter();
            let items = items.filter(|item| wanted.contains(&item.id));
            found.extend(items.map(|item| (student.id, item.id, item.updated_at.clone())));
        }
        found
    }

    /// Without the numbers of `for_ai`: a new person would change those, and so many pieces.
    fn names(&self, student: &str) -> Replacer {
        let mut names = self.people.for_ai(student);
        for (_, stands_for) in &mut names {
            let end = |letter: char| letter == ' ' || letter.is_ascii_digit();
            stands_for.truncate(stands_for.trim_end_matches(end).len());
        }
        Replacer::new(&names)
    }

    pub fn pieces(&self, skills: &[Skill], read: &[ReadEvidence]) -> Vec<Piece> {
        let read = read.iter().filter(|read| !read.text.is_empty());
        let read: HashMap<(i64, i64), &str> = read
            .map(|read| ((read.student, read.evidence), &*read.text))
            .collect();
        let mut pieces = Vec::new();
        for student in &self.students {
            let names = self.names(&student.name);
            let mut add = |item: &str, source, context: &str, texts: Vec<String>| {
                let context = names.replace(context);
                pieces.extend((0..).zip(&texts).map(|(part, text)| Piece {
                    student: student.id,
                    item: item.into(),
                    source,
                    part,
                    context: context.clone(),
                    text: names.replace(text),
                }));
            };
            let evaluated = student.evaluated(self.people.user.as_deref());
            let contexts = Contexts {
                skills,
                student,
                evaluated: &evaluated,
            };
            for one in &evaluated {
                let context = contexts.self_evaluation(one);
                let texts = in_pieces(&one.text, PIECE);
                add(&one.item, Source::SelfEvaluation, &context, texts);
                let texts = one
                    .given
                    .iter()
                    .flat_map(|text| in_pieces(text, ASSESSMENT));
                let context = contexts.assessment(one);
                add(&one.item, Source::Assessment, &context, texts.collect());
            }
            for item in &student.evidence.items {
                let text = match read.get(&(student.id, item.id)) {
                    Some(text) => &format!("{}\n\n{text}", item.name),
                    None => &item.name,
                };
                let number = format!("B{}-{}", student.id, item.id);
                let texts = in_pieces(text, PIECE);
                add(&number, Source::Evidence, &contexts.evidence(item), texts);
            }
            for comment in &student.evidence.comments {
                let texts = in_pieces(&plain_text(&rich_text(&comment.text)), PIECE);
                let (number, context) = (format!("F{}", comment.id), contexts.comment(comment));
                add(&number, Source::Feedback, &context, texts);
            }
        }
        pieces
    }
}

/// Cut between paragraphs where that can. A long paragraph is cut with some overlap.
fn in_pieces(text: &str, size: usize) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut piece = String::new();
    let paragraphs = text.split("\n\n").map(str::trim);
    for paragraph in paragraphs.filter(|paragraph| !paragraph.is_empty()) {
        let mut letters: Vec<char> = paragraph.chars().collect();
        while letters.len() > size {
            if !piece.is_empty() {
                pieces.push(std::mem::take(&mut piece));
            }
            pieces.push(letters[..size].iter().collect());
            letters.drain(..size - OVERLAP);
        }
        if !piece.is_empty() {
            if piece.chars().count() + letters.len() + 2 > size {
                pieces.push(std::mem::take(&mut piece));
            } else {
                piece += "\n\n";
            }
        }
        piece.extend(letters);
    }
    if !piece.is_empty() {
        pieces.push(piece);
    }
    pieces
}

/// One order out of two, each with the best first. What is in neither is unknown here, and not
/// unfit. An item counts with its best piece.
pub fn joined_order(orders: [Vec<String>; 2]) -> Vec<String> {
    let mut scores: Vec<(String, f64)> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for order in orders {
        let mut seen = HashSet::new();
        for item in order {
            if !seen.insert(item.clone()) {
                continue;
            }
            let score = 1. / (FUSION + seen.len() as f64);
            let place = *places.entry(item.clone()).or_insert(scores.len());
            match scores.get_mut(place) {
                Some((_, known)) => *known += score,
                None => scores.push((item, score)),
            }
        }
    }
    scores.sort_by(|(_, one), (_, other)| other.total_cmp(one));
    scores.into_iter().map(|(item, _)| item).collect()
}
