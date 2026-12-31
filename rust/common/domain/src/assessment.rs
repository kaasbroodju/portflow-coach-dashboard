//! One review request on a page: what the student wrote, and the user's own draft
//! (specs 039 and 055; 073 F0 and F7; 074 F6).

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::conversation::Message;
use crate::requests::{NO_TITLE, NoSkills};
use crate::{
    Conversation, Skill, StoreError, StoredTexts, TextBlock, mentions, moment, name_key, rich_text,
};

/// What the user filled in for one skill.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftSkill {
    /// 0 is the start level.
    pub level: Option<u8>,
    pub text: String,
}

/// The user's own assessment, until it goes to Portflow. It stays on this computer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub general: String,
    /// By the code of the skill.
    pub skills: BTreeMap<String, DraftSkill>,
}

impl Draft {
    /// Without spaces around the texts, and without the skills that have nothing.
    pub fn trimmed(&self) -> Self {
        let skills = self.skills.iter().map(|(code, part)| {
            let part = DraftSkill {
                level: part.level,
                text: part.text.trim().into(),
            };
            (code.clone(), part)
        });
        Self {
            general: self.general.trim().into(),
            skills: skills
                .filter(|(_, part)| part.level.is_some() || !part.text.is_empty())
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        let draft = self.trimmed();
        draft.general.is_empty() && draft.skills.is_empty()
    }
}

/// A request to the user, as the last fetch round found it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReceivedDetails {
    pub title: String,
    /// As Portflow gives it.
    pub student_name: String,
    pub status: String,
    pub invitation_id: Option<i64>,
    pub portfolio_id: Option<i64>,
    /// The student was not fetched since the request was sent.
    pub is_behind: bool,
}

/// Everything that is stored about one request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredRequest {
    pub id: i64,
    /// None when it was not sent to the user.
    pub received: Option<ReceivedDetails>,
    /// None when the student is not in the dashboard.
    pub student: Option<i64>,
    /// Only of this request. The note is not in it.
    pub texts: StoredTexts,
    /// None when it was not fetched yet.
    pub note: Option<String>,
    pub coach: Option<String>,
    pub user: Option<String>,
    pub draft: Draft,
    pub sent_at: Option<String>,
    pub submitted_at: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestState {
    /// Open, and to the user.
    ToFillIn,
    WithColleague,
    Assessed,
}

/// The explanation that the student gave with the request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// Only an assessor can see it.
    Hidden,
    NotFetched,
    /// Empty when the student wrote nothing.
    Text(Vec<TextBlock>),
}

/// The role to submit with (spec 074, F6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmitRole {
    Coach,
    Assessor,
}

impl SubmitRole {
    /// Coach for a student whom the user coaches, and assessor for others.
    pub fn of(coach: Option<&str>, user: Option<&str>) -> Self {
        match (coach, user) {
            (Some(coach), Some(user)) if !user.is_empty() && name_key(coach) == name_key(user) => {
                Self::Coach
            }
            _ => Self::Assessor,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::Coach => "coach",
            Self::Assessor => "beoordelaar",
        }
    }
}

/// How to find the request in Portflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortflowIds {
    pub invitation: i64,
    pub portfolio: i64,
}

/// One skill that the student asks about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedSkill {
    pub skill: Skill,
    pub claimed: Option<u8>,
    pub date: Option<Date>,
    pub text: Vec<TextBlock>,
    pub assessed: Vec<Message>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvaluationPage {
    pub request_id: i64,
    pub title: String,
    pub student: Option<i64>,
    pub student_name: String,
    pub state: RequestState,
    pub note: Note,
    /// What the student and the assessors wrote about the whole request.
    pub general: Vec<Message>,
    /// In the order of the skills. Empty when the student is not in the dashboard.
    pub skills: Vec<AskedSkill>,
    pub no_skills: Option<NoSkills>,
    /// The evidence that the student names, by id and name, in that order.
    pub mentions: Vec<(i64, String)>,
    pub ids: Option<PortflowIds>,
    pub role: SubmitRole,
    pub draft: Draft,
    /// "14 december 2026, 15:42"
    pub sent: Option<String>,
    pub submitted: Option<String>,
}

const OPEN: [&str; 2] = ["not_started", "in_progress"];

impl StoredRequest {
    /// None when nothing is known about the request (any more).
    pub fn page(&self, skills: &[Skill], zone: &TimeZone) -> Option<EvaluationPage> {
        let written = &self.texts.evaluations;
        let received = self.received.as_ref();
        if received.is_none() && written.is_empty() {
            return None;
        }
        let of_request = |written: &crate::WrittenEvaluation| {
            let status = written.evaluation.request_status.clone();
            status.unwrap_or_default()
        };
        let status = received
            .map(|received| received.status.clone())
            .or_else(|| written.first().map(of_request))
            .unwrap_or_default();
        let state = if received.is_some() && OPEN.contains(&&*status) {
            RequestState::ToFillIn
        } else if matches!(&*status, "scored" | "denied") {
            RequestState::Assessed
        } else {
            RequestState::WithColleague
        };
        let Conversation {
            title,
            general,
            skills: talks,
            ..
        } = self.texts.of_request(skills, self.id);
        let asked = talks.into_iter().map(|talk| {
            let own = talk.by_student.into_iter().next();
            AskedSkill {
                skill: talk.skill,
                claimed: own
                    .as_ref()
                    .and_then(|own| own.level.as_ref()?.parse().ok()),
                date: own.as_ref().and_then(|own| own.date),
                text: own.map_or_else(Vec::new, |own| own.text),
                assessed: talk.by_assessors,
            }
        });
        let asked: Vec<AskedSkill> = asked.collect();
        let no_skills = received.filter(|_| asked.is_empty()).map(|received| {
            if self.student.is_none() {
                NoSkills::NotInDashboard
            } else if received.is_behind {
                NoSkills::NotFetched
            } else {
                NoSkills::NoSelfEvaluation
            }
        });
        let note = match &self.note {
            Some(note) => Note::Text(rich_text(note)),
            None if received.is_some() => Note::NotFetched,
            None => Note::Hidden,
        };
        let given_title = received.map(|received| received.title.clone());
        let given_title = given_title.filter(|title| !title.is_empty());
        let given_name = received.map(|received| received.student_name.clone());
        let names = [Some(self.texts.student_name.clone()), given_name];
        let mut names = names.into_iter().flatten();
        let time = |stored: &Option<String>| long_moment(stored.as_deref()?, zone);
        let is_to_fill_in = state == RequestState::ToFillIn;
        Some(EvaluationPage {
            request_id: self.id,
            title: given_title.or(title).unwrap_or_else(|| NO_TITLE.into()),
            student: self.student,
            student_name: names
                .find(|name| !name.is_empty())
                .unwrap_or_else(|| "Onbekende student".into()),
            state,
            note,
            general,
            mentions: self.mentions(&asked),
            skills: asked,
            no_skills,
            ids: received.and_then(|received| {
                Some(PortflowIds {
                    invitation: received.invitation_id?,
                    portfolio: received.portfolio_id?,
                })
            }),
            role: SubmitRole::of(self.coach.as_deref(), self.user.as_deref()),
            draft: if is_to_fill_in {
                self.draft.clone()
            } else {
                Draft::default()
            },
            sent: time(&self.sent_at).filter(|_| is_to_fill_in),
            submitted: time(&self.submitted_at).filter(|_| is_to_fill_in),
        })
    }

    /// First in the note, then in the general comments of the student, then per skill.
    fn mentions(&self, asked: &[AskedSkill]) -> Vec<(i64, String)> {
        if self.student.is_none() {
            return Vec::new();
        }
        let general = self.texts.comments.iter();
        let general = general.filter(|comment| comment.is_student);
        let per_skill = asked.iter().filter_map(|asked| {
            let mut written = self.texts.evaluations.iter();
            written.find(|written| {
                written.evaluation.kind == crate::Kind::SelfEvaluation
                    && written.evaluation.skill == asked.skill.code
            })
        });
        let texts = self.note.as_deref().into_iter();
        let texts = texts.chain(general.map(|comment| &*comment.text));
        mentions(texts.chain(per_skill.map(|written| &*written.text)))
    }
}

/// "14 december 2026, 15:42"
pub fn long_moment(stored: &str, zone: &TimeZone) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "januari",
        "februari",
        "maart",
        "april",
        "mei",
        "juni",
        "juli",
        "augustus",
        "september",
        "oktober",
        "november",
        "december",
    ];
    let local = zone.to_datetime(moment(stored)?);
    let month = MONTHS[usize::from(local.month().unsigned_abs()) - 1];
    Some(format!(
        "{} {month} {}, {}",
        local.day(),
        local.year(),
        local.strftime("%H:%M")
    ))
}

/// What the storage has to offer for the page of one request.
pub trait AssessmentStore {
    /// None when nothing is known about it.
    fn stored_request(&self, request: i64) -> Result<Option<StoredRequest>, StoreError>;
    fn save_draft(&self, request: i64, draft: &Draft) -> Result<(), StoreError>;
    /// The dashboard sent the draft to Portflow, or submitted it there. The moment is in UTC.
    fn mark_sent(&self, request: i64, at: &str) -> Result<(), StoreError>;
    fn mark_submitted(&self, request: i64, at: &str) -> Result<(), StoreError>;
}
