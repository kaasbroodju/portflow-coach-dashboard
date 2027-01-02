//! The evidence of a student, with the feedback on it (specs 034, 035, 043).

mod feedback;
mod reading;
#[cfg(test)]
mod tests;
mod timeline;

use std::io;
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use jiff::tz::TimeZone;

pub use feedback::{Feedback, FeedbackRole, FeedbackSummary, Talk, TalkMessage};
pub(crate) use feedback::{REQUEST, role_of};
pub use reading::{EvidenceDetail, EvidenceFile, EvidenceTalks, FileDisplay};
pub use timeline::{EvidenceRow, EvidenceTimeline, Mark};

use crate::{Fetched, Roles, Settings, Skill, StoreError, Token, moment, skill_of_goal};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvidenceKind {
    File,
    Text,
    Link,
    Other,
}

impl EvidenceKind {
    /// From the name that Portflow gives it.
    pub fn of(name: &str) -> Self {
        match name {
            "file" => Self::File,
            "free_text" => Self::Text,
            "url" => Self::Link,
            _ => Self::Other,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::File => "bestand",
            Self::Text => "tekst",
            Self::Link => "link",
            Self::Other => "onbekend",
        }
    }
}

/// A piece of evidence, as it is stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Evidence {
    pub id: i64,
    pub name: String,
    /// As Portflow gives it.
    pub kind: String,
    pub created_at: String,
    /// The moment of the last version.
    pub updated_at: String,
    /// The names, with "; " between them.
    pub collections: String,
    /// The codes, in the order of the skills.
    pub skills: Vec<String>,
}

impl Evidence {
    pub fn kind(&self) -> EvidenceKind {
        EvidenceKind::of(&self.kind)
    }

    pub fn shown_name(&self) -> &str {
        if self.name.is_empty() {
            "Bewijsstuk"
        } else {
            &self.name
        }
    }
}

/// A feedback request or a remark on evidence, or with a parent a reply to one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EvidenceComment {
    pub id: i64,
    pub evidence_id: i64,
    pub parent_id: Option<i64>,
    /// "feedback_request" or "comment".
    pub kind: String,
    /// HTML.
    pub text: String,
    pub created_at: String,
    pub author_id: Option<i64>,
    pub author_name: String,
    /// As Portflow gives it.
    pub author_role: String,
    /// Of the evidence.
    pub version: Option<i64>,
}

/// Everything that is stored about the evidence of one student.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StudentEvidence {
    /// When it was fetched, and how many collections there were.
    pub fetched: Option<(String, i64)>,
    /// The id of the student in Portflow.
    pub own_id: Option<i64>,
    pub staff: Vec<Roles>,
    pub items: Vec<Evidence>,
    /// The oldest first.
    pub comments: Vec<EvidenceComment>,
}

impl StudentEvidence {
    pub fn item(&self, id: i64) -> Option<&Evidence> {
        self.items.iter().find(|item| item.id == id)
    }
}

/// A piece of evidence in a collection, as Portflow gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CollectedEvidence {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub created_at: String,
    pub updated_at: String,
    /// The names of the goals it is linked to.
    pub goals: Vec<String>,
}

/// A comment as Portflow gives it; the hidden ones are already left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoundComment {
    pub comment: EvidenceComment,
    pub has_replies: bool,
}

/// The links to a file, that work for half an hour and need no token.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileLinks {
    /// What can be shown: a pdf, an image, or the video itself.
    pub shown: Option<String>,
    pub original: Option<String>,
}

/// What Portflow tells about evidence. It only reads.
pub trait PortflowEvidence: Send + Sync {
    /// The id and the name of each.
    fn collections(&self, token: &Token, portfolio: i64) -> Fetched<Vec<(i64, String)>>;
    fn collected(
        &self,
        token: &Token,
        portfolio: i64,
        collection: i64,
    ) -> Fetched<Vec<CollectedEvidence>>;
    fn comments(&self, token: &Token, portfolio: i64, evidence: i64) -> Fetched<Vec<FoundComment>>;
    /// The replies to a comment.
    fn replies(
        &self,
        token: &Token,
        portfolio: i64,
        to: &EvidenceComment,
    ) -> Fetched<Vec<EvidenceComment>>;
    fn evidence_detail(
        &self,
        token: &Token,
        portfolio: i64,
        evidence: i64,
    ) -> Fetched<EvidenceDetail>;
    fn file_links(&self, token: &Token, portfolio: i64, file: i64) -> Fetched<FileLinks>;
    /// Saves what a link gives, without the token. Gives the type of the file.
    fn download(&self, link: &str, to: &Path) -> Result<String, DownloadError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadError {
    /// It is not something that the dashboard shows.
    NotShown,
    TooLarge,
    Failed,
}

/// The files that were opened before, on this computer (spec 038).
pub trait KeptFiles: Send + Sync {
    fn find(&self, portfolio: i64, file: i64) -> Option<PathBuf>;
    /// A place to download a file to.
    fn new_download(&self) -> io::Result<PathBuf>;
    /// None, and the download is gone, when it is not of a type that can be shown.
    fn keep(
        &self,
        portfolio: i64,
        file: i64,
        mime: &str,
        download: &Path,
    ) -> io::Result<Option<PathBuf>>;
}

pub trait EvidenceStore: Settings {
    fn portfolios(&self, student: i64) -> Result<Vec<i64>, StoreError>;
    fn evidence(&self, student: i64) -> Result<StudentEvidence, StoreError>;
    /// Replaces everything of the student.
    fn save_evidence(
        &self,
        student: i64,
        fetched_at: &str,
        collections: i64,
        items: &[Evidence],
        comments: &[EvidenceComment],
    ) -> Result<(), StoreError>;
}

/// The skills of these goals, in their order.
pub fn skills_of_goals(skills: &[Skill], goals: &[String]) -> Vec<String> {
    let linked: Vec<&str> = goals
        .iter()
        .filter_map(|goal| skill_of_goal(skills, goal))
        .map(|skill| skill.code)
        .collect();
    let codes = skills.iter().map(|skill| skill.code);
    codes
        .filter(|code| linked.contains(code))
        .map(Into::into)
        .collect()
}

/// The day in this time zone.
pub fn local_day(text: &str, zone: &TimeZone) -> Option<Date> {
    Some(zone.to_datetime(moment(text)?).date())
}
