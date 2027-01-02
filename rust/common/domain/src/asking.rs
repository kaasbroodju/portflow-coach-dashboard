//! The questions of the user about their data, as they are kept and shown (spec 088).

mod answer;
mod cards;
mod steps;
#[cfg(test)]
mod tests;

pub use answer::shown_answer;
pub use cards::{
    Card, CardContent, EvaluationCard, EvidenceCard, EvidenceTalk, OwnText, Said, Shown,
    found_lines, show,
};
pub use steps::{SearchStep, StepText, busy_text};

use jiff::tz::TimeZone;
use jiff::{Timestamp, civil::Date};

use crate::{
    EvaluationStore, SearchedNote, Settings, StoreError, ThemeProposal, WrittenEvaluation,
    date_text, moment,
};

/// So many earlier questions go along with the next one (F2).
const EARLIER: usize = 4;
const TITLE: usize = 70;

/// A conversation in the list (F11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskingTalk {
    pub id: i64,
    /// The first question.
    pub title: String,
    /// In UTC.
    pub used_at: String,
}

impl AskingTalk {
    /// The time when that was today, and else the day.
    pub fn when(&self, today: Date, zone: &TimeZone) -> String {
        let Some(at) = moment(&self.used_at) else {
            return String::new();
        };
        let at = zone.to_datetime(at);
        if at.date() == today {
            at.strftime("%H:%M").to_string()
        } else {
            date_text(at.date())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionState {
    Running,
    Done,
    Stopped,
    Failed,
}

/// Why a result belongs to the answer: the model read the whole text (F7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fit {
    /// False when the model doubts.
    pub is_sure: bool,
    /// Literally from the text, or empty.
    pub quote: String,
    pub criterion: String,
}

/// Only the number is kept: the text comes from the other tables (F5, F11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundResult {
    /// Such as "E12-RE" or "N4".
    pub number: String,
    /// None when the answer only names it.
    pub fit: Option<Fit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedQuestion {
    pub id: i64,
    pub talk: i64,
    pub question: String,
    pub state: QuestionState,
    /// As the model wrote it.
    pub answer: String,
    /// For the user.
    pub problem: String,
    pub steps: Vec<SearchStep>,
    pub found: Vec<FoundResult>,
    /// Themes that the AI proposes (spec 089, F5).
    pub proposals: Vec<ThemeProposal>,
}

impl AskedQuestion {
    /// The questions that go along with the next one.
    pub fn earlier(questions: &[Self], before: i64) -> Vec<&Self> {
        let counts =
            |question: &&Self| question.id < before && question.state != QuestionState::Failed;
        let counting: Vec<&Self> = questions.iter().filter(counts).collect();
        counting[counting.len().saturating_sub(EARLIER)..].into()
    }

    /// What was and was not looked at (F6). The dashboard says it, not the model.
    pub fn scope(&self) -> Vec<String> {
        steps::scope(&self.steps, self.state)
    }

    /// The criterion of the texts that were read one by one.
    pub fn criterion(&self) -> Option<&str> {
        let mut fits = self.found.iter().filter_map(|found| found.fit.as_ref());
        fits.next().map(|fit| &*fit.criterion)
    }
}

/// What is changed while a question is being answered, and after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionEnd {
    pub state: QuestionState,
    pub answer: String,
    pub problem: String,
    pub seconds: u64,
}

/// The title of a conversation.
pub fn talk_title(question: &str) -> String {
    let title = question.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some((end, _)) = title.char_indices().nth(TITLE) else {
        return title;
    };
    let short = &title[..end];
    let short = short.rsplit_once(' ').map_or(short, |(whole, _)| whole);
    format!("{short}…")
}

/// How long it still takes, in words for the user.
pub fn estimate(seconds: f64) -> String {
    let minutes = (seconds / 60.).round();
    if minutes < 1. {
        "minder dan een minuut".into()
    } else if minutes < 90. {
        let unit = if minutes < 2. { "minuut" } else { "minuten" };
        format!("ongeveer {minutes} {unit}")
    } else {
        let hours = format!("{:.1}", minutes / 60.).replace('.', ",");
        let hours = hours.strip_suffix(",0").unwrap_or(&hours);
        format!("ongeveer {hours} uur")
    }
}

/// A student on a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudentLine {
    pub name: String,
    pub semester: Option<u8>,
    pub squad: Option<String>,
    pub coach: Option<String>,
}

impl StudentLine {
    /// "semester 3 · Horizon · coach Marieke Ploeg"
    pub fn about(&self) -> String {
        let parts = [
            self.semester.map(|semester| format!("semester {semester}")),
            self.squad.clone(),
            self.coach.as_ref().map(|coach| format!("coach {coach}")),
        ];
        parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }
}

pub trait AskingStore: Settings {
    /// The last used first.
    fn asking_talks(&self) -> Result<Vec<AskingTalk>, StoreError>;
    /// The oldest first.
    fn questions(&self, talk: i64) -> Result<Vec<AskedQuestion>, StoreError>;
    /// In a new conversation when there is none yet. The ids of the conversation and the question.
    fn add_question(
        &self,
        talk: Option<i64>,
        question: &str,
        model: &str,
        now: Timestamp,
    ) -> Result<(i64, i64), StoreError>;
    fn save_progress(
        &self,
        question: i64,
        steps: &[SearchStep],
        found: &[FoundResult],
        proposals: &[ThemeProposal],
    ) -> Result<(), StoreError>;
    fn end_question(&self, question: i64, end: &QuestionEnd) -> Result<(), StoreError>;
    /// The questions that were running when the dashboard closed.
    fn close_unfinished(&self) -> Result<(), StoreError>;
    /// With its questions.
    fn delete_talk(&self, talk: i64) -> Result<(), StoreError>;
}

/// What the cards show.
pub trait CardStore: EvaluationStore {
    /// An evaluation that belongs to no request, and its student.
    fn loose_evaluation(&self, id: i64) -> Result<Option<(i64, WrittenEvaluation)>, StoreError>;
    /// The student and the evidence of a remark.
    fn place_of_comment(&self, id: i64) -> Result<Option<(i64, i64)>, StoreError>;
    /// Also when notes are turned off.
    fn note(&self, id: i64) -> Result<Option<SearchedNote>, StoreError>;
    fn student_line(&self, id: i64) -> Result<Option<StudentLine>, StoreError>;
}
