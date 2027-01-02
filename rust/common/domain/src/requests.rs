//! The lists of open review requests (specs 030, 032 F4, 041 F10, 052).

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::period::{date_text, day};
use crate::{
    AssessedRequest, AssessmentHistory, AssessmentStore, Conversation, EvidenceStore,
    OverviewStore, PendingEvaluation, Period, RequestHistory, Selection, SelfAssessment, Settings,
    Skill, StoreError, StudentRow, moment,
};

pub(crate) const NO_TITLE: &str = "Evaluatieverzoek";

const HIDES_UNREADY: &str = "hide_without_self_evaluation";

/// Whether a request stays out of sight until the student handed in the self-evaluation; on by
/// default (spec 091, F6).
pub fn hides_unready_requests(settings: &(impl Settings + ?Sized)) -> bool {
    settings.setting(HIDES_UNREADY).as_deref() != Some("0")
}

pub fn hide_unready_requests(
    settings: &(impl Settings + ?Sized),
    is_on: bool,
) -> Result<(), StoreError> {
    settings.set_setting(HIDES_UNREADY, if is_on { "1" } else { "0" })
}

/// Why a request to the user shows no skills (spec 041, F10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSkills {
    NotInDashboard,
    NotFetched,
    NoSelfEvaluation,
}

impl NoSkills {
    pub fn text(self) -> &'static str {
        match self {
            Self::NotInDashboard => "–",
            Self::NotFetched => "nog niet opgehaald",
            Self::NoSelfEvaluation => "geen zelfevaluatie",
        }
    }

    pub fn explanation(self) -> Option<&'static str> {
        match self {
            Self::NotInDashboard => None,
            Self::NotFetched => {
                Some("De student is sinds dit verzoek nog niet opgehaald. Klik op Verversen.")
            }
            Self::NoSelfEvaluation => Some(
                "De student heeft bij dit verzoek in Portflow geen zelfevaluatie per vaardigheid \
                 ingevuld. Open het verzoek in Portflow om te zien wat er wel in staat.",
            ),
        }
    }
}

/// An open request, as a line in a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestLine {
    pub request_id: Option<i64>,
    /// None when the student is not in the dashboard.
    pub student: Option<i64>,
    pub student_name: String,
    pub title: String,
    /// In the order of the skills. Empty for a full assessment.
    pub skills: Vec<Skill>,
    pub is_full_assessment: bool,
    pub no_skills: Option<NoSkills>,
    pub submitted: Option<Date>,
    pub to_me: bool,
    /// "bij Ruben de Haan"
    pub with: String,
    /// The moment as it is stored, for the order.
    moment: String,
}

/// "vandaag", "gisteren", "5 dagen geleden".
pub fn days_ago(day: Date, today: Date) -> String {
    match (today - day).get_days() {
        ..=0 => "vandaag".into(),
        1 => "gisteren".into(),
        days => format!("{days} dagen geleden"),
    }
}

impl RequestLine {
    /// How long ago it was handed in; empty when it is not known.
    pub fn waiting(&self, today: Date) -> String {
        let submitted = self.submitted;
        submitted.map_or_else(String::new, |day| days_ago(day, today))
    }

    /// The exact day, for the tooltip.
    pub fn submitted_text(&self) -> Option<String> {
        let day = date_text(self.submitted?);
        Some(format!("Ingediend op {day}"))
    }

    /// The one that waits longest first, and those without a date last.
    fn age(&self) -> (bool, &str) {
        (self.moment.is_empty(), &self.moment)
    }
}

/// A student in the dashboard who sent a request to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requester {
    pub id: i64,
    pub name: String,
    /// Not fetched since the request was sent.
    pub is_behind: bool,
}

/// A request to the user of which their part is still to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenRequest {
    pub request_id: i64,
    pub title: String,
    /// As Portflow gives it.
    pub student_name: String,
    pub student: Option<Requester>,
    pub created_at: String,
    /// The codes for which the student handed in a self-evaluation.
    pub skills: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestsToMe {
    pub were_fetched: bool,
    pub requests: Vec<OpenRequest>,
    /// How many are left out until the student handed in the self-evaluation (spec 091, F3).
    pub unready: usize,
}

impl RequestsToMe {
    pub fn lines(&self, skills: &[Skill], zone: &TimeZone) -> Vec<RequestLine> {
        let requests = self.requests.iter();
        let lines = requests.map(|request| request.line(skills, zone));
        let mut lines: Vec<RequestLine> = lines.collect();
        lines.sort_by(|a, b| (a.age(), a.request_id).cmp(&(b.age(), b.request_id)));
        lines
    }
}

impl OpenRequest {
    fn line(&self, skills: &[Skill], zone: &TimeZone) -> RequestLine {
        let student = self.student.as_ref();
        let name = student.map_or(&self.student_name, |student| &student.name);
        let asked = skills
            .iter()
            .filter(|skill| self.skills.contains(skill.code));
        let asked: Vec<Skill> = asked.copied().collect();
        let is_full = asked.len() == skills.len();
        let sent = moment(&self.created_at).map(|sent| zone.to_datetime(sent).date());
        let no_skills = match student {
            None => NoSkills::NotInDashboard,
            Some(student) if student.is_behind => NoSkills::NotFetched,
            Some(_) => NoSkills::NoSelfEvaluation,
        };
        RequestLine {
            request_id: Some(self.request_id),
            student: student.map(|student| student.id),
            student_name: non_empty(name, "Onbekende student"),
            title: non_empty(&self.title, NO_TITLE),
            is_full_assessment: is_full,
            no_skills: asked.is_empty().then_some(no_skills),
            skills: if is_full { Vec::new() } else { asked },
            submitted: sent,
            to_me: true,
            with: "bij jou".into(),
            moment: self.created_at.clone(),
        }
    }
}

fn non_empty(text: &str, otherwise: &str) -> String {
    if text.trim().is_empty() {
        otherwise
    } else {
        text
    }
    .into()
}

/// The open requests of one student: a line per request.
fn of_student(row: &StudentRow) -> Vec<RequestLine> {
    // What belongs together when there is no request.
    let key = |pending: &PendingEvaluation| match pending.request_id {
        Some(id) => (Some(id), None),
        None => (None, Some((pending.title.clone(), pending.date.clone()))),
    };
    let line = |pending: &PendingEvaluation, is_full_assessment| RequestLine {
        request_id: pending.request_id,
        student: Some(row.id),
        student_name: row.name.clone(),
        title: non_empty(pending.title.as_deref().unwrap_or_default(), NO_TITLE),
        skills: Vec::new(),
        is_full_assessment,
        no_skills: None,
        submitted: day(&pending.date),
        to_me: pending.to_me,
        with: pending.with(),
        moment: pending.date.clone(),
    };
    let mut lines = Vec::new();
    for cell in &row.progress.cells {
        let Some(pending) = &cell.pending else {
            continue;
        };
        let key = key(pending);
        let known = lines.iter().position(|(known, _)| *known == key);
        let place = known.unwrap_or_else(|| {
            lines.push((key, line(pending, false)));
            lines.len() - 1
        });
        lines[place].1.skills.push(cell.skill);
    }
    let full = row.progress.full_assessments.iter();
    let full = full.map(|pending| line(pending, true));
    lines
        .into_iter()
        .map(|(_, line)| line)
        .chain(full)
        .collect()
}

/// Everything that is open on the page of one student (spec 032, F4).
pub fn open_requests(row: &StudentRow) -> Vec<RequestLine> {
    let mut lines = of_student(row);
    lines.sort_by(|a, b| (a.age(), &a.title).cmp(&(b.age(), &b.title)));
    lines
}

/// The open requests of these students that wait for a colleague of the user (spec 052).
pub fn colleague_requests<'a>(rows: impl IntoIterator<Item = &'a StudentRow>) -> Vec<RequestLine> {
    let lines = rows.into_iter().flat_map(of_student);
    let mut lines: Vec<RequestLine> = lines.filter(|line| !line.to_me).collect();
    lines.sort_by_cached_key(|line| {
        let (is_unknown, moment) = line.age();
        (
            is_unknown,
            moment.to_string(),
            line.student_name.to_lowercase(),
        )
    });
    lines
}

/// Everything on the page of one student (spec 032).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudentPage {
    pub row: StudentRow,
    /// Of the student, or else of the semester.
    pub period: Period,
    pub has_own_period: bool,
    pub assessed: Vec<AssessedRequest>,
    pub self_assessment: Option<SelfAssessment>,
}

/// What the storage has to offer to read evaluations.
pub trait EvaluationStore: OverviewStore + EvidenceStore + AssessmentStore {
    fn requests_to_me(&self) -> Result<RequestsToMe, StoreError>;
    /// Every request to the user, also the finished ones (spec 057, F2).
    fn request_histories(&self) -> Result<Vec<RequestHistory>, StoreError>;
    /// What students asked of the user and what the user gave (spec 084).
    fn assessment_history(&self) -> Result<AssessmentHistory, StoreError>;
    /// None when the student is not there (any more).
    fn student_page(
        &self,
        skills: &[Skill],
        period: Period,
        student: i64,
    ) -> Result<Option<StudentPage>, StoreError>;
    /// The chosen evaluations of a student with their texts, the newest first (spec 037).
    fn conversations(
        &self,
        skills: &[Skill],
        student: i64,
        selection: &Selection,
    ) -> Result<Vec<Conversation>, StoreError>;
}
