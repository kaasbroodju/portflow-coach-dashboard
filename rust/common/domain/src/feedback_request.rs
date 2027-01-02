//! The feedback requests that students sent to the user, and the user's answer (spec 080;
//! docs/portflow-API-reverse-engineer.md, §4.17). Not to be confused with all feedback requests on
//! the evidence of one student (spec 035).

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::evidence::role_of;
use crate::requests::days_ago;
use crate::review::escaped;
use crate::{
    EvidenceComment, Fetched, FoundComment, Message, PortflowEvidence, ReviewError, Roles,
    Settings, Skill, StoreError, SubmitRole, TextBlock, Token, date_text, local_day, moment,
    rich_text, skill_of_goal,
};

/// "0" is off.
const ON: &str = "feedback_requests_on";
/// Of the completed requests only those that were asked in this time are kept (F9).
pub const RECENT_DAYS: i64 = 30;
/// The part of a draft that is not about one goal.
pub const GENERAL: &str = "algemeen";

/// Whether the user wants to see feedback requests; on by default (F1).
pub fn uses_feedback_requests(settings: &(impl Settings + ?Sized)) -> bool {
    settings.setting(ON).as_deref() != Some("0")
}

pub fn use_feedback_requests(
    settings: &(impl Settings + ?Sized),
    is_on: bool,
) -> Result<(), StoreError> {
    settings.set_setting(ON, if is_on { "1" } else { "0" })
}

/// What a student asks feedback on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FeedbackOn {
    Evidence,
    Collection,
    #[default]
    Unknown,
}

impl FeedbackOn {
    /// From the name that Portflow gives it.
    pub fn of(name: &str) -> Self {
        match name {
            "EvidenceVersion" => Self::Evidence,
            "Collection" => Self::Collection,
            _ => Self::Unknown,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::Evidence => "bewijsstuk",
            Self::Collection => "collectie",
            Self::Unknown => "onbekend",
        }
    }
}

/// A request to the user, as it is in the list of Portflow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedbackInvitation {
    pub id: i64,
    pub request: i64,
    /// The comment with the question.
    pub comment: Option<i64>,
    pub portfolio: i64,
    /// The user.
    pub recipient: Option<i64>,
    pub student_portflow_id: Option<i64>,
    pub student_name: String,
    /// As Portflow gives it.
    pub resource_type: String,
    pub resource: Option<i64>,
    pub resource_name: String,
    pub is_completed: bool,
    pub created_at: String,
    pub due_date: Option<String>,
}

/// A goal that the student wants feedback on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AskedGoal {
    /// Of the goal in this request.
    pub id: i64,
    pub name: String,
    pub sub_goals: Vec<i64>,
}

/// Someone who was asked, also the user.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Invitee {
    pub id: i64,
    pub name: String,
    /// As Portflow gives it.
    pub role: String,
    pub is_completed: bool,
}

/// A comment as Portflow gives it, with what only a feedback request has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AskedComment {
    pub found: FoundComment,
    pub goals: Vec<AskedGoal>,
    pub invitees: Vec<Invitee>,
}

/// What was said below the question, or in a remark after it on the same thing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedbackComment {
    pub is_reply: bool,
    pub comment: EvidenceComment,
}

/// Everything about a request that is not in the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedbackDetails {
    /// HTML.
    pub question: String,
    /// None for a collection.
    pub evidence: Option<i64>,
    pub version: Option<i64>,
    pub goals: Vec<AskedGoal>,
    pub invitees: Vec<Invitee>,
    pub comments: Vec<FeedbackComment>,
}

/// Feedback requests in Portflow. Only the last two change something there, each after the user
/// agreed to it.
pub trait PortflowFeedback: PortflowEvidence {
    /// The newest first. Of the completed ones only the newest.
    fn feedback_invitations(
        &self,
        token: &Token,
        completed: bool,
    ) -> Fetched<Vec<FeedbackInvitation>>;
    /// The piece of evidence that a comment is about.
    fn evidence_of_comment(
        &self,
        token: &Token,
        portfolio: i64,
        comment: i64,
    ) -> Fetched<Option<i64>>;
    fn comments_on_evidence(
        &self,
        token: &Token,
        portfolio: i64,
        evidence: i64,
    ) -> Fetched<Vec<AskedComment>>;
    fn comments_on_collection(
        &self,
        token: &Token,
        portfolio: i64,
        collection: i64,
    ) -> Fetched<Vec<AskedComment>>;
    /// The student sees it at once.
    fn answer_feedback(&self, token: &Token, answer: &FeedbackAnswer) -> Result<(), ReviewError>;
    /// Without an answer.
    fn complete_feedback(&self, token: &Token, invitation: i64) -> Result<(), ReviewError>;
}

pub trait FeedbackStore: Settings {
    /// Replaces the list. The details and the draft of a request that stays, stay too.
    fn save_feedback_invitations(
        &self,
        invitations: &[FeedbackInvitation],
        keeps_completed: bool,
    ) -> Result<(), StoreError>;
    /// The details, or why there are none.
    fn save_feedback_details(
        &self,
        invitation: i64,
        details: &Result<FeedbackDetails, String>,
    ) -> Result<(), StoreError>;
    fn feedback_requests(&self) -> Result<FeedbackRequests, StoreError>;
    /// By part: "algemeen", or the id of a goal.
    fn save_feedback_draft(
        &self,
        invitation: i64,
        draft: &BTreeMap<String, String>,
    ) -> Result<(), StoreError>;
    fn mark_feedback_completed(&self, invitation: i64) -> Result<(), StoreError>;
}

/// A request as it is stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedbackRequest {
    pub invitation: FeedbackInvitation,
    /// None when the details were not fetched yet, and otherwise maybe why that failed.
    pub fetched: Option<Result<(), String>>,
    /// After an error the older ones, if there are any.
    pub details: FeedbackDetails,
    pub draft: BTreeMap<String, String>,
    /// The student in the dashboard, and the name of their coach.
    pub student: Option<i64>,
    pub coach: Option<String>,
}

/// Everything that is stored, the newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedbackRequests {
    pub requests: Vec<FeedbackRequest>,
    pub staff: Vec<Roles>,
    pub user: Option<String>,
    pub were_fetched: bool,
}

/// A line in the list (F4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedbackLine {
    pub id: i64,
    pub name: String,
    pub on: FeedbackOn,
    pub student_name: String,
    pub skills: Vec<Skill>,
    pub asked: Option<Date>,
    pub due: Option<Date>,
    /// "alleen aan jou"; empty when it is not known.
    pub others: String,
    pub replies: usize,
}

impl FeedbackLine {
    /// What counts in the list: how long until the date that the student wishes, and without one
    /// how long ago it was asked. The date does not matter any more once it is completed.
    pub fn when(&self, is_completed: bool, today: Date) -> String {
        match (self.due.filter(|_| !is_completed), self.asked) {
            (Some(due), _) => match (due - today).get_days() {
                ..=-2 => format!("{} dagen over de datum", (today - due).get_days()),
                -1 => "1 dag over de datum".into(),
                0 => "uiterlijk vandaag".into(),
                1 => "nog 1 dag".into(),
                days => format!("nog {days} dagen"),
            },
            (None, Some(asked)) => days_ago(asked, today),
            (None, None) => String::new(),
        }
    }

    /// The exact days, for the tooltip.
    pub fn days(&self) -> Vec<String> {
        let asked = self.asked.map(|day| ("Gevraagd op", day));
        let due = self.due.map(|day| ("Graag vóór", day));
        let days = asked.into_iter().chain(due);
        days.map(|(what, day)| format!("{what} {}", date_text(day)))
            .collect()
    }

    /// "ook aan J. Jansen (beantwoord) · 1 reactie"
    pub fn with(&self) -> String {
        let replies = match self.replies {
            0 => String::new(),
            1 => "1 reactie".into(),
            count => format!("{count} reacties"),
        };
        let parts = [self.others.clone(), replies].into_iter();
        let parts: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
        parts.join(" · ")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InviteeStatus {
    Open,
    Answered,
    Completed,
}

impl InviteeStatus {
    pub fn text(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Answered => "beantwoord",
            Self::Completed => "afgerond",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownInvitee {
    pub name: String,
    /// Empty for the user, and when it is not known.
    pub role: &'static str,
    pub status: InviteeStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownGoal {
    pub id: i64,
    pub name: String,
    /// None for a goal that is not a skill.
    pub skill: Option<Skill>,
}

/// The details of a request, to read (F5).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShownFeedback {
    pub question: Vec<TextBlock>,
    pub version: Option<i64>,
    pub evidence: Option<i64>,
    /// First the user, and then the others by name.
    pub invitees: Vec<ShownInvitee>,
    pub replies: Vec<Message>,
    /// Each with its replies.
    pub remarks: Vec<(Message, Vec<Message>)>,
    pub has_own_answer: bool,
}

/// Everything on the page of one request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedbackPage {
    pub id: i64,
    pub portfolio: i64,
    pub name: String,
    pub on: FeedbackOn,
    pub student: Option<i64>,
    pub student_name: String,
    pub asked: Option<Date>,
    pub due: Option<Date>,
    pub is_completed: bool,
    /// None when they were not fetched yet, and otherwise maybe why they are not there.
    pub details: Option<Result<ShownFeedback, String>>,
    /// In the order of the skills, and then the goals that are not a skill.
    pub goals: Vec<ShownGoal>,
    pub draft: BTreeMap<String, String>,
    /// With which the user answers.
    pub role: SubmitRole,
    /// The open requests above and below it in the list.
    pub previous: Option<i64>,
    pub next: Option<i64>,
}

/// What goes to Portflow; the texts are HTML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedbackAnswer {
    pub portfolio: i64,
    pub request: i64,
    pub role: SubmitRole,
    pub text: String,
    pub goals: Vec<GoalAnswer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoalAnswer {
    pub goal: i64,
    pub text: String,
    /// These always stay empty.
    pub sub_goals: Vec<i64>,
}

fn named(name: &str, otherwise: &str) -> String {
    let name = if name.is_empty() { otherwise } else { name };
    name.into()
}

/// An empty line starts a paragraph, and another line stays a line (F7).
fn answer_html(text: &str) -> String {
    let mut paragraphs: Vec<Vec<String>> = vec![Vec::new()];
    for line in text.trim().lines() {
        if line.trim().is_empty() {
            paragraphs.push(Vec::new());
        } else if let Some(paragraph) = paragraphs.last_mut() {
            paragraph.push(escaped(line.trim()));
        }
    }
    let paragraphs = paragraphs.into_iter().filter(|lines| !lines.is_empty());
    let paragraphs = paragraphs.map(|lines| format!("<p>{}</p>", lines.join("<br>")));
    paragraphs.collect()
}

/// Whether a completed request is recent enough to keep.
pub fn is_recent(invitation: &FeedbackInvitation, now: Timestamp) -> bool {
    let oldest = now - SignedDuration::from_hours(24 * RECENT_DAYS);
    moment(&invitation.created_at).is_some_and(|asked| asked >= oldest)
}

impl FeedbackDetails {
    /// Who wrote something below the question.
    fn answered(&self) -> BTreeSet<i64> {
        let replies = self.comments.iter().filter(|said| said.is_reply);
        replies.filter_map(|said| said.comment.author_id).collect()
    }

    fn goals(&self, skills: &[Skill]) -> Vec<ShownGoal> {
        let goals = self.goals.iter().map(|goal| {
            let skill = skill_of_goal(skills, &goal.name);
            ShownGoal {
                id: goal.id,
                name: skill.map_or_else(|| named(&goal.name, "Doel"), |skill| skill.name.into()),
                skill: skill.copied(),
            }
        });
        let mut goals: Vec<ShownGoal> = goals.collect();
        goals.sort_by_key(|goal| {
            let place = |known: &Skill| skills.iter().position(|skill| skill.code == known.code);
            goal.skill.as_ref().and_then(place).unwrap_or(skills.len())
        });
        goals
    }
}

impl Invitee {
    fn status(&self, answered: &BTreeSet<i64>) -> InviteeStatus {
        if answered.contains(&self.id) {
            InviteeStatus::Answered
        } else if self.is_completed {
            InviteeStatus::Completed
        } else {
            InviteeStatus::Open
        }
    }
}

impl FeedbackRequest {
    fn others(&self) -> String {
        if self.fetched != Some(Ok(())) {
            return String::new();
        }
        let details = &self.details;
        let answered = details.answered();
        let user = self.invitation.recipient;
        let others = details.invitees.iter();
        let others = others.filter(|person| Some(person.id) != user);
        let others: Vec<_> = others
            .map(|person| (named(&person.name, "onbekend"), person.status(&answered)))
            .collect();
        match others.len() {
            0 => "alleen aan jou".into(),
            1 | 2 => {
                let others = others.iter();
                let others = others.map(|(name, status)| format!("{name} ({})", status.text()));
                format!("ook aan {}", others.collect::<Vec<_>>().join(" en "))
            }
            count => {
                let done = others.iter();
                let done = done.filter(|(_, status)| *status != InviteeStatus::Open);
                let done = done.count();
                format!("ook aan {count} anderen ({done} beantwoord of afgerond)")
            }
        }
    }

    fn line(&self, skills: &[Skill], zone: &TimeZone) -> FeedbackLine {
        let invitation = &self.invitation;
        let goals = self.details.goals(skills).into_iter();
        let replies = self.details.comments.iter().filter(|said| said.is_reply);
        FeedbackLine {
            id: invitation.id,
            name: named(&invitation.resource_name, "(zonder naam)"),
            on: FeedbackOn::of(&invitation.resource_type),
            student_name: named(&invitation.student_name, "Onbekend"),
            skills: goals.filter_map(|goal| goal.skill).collect(),
            asked: local_day(&invitation.created_at, zone),
            due: self.due(zone),
            others: self.others(),
            replies: replies.count(),
        }
    }

    fn due(&self, zone: &TimeZone) -> Option<Date> {
        let due = self.invitation.due_date.as_deref()?;
        local_day(due, zone).or_else(|| due.get(..10)?.parse().ok())
    }

    fn shown(&self, staff: &[Roles], zone: &TimeZone) -> ShownFeedback {
        let details = &self.details;
        let own = self.invitation.student_portflow_id;
        let user = self.invitation.recipient;
        let is_user = |id: Option<i64>| id.is_some() && id == user;
        let message = |comment: &EvidenceComment| Message {
            author: named(&comment.author_name, "Onbekend"),
            role: if is_user(comment.author_id) {
                "jij".into()
            } else {
                role_of(staff, own, comment).text().into()
            },
            level: None,
            date: local_day(&comment.created_at, zone),
            is_student: own.is_some() && comment.author_id == own,
            text: rich_text(&comment.text),
        };
        let mut comments: Vec<&FeedbackComment> = details.comments.iter().collect();
        comments.sort_by_key(|said| (&said.comment.created_at, said.comment.id));
        let (replies, remarks): (Vec<_>, Vec<_>) =
            comments.into_iter().partition(|said| said.is_reply);
        let roots = remarks.iter().map(|said| &said.comment);
        let roots = roots.filter(|remark| remark.parent_id.is_none());
        let with_replies = roots.map(|remark| {
            let below = remarks.iter().map(|said| &said.comment);
            let below = below.filter(|reply| reply.parent_id == Some(remark.id));
            (message(remark), below.map(message).collect())
        });
        let answered = details.answered();
        let mut invitees: Vec<(bool, ShownInvitee)> = details
            .invitees
            .iter()
            .map(|person| {
                let is_user = is_user(Some(person.id));
                let shown = ShownInvitee {
                    name: if is_user {
                        "jij".into()
                    } else {
                        named(&person.name, "Onbekend")
                    },
                    role: match &*person.role {
                        _ if is_user => "",
                        "" => "",
                        "student" => "student",
                        _ => "docent",
                    },
                    status: person.status(&answered),
                };
                (is_user, shown)
            })
            .collect();
        invitees.sort_by_key(|(is_user, person)| (!is_user, person.name.to_lowercase()));
        ShownFeedback {
            question: rich_text(&details.question),
            version: details.version,
            evidence: details.evidence,
            invitees: invitees.into_iter().map(|(_, person)| person).collect(),
            remarks: with_replies.collect(),
            has_own_answer: replies.iter().any(|said| is_user(said.comment.author_id)),
            replies: replies.iter().map(|said| message(&said.comment)).collect(),
        }
    }

    /// With the texts of the draft. Empty texts go along: Portflow expects every goal (F7).
    pub fn answer(&self, draft: &BTreeMap<String, String>, role: SubmitRole) -> FeedbackAnswer {
        let text = |part: &str| answer_html(draft.get(part).map_or("", |text| text));
        let goals = self.details.goals.iter().map(|goal| GoalAnswer {
            goal: goal.id,
            text: text(&goal.id.to_string()),
            sub_goals: goal.sub_goals.clone(),
        });
        FeedbackAnswer {
            portfolio: self.invitation.portfolio,
            request: self.invitation.request,
            role,
            text: text(GENERAL),
            goals: goals.collect(),
        }
    }
}

impl FeedbackRequests {
    pub fn find(&self, id: i64) -> Option<&FeedbackRequest> {
        self.requests
            .iter()
            .find(|request| request.invitation.id == id)
    }

    fn of(&self, completed: bool) -> impl Iterator<Item = &FeedbackRequest> {
        let requests = self.requests.iter();
        requests.filter(move |request| request.invitation.is_completed == completed)
    }

    pub fn lines(&self, completed: bool, skills: &[Skill], zone: &TimeZone) -> Vec<FeedbackLine> {
        let requests = self.of(completed);
        requests.map(|request| request.line(skills, zone)).collect()
    }

    pub fn role(&self, request: &FeedbackRequest) -> SubmitRole {
        SubmitRole::of(request.coach.as_deref(), self.user.as_deref())
    }

    pub fn page(&self, id: i64, skills: &[Skill], zone: &TimeZone) -> Option<FeedbackPage> {
        let request = self.find(id)?;
        let open: Vec<i64> = self.of(false).map(|other| other.invitation.id).collect();
        let place = open.iter().position(|other| *other == id);
        let line = request.line(skills, zone);
        let details = request.fetched.clone().map(|fetched| {
            fetched?;
            Ok(request.shown(&self.staff, zone))
        });
        Some(FeedbackPage {
            id,
            portfolio: request.invitation.portfolio,
            name: line.name,
            on: line.on,
            student: request.student,
            student_name: line.student_name,
            asked: line.asked,
            due: line.due,
            is_completed: request.invitation.is_completed,
            details,
            goals: request.details.goals(skills),
            draft: request.draft.clone(),
            role: self.role(request),
            previous: place.and_then(|place| open.get(place.checked_sub(1)?).copied()),
            next: place.and_then(|place| open.get(place + 1).copied()),
        })
    }
}

impl FeedbackPage {
    /// "Sanne de Vries vraagt feedback op het bewijsstuk Pitch · graag vóór 9-12-2026"
    pub fn about(&self) -> String {
        let on = match self.on {
            FeedbackOn::Evidence => "het bewijsstuk",
            FeedbackOn::Collection => "de collectie",
            FeedbackOn::Unknown => "",
        };
        let due = self.due.map(date_text);
        let due = due.map_or_else(String::new, |due| format!(" · graag vóór {due}"));
        let about = format!(
            "{} vraagt feedback op {on} {}",
            self.student_name, self.name
        );
        about.replace("  ", " ") + &due
    }
}
