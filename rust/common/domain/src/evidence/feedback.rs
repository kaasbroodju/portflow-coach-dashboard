//! The feedback requests and the remarks on evidence, with their replies (specs 035, 043).

use std::collections::BTreeSet;

use jiff::civil::Date;
use jiff::tz::TimeZone;

use super::timeline::{Mark, Marks, is_in};
use super::{EvidenceComment, StudentEvidence, local_day};
use crate::{Period, Roles, TextBlock, date_text, name_key, rich_text};

pub(crate) const REQUEST: &str = "feedback_request";
const REMARK: &str = "comment";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackRole {
    Student,
    FellowStudent,
    Coach,
    GuildMaster,
    Other,
}

impl FeedbackRole {
    pub fn text(self) -> &'static str {
        match self {
            Self::Student => "de student zelf",
            Self::FellowStudent => "medestudent",
            Self::Coach => "coach",
            Self::GuildMaster => "gildemeester",
            Self::Other => "overig",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalkMessage {
    pub author: String,
    pub role: FeedbackRole,
    pub date: Option<Date>,
    /// Of the evidence.
    pub version: Option<i64>,
    pub text: Vec<TextBlock>,
}

impl TalkMessage {
    /// Behind the author: "coach · 9-11-2026"
    pub fn about(&self) -> String {
        let role = self.role.text().to_string();
        let date = self.date.map(date_text);
        let parts: Vec<String> = [role].into_iter().chain(date).collect();
        parts.join(" · ")
    }
}

/// A feedback request or a remark, with the replies to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Talk {
    pub id: i64,
    pub evidence_id: i64,
    pub is_request: bool,
    pub message: TalkMessage,
    /// The oldest first.
    pub replies: Vec<TalkMessage>,
}

impl Talk {
    /// How many replies there are of others than the student.
    pub fn others(&self) -> usize {
        self.replies_of_others().count()
    }

    fn replies_of_others(&self) -> impl Iterator<Item = &TalkMessage> {
        let mut replies = self.replies.iter();
        std::iter::from_fn(move || replies.find(|reply| reply.role != FeedbackRole::Student))
    }
}

/// The key figures of the feedback requests in the period.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FeedbackSummary {
    pub requests: usize,
    pub answered: usize,
    pub replies: usize,
    pub people: usize,
    /// On average, with one decimal.
    pub days_to_first_reply: Option<f64>,
    /// The remarks of coaches and guild masters.
    pub staff_remarks: usize,
}

impl FeedbackSummary {
    pub fn text(&self) -> String {
        let many =
            |count: usize, one, many| format!("{count} {}", if count == 1 { one } else { many });
        let remarks = (self.staff_remarks > 0)
            .then(|| many(self.staff_remarks, "opmerking", "opmerkingen"))
            .map(|remarks| format!("{remarks} van coaches en gildemeesters"));
        if self.requests == 0 {
            let none = "Nog geen feedbackvragen in deze semesterperiode.";
            return match remarks {
                Some(remarks) => format!("{none} Wel {remarks}."),
                None => none.into(),
            };
        }
        let mut parts = vec![
            many(self.requests, "feedbackvraag", "feedbackvragen"),
            format!("{} beantwoord", self.answered),
            many(self.replies, "reactie", "reacties"),
            format!("van {}", many(self.people, "persoon", "mensen")),
        ];
        if let Some(days) = self.days_to_first_reply {
            let unit = if days == 1. { "dag" } else { "dagen" };
            let days = days.to_string().replace('.', ",");
            parts.push(format!("eerste reactie gemiddeld na {days} {unit}"));
        }
        parts.extend(remarks);
        parts.join(" · ")
    }
}

/// The two rows below the evidence in the timeline, and what is above it.
#[derive(Clone, Debug, PartialEq)]
pub struct Feedback {
    pub summary: FeedbackSummary,
    /// The kind says whether it was answered; on a day with both it was not.
    pub requests: Vec<Mark<bool>>,
    pub replies: Vec<Mark<FeedbackRole>>,
}

/// `own_id` is the student that the comment is about.
pub(crate) fn role_of(
    staff: &[Roles],
    own_id: Option<i64>,
    comment: &EvidenceComment,
) -> FeedbackRole {
    if own_id.is_some() && comment.author_id == own_id {
        return FeedbackRole::Student;
    }
    let key = name_key(&comment.author_name);
    let mut staff = staff.iter();
    if let Some(person) = staff.find(|person| name_key(&person.name) == key) {
        return match (person.is_guild_master, person.is_coach) {
            (true, _) => FeedbackRole::GuildMaster,
            (_, true) => FeedbackRole::Coach,
            _ => FeedbackRole::Other,
        };
    }
    match &*comment.author_role.to_lowercase() {
        "student" => FeedbackRole::FellowStudent,
        "coach" | "teacher" | "assessor" => FeedbackRole::Coach,
        _ => FeedbackRole::Other,
    }
}

impl StudentEvidence {
    pub(crate) fn role(&self, comment: &EvidenceComment) -> FeedbackRole {
        role_of(&self.staff, self.own_id, comment)
    }

    fn message(&self, comment: &EvidenceComment, zone: &TimeZone) -> TalkMessage {
        TalkMessage {
            author: if comment.author_name.is_empty() {
                "Onbekend".into()
            } else {
                comment.author_name.clone()
            },
            role: self.role(comment),
            date: local_day(&comment.created_at, zone),
            version: comment.version,
            text: rich_text(&comment.text),
        }
    }

    /// First the feedback requests and then the remarks, each the oldest first.
    pub fn talks(&self, zone: &TimeZone) -> Vec<Talk> {
        let of_kind = |kind: &'static str| {
            let comments = self.comments.iter();
            comments.filter(move |comment| comment.parent_id.is_none() && comment.kind == kind)
        };
        let talk = |comment: &EvidenceComment| {
            let replies = self.comments.iter();
            let replies = replies.filter(|reply| reply.parent_id == Some(comment.id));
            Talk {
                id: comment.id,
                evidence_id: comment.evidence_id,
                is_request: comment.kind == REQUEST,
                message: self.message(comment, zone),
                replies: replies.map(|reply| self.message(reply, zone)).collect(),
            }
        };
        of_kind(REQUEST).chain(of_kind(REMARK)).map(talk).collect()
    }

    pub fn feedback(&self, period: Period, zone: &TimeZone) -> Feedback {
        let in_period = |message: &TalkMessage| message.date.filter(|day| is_in(period, *day));
        let talks = self.talks(zone);
        let mut summary = FeedbackSummary::default();
        let (mut requests, mut replies) = (Marks::new(), Marks::new());
        let (mut people, mut waited) = (BTreeSet::new(), Vec::new());
        for talk in &talks {
            let evidence = match self.item(talk.evidence_id) {
                Some(item) => item.shown_name(),
                None => "een bewijsstuk",
            };
            let asked = in_period(&talk.message);
            let replies_of_others = talk.others();
            if talk.is_request {
                let Some(asked) = asked else {
                    continue;
                };
                summary.requests += 1;
                summary.replies += replies_of_others;
                people.extend(
                    talk.replies_of_others()
                        .map(|reply| name_key(&reply.author)),
                );
                if let Some(first) = talk.replies_of_others().next() {
                    summary.answered += 1;
                    waited.extend(first.date.map(|day| f64::from((day - asked).get_days())));
                }
                let answers = match replies_of_others {
                    0 => "nog geen reactie".into(),
                    1 => "1 reactie".into(),
                    many => format!("{many} reacties"),
                };
                let line = format!("Feedbackvraag bij {evidence} · {answers}");
                requests.add(asked, talk.id, replies_of_others > 0, line);
                for reply in &talk.replies {
                    if let Some(day) = in_period(reply) {
                        let role = reply.role.text();
                        let line = format!("Reactie van {} ({role})", reply.author);
                        replies.add(day, talk.id, reply.role, line);
                    }
                }
                continue;
            }
            let is_staff = matches!(
                talk.message.role,
                FeedbackRole::Coach | FeedbackRole::GuildMaster
            );
            summary.staff_remarks += usize::from(asked.is_some() && is_staff);
            let answers = talk
                .replies
                .iter()
                .map(|reply| ("Reactie op een opmerking", reply));
            for (what, message) in [("Opmerking", &talk.message)].into_iter().chain(answers) {
                let day = in_period(message).filter(|_| message.role != FeedbackRole::Student);
                if let Some(day) = day {
                    let (author, role) = (&message.author, message.role.text());
                    let line = format!("{what} van {author} ({role}) bij {evidence}");
                    replies.add(day, talk.id, message.role, line);
                }
            }
        }
        summary.people = people.len();
        if !waited.is_empty() {
            let average = waited.iter().sum::<f64>() / waited.len() as f64;
            summary.days_to_first_reply = Some((average * 10.).round() / 10.);
        }
        let mut requests = requests.placed(period);
        for mark in &mut requests {
            mark.kind = Some(mark.kind == Some(true));
        }
        Feedback {
            summary,
            requests,
            replies: replies.placed(period),
        }
    }
}
