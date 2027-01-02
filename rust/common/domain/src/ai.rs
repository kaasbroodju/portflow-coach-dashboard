//! The AI overview of an evaluation: what the AI gets to read, and what is kept of its answers
//! (specs 040, 042, 067, 075).

mod instructions;
mod laptop;
mod question;
mod reading;
#[cfg(test)]
mod testing;
mod work;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use jiff::Timestamp;
use jiff::tz::TimeZone;

pub use instructions::{
    PREVIOUS_INSTRUCTION, additions, asks_for_a_level, extended_instruction, instruction,
    reset_instruction, save_addition, save_instruction, standard_instruction,
};
pub use laptop::{
    LaptopLimits, MaterialSize, OLLAMA_URL, RECOMMENDED_MODEL, TESTED_MODELS, TestedModel,
    default_model, is_model_name, model_label, ollama_url, save_default_model, save_ollama_url,
};
pub use question::{
    AiMessage, AiQuestion, ContentPart, EvidenceContent, Material, MaterialImage, checked_answer,
    trial_question,
};
pub use reading::{AiReading, AiSkill, EarlierEvaluation, NamedEvidence};
pub use work::{AiPhase, AiProgress, AiWork, duration};

use crate::{EvidenceDetail, KnownPeople, NameReplacements, Settings, StoreError};
use crate::{StoredTexts, StudentEvidence};

/// Everything that is stored about the student of a request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiRequest {
    pub id: i64,
    /// Of all requests of the student.
    pub texts: StoredTexts,
    pub evidence: StudentEvidence,
    pub people: KnownPeople,
    pub student: i64,
}

/// How much went to the AI.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SentCounts {
    pub skills: usize,
    pub evidence: usize,
    /// The evidence that consists of files.
    pub files: usize,
    pub earlier: usize,
    pub feedback: usize,
    pub remarks: usize,
    /// Evidence that did not fit.
    pub cut: usize,
    /// Of which only the name went along, because it could not be read.
    pub names_only: Vec<String>,
    pub images: usize,
    pub images_dropped: usize,
    /// Earlier evaluations and feedback without their text.
    pub shortened: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SavedText {
    /// Markdown.
    Overview(String),
    /// From before spec 067, with a level.
    Advice {
        level: String,
        reasoning: String,
        missing: String,
        difference: String,
        /// What the assessor gave.
        own_level: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedSkill {
    pub code: String,
    pub name: String,
    pub text: SavedText,
}

/// A question after the overview, with the answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    /// As the user wrote it.
    pub question: String,
    /// As it went to the AI.
    pub sent: String,
    /// As the AI wrote it.
    pub answer: String,
    /// "9-10-2026 14:05"
    pub date: String,
    pub seconds: Option<i64>,
}

/// The last overview of a request. The texts have no names in them; `names` puts them back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedOverview {
    pub model: String,
    /// "lokaal" or "claude".
    pub service: String,
    /// In UTC.
    pub created_at: String,
    pub seconds: Option<i64>,
    pub skills: Vec<SavedSkill>,
    pub counts: SentCounts,
    /// What went to the AI. None for one of long ago.
    pub prompt: Option<String>,
    pub turns: Vec<Turn>,
    pub names: NameReplacements,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogTopic {
    Ollama,
    Download,
    Trial,
    Overview,
    Question,
    /// A question about the data (spec 088).
    Asking,
    /// The search index.
    Index,
    Themes,
    /// Working ahead (spec 090).
    Ahead,
    Settings,
}

impl LogTopic {
    pub fn text(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama",
            Self::Download => "Downloaden",
            Self::Trial => "Proefvraag",
            Self::Overview => "Overzicht",
            Self::Question => "Vervolgvraag",
            Self::Asking => "Vragen",
            Self::Index => "Zoekindex",
            Self::Themes => "Thema's",
            Self::Ahead => "Vooruit werken",
            Self::Settings => "Instellingen",
        }
    }
}

/// What the dashboard did for the AI, and whether that worked. Without names, content, titles or
/// secrets (spec 042, F6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    pub topic: LogTopic,
    pub is_ok: bool,
    pub text: String,
    /// What the system said.
    pub detail: String,
    /// The same line again only counts.
    pub repeats: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoggedLine {
    /// The last time, in UTC.
    pub at: String,
    pub topic: String,
    pub is_ok: bool,
    pub text: String,
    pub detail: String,
    pub times: i64,
}

impl LoggedLine {
    /// "9-10 14:05:33"
    pub fn time(&self, zone: &TimeZone) -> String {
        let at: Option<Timestamp> = self.at.parse().ok();
        let at = at.map(|at| {
            zone.to_datetime(at)
                .strftime("%-d-%-m %H:%M:%S")
                .to_string()
        });
        at.unwrap_or_else(|| self.at.clone())
    }
}

/// The whole log, to send to who can help. `about` is what the dashboard runs on.
pub fn log_text(about: &[String], lines: &[LoggedLine], zone: &TimeZone) -> String {
    let lines = lines.iter().map(|line| {
        let time = line.time(zone);
        let (topic, text) = (&line.topic, &line.text);
        let result = if line.is_ok { "OK  " } else { "FOUT" };
        let detail = match &*line.detail {
            "" => String::new(),
            detail => format!(" [{detail}]"),
        };
        let times = match line.times {
            ..=1 => String::new(),
            times => format!(" ({times}×)"),
        };
        format!("{time}  {topic:<12} {result} {text}{detail}{times}")
    });
    let mut lines: Vec<String> = lines.collect();
    if lines.is_empty() {
        lines.push("(nog niets vastgelegd)".into());
    }
    [about, &[String::new()], &lines].concat().join("\n")
}

pub trait AiStore: Settings {
    /// None when the student of the request is not in the dashboard.
    fn ai_request(&self, request: i64) -> Result<Option<AiRequest>, StoreError>;
    fn overview(&self, request: i64) -> Result<Option<SavedOverview>, StoreError>;
    /// Replaces the last one, with its questions.
    fn save_overview(&self, request: i64, overview: &SavedOverview) -> Result<(), StoreError>;
    fn add_turn(&self, request: i64, turn: &Turn) -> Result<(), StoreError>;
    /// Keeps only the last lines.
    fn log(&self, line: &LogLine) -> Result<(), StoreError>;
    /// The newest first.
    fn log_lines(&self) -> Result<Vec<LoggedLine>, StoreError>;
    fn clear_log(&self) -> Result<(), StoreError>;
}

/// The evidence itself, live from Portflow. Every error is a text for the user.
pub trait EvidenceContents: Send + Sync {
    fn detail(&self, student: i64, evidence: i64) -> Result<EvidenceDetail, String>;
    /// An image, as it can be shown.
    fn shown_file(&self, student: i64, portfolio: i64, file: i64) -> Result<PathBuf, String>;
    /// The file as the student handed it in. It is not kept.
    fn original_bytes(&self, student: i64, portfolio: i64, file: i64) -> Result<Vec<u8>, String>;
}
