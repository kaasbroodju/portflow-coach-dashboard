//! What a fetch round needs from Portflow and from the database (spec 005).

use std::collections::HashMap;

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;

use crate::connection::{Settings, StoreError, Token};
use crate::my_assessments::Denial;
use crate::progress::Kind;
use crate::skills::Skill;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchError {
    /// The token is no longer valid.
    Unauthorized,
    /// It does not exist, or it is not shared with the user.
    NotFound,
    /// The user may not see it, or may not do this.
    Forbidden,
    /// Portflow could not be reached, or gave an answer that is of no use.
    Failed,
}

pub type Fetched<T> = Result<T, FetchError>;

/// A student who shares one or more portfolios with the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedStudent {
    pub portflow_id: i64,
    pub name: String,
    pub portfolios: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goal {
    pub id: i64,
    pub name: String,
}

/// An evaluation of a goal itself, by the student or by an assessor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedbackItem {
    pub kind: Kind,
    /// "0" is the start level.
    pub level: Option<String>,
    /// Empty when it is not known.
    pub date: String,
    pub assessor: Option<String>,
    pub request_id: Option<i64>,
    pub request_title: Option<String>,
    pub request_scored: bool,
    /// HTML.
    pub text: Option<String>,
}

/// The number of invitations of a review request, per status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InvitationCounts {
    pub not_started: i64,
    pub in_progress: i64,
    pub submitted: i64,
    pub denied: i64,
}

impl InvitationCounts {
    /// The status of the whole request (spec 046, F10).
    pub fn status(self) -> &'static str {
        if self.in_progress != 0 {
            "in_progress"
        } else if self.not_started != 0 {
            "not_started"
        } else if self.denied != 0 {
            "denied"
        } else {
            "scored"
        }
    }
}

/// A review request that a student sent, to anyone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewRequest {
    pub id: i64,
    pub updated_at: String,
    /// None when Portflow left one out.
    pub invitations: Option<InvitationCounts>,
    /// What the student wrote with it: HTML, or empty.
    pub note: String,
}

/// A review that was submitted, by the student or by an assessor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Review {
    pub id: i64,
    pub updated_at: String,
    pub request_id: Option<i64>,
    /// As Portflow gives it: "self" for the student.
    pub role: String,
    pub author: String,
    /// When it was submitted.
    pub date: String,
    /// About the request as a whole: HTML, or empty.
    pub comment: String,
}

/// One review request, with the people and the goals in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestResults {
    pub title: Option<String>,
    /// The day; empty when it is not known.
    pub created: String,
    /// The names of the goals that the student asks about.
    pub goals: Vec<String>,
    /// Who did not submit yet, without the student (spec 046, F11).
    pub open_reviewers: Vec<String>,
    pub denied_by: Vec<String>,
    /// The student did not submit the self-evaluation (spec 091). False when Portflow does not
    /// tell: the student is not always among the reviewers.
    pub is_unfinished: bool,
}

/// A review request that was sent to the user (spec 030).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceivedRequest {
    pub request_id: i64,
    pub invitation_id: Option<i64>,
    pub title: String,
    pub student_name: String,
    pub student_portflow_id: Option<i64>,
    pub portfolio_id: Option<i64>,
    pub status: String,
    pub created_at: String,
    /// HTML; empty when the student wrote nothing.
    pub note: String,
}

/// What Portflow tells about the students. It only reads.
pub trait PortflowStudents: Send + Sync {
    fn shared_students(&self, token: &Token) -> Fetched<Vec<SharedStudent>>;
    fn goals(&self, token: &Token, portfolio: i64) -> Fetched<Vec<Goal>>;
    fn feedback_items(
        &self,
        token: &Token,
        portfolio: i64,
        goal: i64,
    ) -> Fetched<Vec<FeedbackItem>>;
    fn reviews(&self, token: &Token, portfolio: i64) -> Fetched<Vec<Review>>;
    fn review_requests(&self, token: &Token, portfolio: i64) -> Fetched<Vec<ReviewRequest>>;
    fn request_results(
        &self,
        token: &Token,
        portfolio: i64,
        request: i64,
    ) -> Fetched<RequestResults>;
    fn received_requests(
        &self,
        token: &Token,
        own_portfolio: &str,
    ) -> Fetched<Vec<ReceivedRequest>>;
}

/// A student in the dashboard who is linked to Portflow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackedStudent {
    pub id: i64,
    pub name: String,
    pub is_hidden: bool,
    pub was_fetched: bool,
    /// Each portfolio, with its fingerprint at the last full fetch (spec 047).
    pub portfolios: Vec<(i64, Option<String>)>,
}

/// An evaluation to store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEvaluation {
    pub skill: &'static str,
    pub kind: Kind,
    pub level: Option<String>,
    pub date: String,
    pub assessor: Option<String>,
    pub request_id: Option<i64>,
    pub request_title: Option<String>,
    pub request_status: Option<String>,
    pub text: Option<String>,
    pub open_reviewers: Vec<String>,
}

/// How fetching one student ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Fetched {
        evaluations: Vec<NewEvaluation>,
        /// Per portfolio.
        signatures: HashMap<i64, Option<String>>,
        /// The open requests of which the student did not submit the self-evaluation (spec 091).
        unfinished: Vec<i64>,
    },
    /// None of the portfolios is shared any more.
    NoAccess,
    /// The old data stays, and the next round fetches this student fully.
    Failed,
}

/// The students and their evaluations in the database.
pub trait StudentStore: Settings {
    /// Links students by name (spec 015), adds new portfolios, and adds the students who are not
    /// in the dashboard yet (spec 019, F1, F3). Gives the students it added.
    fn link_shared(&self, shared: &[SharedStudent]) -> Result<Vec<i64>, StoreError>;
    /// By name, without the demo students.
    fn tracked_students(&self) -> Result<Vec<TrackedStudent>, StoreError>;
    /// Replaces the ones of before.
    fn save_received_requests(&self, requests: &[ReceivedRequest]) -> Result<(), StoreError>;
    /// Who sent the user a request that is still open, after their last fetch (spec 041, F9).
    fn students_behind(&self) -> Result<Vec<i64>, StoreError>;
    fn save_outcome(
        &self,
        student: i64,
        outcome: &Outcome,
        now: Timestamp,
    ) -> Result<(), StoreError>;
    /// Replaces the notes with the requests and the general comments in the reviews of a portfolio
    /// (spec 037, F7). None, after an error, keeps what is stored.
    fn save_general_texts(
        &self,
        student: i64,
        portfolio: i64,
        requests: Option<&[ReviewRequest]>,
        reviews: Option<&[Review]>,
    ) -> Result<(), StoreError>;
    /// The number of denials of each request of which it was looked up who denied it (spec 084).
    fn known_denials(&self) -> Result<HashMap<i64, i64>, StoreError>;
    fn save_denial(
        &self,
        portfolio: i64,
        denial: &Denial,
        count: i64,
        by_user: bool,
    ) -> Result<(), StoreError>;
    /// Nothing changed for this student, so what is stored is up to date (spec 047, F5).
    fn mark_checked(&self, student: i64, now: Timestamp) -> Result<(), StoreError>;
    /// Adds the assessors of the evaluations to the coaches and guild masters (spec 019, F11).
    fn add_found_assessors(&self, skills: &[Skill], user: Option<&str>) -> Result<(), StoreError>;
}

/// A moment from Portflow or from the database. Without a time zone it is UTC.
pub fn moment(text: &str) -> Option<Timestamp> {
    let without_zone = || {
        let moment: DateTime = text.parse().ok()?;
        TimeZone::UTC.to_timestamp(moment).ok()
    };
    text.parse().ok().or_else(without_zone)
}

/// Whether the student was not fetched since this request was sent (spec 041, F9, F10).
pub fn is_behind(created_at: &str, fetched_at: Option<&str>) -> bool {
    fetched_at
        .and_then(moment)
        .is_none_or(|fetched| moment(created_at).is_some_and(|created| created > fetched))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_of_a_request() {
        let status = |not_started, in_progress, denied| {
            let counts = InvitationCounts {
                not_started,
                in_progress,
                submitted: 1,
                denied,
            };
            counts.status()
        };
        assert_eq!(status(1, 0, 0), "not_started");
        assert_eq!(status(1, 1, 0), "in_progress");
        assert_eq!(status(1, 0, 1), "not_started", "someone else is still busy");
        assert_eq!(status(0, 0, 1), "denied");
        assert_eq!(status(0, 0, 0), "scored");
    }

    #[test]
    fn a_request_after_the_last_fetch() {
        let fetched = Some("2026-11-09T13:32:00+00:00");
        assert!(is_behind("2026-11-09T13:32:01.500Z", fetched));
        assert!(!is_behind("2026-11-09T13:31:00Z", fetched));
        assert!(!is_behind("2026-11-09T13:31:00", fetched));
        assert!(!is_behind("", fetched));
        assert!(is_behind("", None), "never fetched");
    }
}
