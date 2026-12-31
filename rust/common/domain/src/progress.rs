//! The progress rules of docs/voortgangsregels.md, in this one place.

mod assessed;
#[cfg(test)]
mod tests;
mod weeks;

use std::collections::{BTreeSet, HashMap, HashSet};

pub use assessed::{AssessedRequest, AssessedSkill, SelfAssessed, SelfAssessment};
pub use weeks::{Block, BlockKind, Week, hidden_kinds, toggle_kind, weeks};
pub(crate) use weeks::{dated, mondays};

use crate::conversation::Selection;
use crate::names::normalize_name;
use crate::period::Period;
use crate::skills::{Category, Skill};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// By the student.
    SelfEvaluation,
    /// By someone else.
    Assessed,
}

/// One stored evaluation, as Portflow gave it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evaluation {
    pub id: i64,
    /// The code of a skill, or of something else, such as a professional task.
    pub skill: String,
    pub kind: Kind,
    /// "0" is the start level. None when no level was given.
    pub level: Option<String>,
    /// As it is stored; empty when it is not known.
    pub date: String,
    pub assessor: Option<String>,
    pub request_id: Option<i64>,
    pub request_title: Option<String>,
    /// The status in Portflow, such as "scored" or "denied".
    pub request_status: Option<String>,
    /// The people that an open request still waits for.
    pub open_reviewers: Vec<String>,
}

impl Evaluation {
    fn level(&self) -> Option<&str> {
        self.level.as_deref().filter(|level| !level.is_empty())
    }
}

/// Why an evaluation does not count (docs/voortgangsregels.md#welke-evaluaties-tellen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotCounted {
    SelfEvaluation,
    NotASkill,
    WithoutLevel,
    RequestNotScored,
    ExcludedAssessor,
    OutsidePeriod,
    FullAssessment,
}

impl NotCounted {
    /// Shown after "telt niet mee:".
    pub fn text(self) -> &'static str {
        match self {
            Self::SelfEvaluation => "zelfevaluatie",
            Self::NotASkill => "geen vaardigheid",
            Self::WithoutLevel => "zonder niveau",
            Self::RequestNotScored => "verzoek nog niet afgerond",
            Self::ExcludedAssessor => "uitgesloten beoordelaar",
            Self::OutsidePeriod => "buiten de periode",
            Self::FullAssessment => "zelfassessment",
        }
    }
}

/// An evaluation that counts, as a cell shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub id: i64,
    pub level: String,
    pub date: String,
    pub assessor: Option<String>,
    /// When the student handed it in: the self-evaluation of the same request (spec 029, F3a).
    pub submitted: String,
    pub request_id: Option<i64>,
}

/// An evaluation that the student asked for and that is still open: a "?".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingEvaluation {
    pub title: Option<String>,
    pub date: String,
    pub request_id: Option<i64>,
    /// Sent to the user, or to a colleague (spec 046, F1).
    pub to_me: bool,
    /// Who it still waits for; the user is "jou" and comes first (spec 046, F11).
    pub reviewers: Vec<String>,
}

impl PendingEvaluation {
    /// "ingediend bij jou en Ruben de Haan" (spec 046, F3, F11).
    pub fn submitted_to(&self) -> String {
        format!("ingediend {}", self.with())
    }

    /// "bij jou en Ruben de Haan"
    pub fn with(&self) -> String {
        let who = match self.reviewers.split_last() {
            None if self.to_me => "jou".into(),
            None => "een collega".into(),
            Some((only, [])) => only.clone(),
            Some((last, others)) => format!("{} en {last}", others.join(", ")),
        };
        format!("bij {who}")
    }
}

/// The colour of a cell follows the number of evaluations, not the level (spec 001, F7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellColour {
    NoAccess,
    /// Empty in semester 1 or 2, or in an unknown semester: that is fine there.
    Grey,
    None,
    One,
    TwoOrMore,
}

/// A place in a cell that shows the moments of assessment (spec 044, F4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot<'a> {
    Moment(&'a Assessment),
    /// The open request, at the next moment.
    Pending(&'a PendingEvaluation),
    /// Not yet.
    Empty,
}

/// One skill of one student.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub skill: Skill,
    /// The evaluations that count, the first one first.
    pub evaluations: Vec<Assessment>,
    /// Also those without a level: the moments of assessment (spec 044, F4-F6). Only to show.
    pub moments: Vec<Assessment>,
    pub pending: Option<PendingEvaluation>,
    has_access: bool,
    is_early_semester: bool,
}

impl Cell {
    /// What a click on the cell shows (spec 037, F3).
    pub fn selection(&self) -> Selection {
        let mut selection = Selection::default();
        let evaluations = if self.evaluations.is_empty() {
            &self.moments
        } else {
            &self.evaluations
        };
        for evaluation in evaluations {
            match evaluation.request_id {
                Some(id) => selection.add_request(id),
                None => selection.loose.push(evaluation.id),
            }
        }
        if let Some(id) = self.pending.as_ref().and_then(|pending| pending.request_id) {
            selection.add_request(id);
        }
        selection
    }

    /// At least three.
    pub fn slots(&self) -> Vec<Slot<'_>> {
        let moments = self.moments.iter().map(Slot::Moment);
        let mut slots: Vec<Slot> = moments
            .chain(self.pending.as_ref().map(Slot::Pending))
            .collect();
        slots.resize(slots.len().max(3), Slot::Empty);
        slots
    }

    pub fn has_access(&self) -> bool {
        self.has_access
    }

    /// None when there is no level that is a number.
    pub fn highest(&self) -> Option<u32> {
        let levels = self.evaluations.iter();
        levels
            .filter_map(|evaluation| evaluation.level.parse().ok())
            .max()
    }

    /// "-/-", "", "0", "1/2", "1/?" or "n/b" (docs/voortgangsregels.md#weergave-per-vaardigheid).
    pub fn text(&self) -> String {
        if !self.has_access {
            return "n/b".into();
        }
        let levels = self
            .evaluations
            .iter()
            .map(|evaluation| evaluation.level.as_str());
        let parts: Vec<&str> = levels.chain(self.pending.as_ref().map(|_| "?")).collect();
        match parts[..] {
            [] if self.is_early_semester => String::new(),
            [] => "-/-".into(),
            _ => parts.join("/"),
        }
    }

    pub fn colour(&self) -> CellColour {
        match self.evaluations.len() {
            _ if !self.has_access => CellColour::NoAccess,
            0 if self.is_early_semester => CellColour::Grey,
            0 => CellColour::None,
            1 => CellColour::One,
            _ => CellColour::TwoOrMore,
        }
    }

    /// First by the number of evaluations, then by the highest level (spec 001, F18).
    pub fn sort_key(&self) -> (usize, Option<u32>) {
        (self.evaluations.len(), self.highest())
    }
}

/// Why a student may need a push (docs/voortgangsregels.md#signalen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    ProductEmpty,
    CoachEmpty,
    CoachAlmostEmpty,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    /// One per skill, in the order of the skills.
    pub cells: Vec<Cell>,
    /// The open requests in which the student handed in all skills at once (spec 001, F10).
    pub full_assessments: Vec<PendingEvaluation>,
    pub signals: Vec<Signal>,
}

impl Progress {
    pub fn cell(&self, code: &str) -> Option<&Cell> {
        self.cells.iter().find(|cell| cell.skill.code == code)
    }
}

/// What the rules need to know about a student.
#[derive(Clone, Copy, Debug)]
pub struct Student<'a> {
    pub semester: Option<u8>,
    /// Instead of those of the semester (spec 083).
    pub start_date: Option<&'a str>,
    pub end_date: Option<&'a str>,
    /// Whether the portfolio is shared with the user.
    pub has_access: bool,
}

/// What is the same for all students.
#[derive(Clone, Debug)]
pub struct Rules<'a> {
    skills: &'a [Skill],
    period: Period,
    /// As `normalize_name` gives them.
    excluded_assessors: HashSet<String>,
    requests_to_me: Option<&'a HashSet<i64>>,
    user: Option<String>,
}

impl<'a> Rules<'a> {
    /// `requests_to_me` holds the review requests sent to the user. None when they were never
    /// fetched: then every open evaluation counts as sent to the user (spec 046, F1).
    pub fn new<'b>(
        skills: &'a [Skill],
        period: Period,
        excluded_assessors: impl IntoIterator<Item = &'b str>,
        requests_to_me: Option<&'a HashSet<i64>>,
        user: Option<&str>,
    ) -> Self {
        Self {
            skills,
            period,
            excluded_assessors: excluded_assessors.into_iter().map(normalize_name).collect(),
            requests_to_me,
            user: user.map(normalize_name).filter(|name| !name.is_empty()),
        }
    }

    /// None when the evaluation counts. `full_assessments` holds the requests with all skills.
    pub fn not_counted(
        &self,
        evaluation: &Evaluation,
        period: Period,
        full_assessments: &HashSet<i64>,
    ) -> Option<NotCounted> {
        self.checked(evaluation, period, full_assessments, true)
    }

    fn checked(
        &self,
        evaluation: &Evaluation,
        period: Period,
        full_assessments: &HashSet<i64>,
        needs_level: bool,
    ) -> Option<NotCounted> {
        let assessor = normalize_name(evaluation.assessor.as_deref().unwrap_or_default());
        let is_full = evaluation
            .request_id
            .is_some_and(|id| full_assessments.contains(&id));
        if evaluation.kind == Kind::SelfEvaluation {
            Some(NotCounted::SelfEvaluation)
        } else if !self
            .skills
            .iter()
            .any(|skill| skill.code == evaluation.skill)
        {
            Some(NotCounted::NotASkill)
        } else if evaluation.level().is_none() && needs_level {
            Some(NotCounted::WithoutLevel)
        } else if evaluation.request_status.as_deref() == Some("not_scored") {
            Some(NotCounted::RequestNotScored)
        } else if self.excluded_assessors.contains(&assessor) {
            Some(NotCounted::ExcludedAssessor)
        } else if !period.contains(&evaluation.date) {
            Some(NotCounted::OutsidePeriod)
        } else if is_full {
            Some(NotCounted::FullAssessment)
        } else {
            None
        }
    }

    pub fn progress(&self, student: Student, evaluations: &[Evaluation]) -> Progress {
        let mut progress = Progress {
            cells: self
                .skills
                .iter()
                .map(|skill| empty_cell(*skill, student))
                .collect(),
            full_assessments: Vec::new(),
            signals: Vec::new(),
        };
        if !student.has_access {
            return progress;
        }
        let period = self.period.of_student(student.start_date, student.end_date);
        let mut ordered: Vec<&Evaluation> = evaluations.iter().collect();
        ordered.sort_by_key(|evaluation| (&evaluation.date, evaluation.id));

        let full = full_assessment_requests(self.skills, evaluations);
        let handed_in = handed_in(&ordered);
        let open = self.open(&ordered, period);
        // Only the skills that are still open count here, unlike in `full`.
        let open_full = full_assessment_requests(self.skills, open.iter().copied());
        let is_full = |evaluation: &Evaluation| {
            evaluation
                .request_id
                .is_some_and(|id| open_full.contains(&id))
        };
        for cell in &mut progress.cells {
            let of_skill = |evaluation: &&&Evaluation| evaluation.skill == cell.skill.code;
            let assessments = |needs_level| {
                let of_skill = ordered.iter().filter(of_skill);
                let counted = of_skill.filter(|evaluation| {
                    self.checked(evaluation, period, &full, needs_level)
                        .is_none()
                });
                counted
                    .map(|evaluation| assessment(evaluation, &handed_in))
                    .collect()
            };
            cell.evaluations = assessments(true);
            cell.moments = assessments(false);
            // Only the newest open request counts.
            let newest = open
                .iter()
                .rfind(|evaluation| of_skill(evaluation) && !is_full(evaluation));
            cell.pending = newest.map(|evaluation| self.pending(evaluation));
        }
        let mut seen = HashSet::new();
        for evaluation in open.iter().filter(|evaluation| is_full(evaluation)) {
            if seen.insert(evaluation.request_id) {
                progress.full_assessments.push(self.pending(evaluation));
            }
        }
        progress.signals = signals(&progress.cells, student.semester);
        progress
    }

    /// The self-evaluations that still wait for an answer (docs/voortgangsregels.md#openstaand).
    fn open<'e>(&self, ordered: &[&'e Evaluation], period: Period) -> Vec<&'e Evaluation> {
        // An assessment without a level is not an answer, and must not hide a newer request.
        let is_answered = |request: &Evaluation| {
            ordered.iter().any(|evaluation| {
                evaluation.kind == Kind::Assessed
                    && evaluation.skill == request.skill
                    && evaluation.level().is_some()
                    && evaluation.date >= request.date
            })
        };
        let is_open = |evaluation: &&Evaluation| {
            evaluation.kind == Kind::SelfEvaluation
                && self
                    .skills
                    .iter()
                    .any(|skill| skill.code == evaluation.skill)
                && !matches!(
                    evaluation.request_status.as_deref(),
                    Some("scored" | "denied")
                )
                && period.contains(&evaluation.date)
                && !is_answered(evaluation)
        };
        ordered.iter().copied().filter(is_open).collect()
    }

    fn pending(&self, evaluation: &Evaluation) -> PendingEvaluation {
        let is_user = |name: &&String| self.user.as_ref() == Some(&normalize_name(name));
        let names = evaluation
            .open_reviewers
            .iter()
            .filter(|name| !name.trim().is_empty());
        let (user, others): (Vec<&String>, Vec<&String>) = names.partition(is_user);
        let you = (!user.is_empty()).then(|| "jou".to_string());
        PendingEvaluation {
            title: evaluation.request_title.clone(),
            date: evaluation.date.clone(),
            request_id: evaluation.request_id,
            to_me: self.requests_to_me.is_none_or(|requests| {
                evaluation
                    .request_id
                    .is_some_and(|id| requests.contains(&id))
            }),
            reviewers: you.into_iter().chain(others.into_iter().cloned()).collect(),
        }
    }
}

fn empty_cell(skill: Skill, student: Student) -> Cell {
    Cell {
        skill,
        evaluations: Vec::new(),
        moments: Vec::new(),
        pending: None,
        has_access: student.has_access,
        is_early_semester: student.semester.is_none_or(|semester| semester <= 2),
    }
}

/// When the student handed in each skill of a request.
type HandedIn<'e> = HashMap<(i64, &'e str), &'e str>;

fn handed_in<'e>(ordered: &[&'e Evaluation]) -> HandedIn<'e> {
    let mut handed_in = HandedIn::new();
    for evaluation in ordered {
        if evaluation.kind == Kind::SelfEvaluation
            && !evaluation.date.is_empty()
            && let Some(id) = evaluation.request_id
        {
            handed_in
                .entry((id, &evaluation.skill))
                .or_insert(&evaluation.date);
        }
    }
    handed_in
}

fn assessment(evaluation: &Evaluation, handed_in: &HandedIn) -> Assessment {
    let submitted = evaluation
        .request_id
        .and_then(|id| handed_in.get(&(id, &evaluation.skill)));
    Assessment {
        id: evaluation.id,
        level: evaluation.level().unwrap_or_default().into(),
        date: evaluation.date.clone(),
        assessor: evaluation.assessor.clone(),
        submitted: submitted.map_or_else(|| evaluation.date.clone(), |date| date.to_string()),
        request_id: evaluation.request_id,
    }
}

/// The requests in which the student hands in all skills at once: the self-assessments
/// (docs/voortgangsregels.md#assessment, spec 059).
pub fn full_assessment_requests<'e>(
    skills: &[Skill],
    evaluations: impl IntoIterator<Item = &'e Evaluation>,
) -> HashSet<i64> {
    let mut found: HashMap<i64, BTreeSet<&str>> = HashMap::new();
    for evaluation in evaluations {
        if let Some(id) = evaluation.request_id
            && skills.iter().any(|skill| skill.code == evaluation.skill)
        {
            found.entry(id).or_default().insert(&evaluation.skill);
        }
    }
    let full = found
        .into_iter()
        .filter(|(_, codes)| codes.len() == skills.len());
    full.map(|(id, _)| id).collect()
}

fn signals(cells: &[Cell], semester: Option<u8>) -> Vec<Signal> {
    if semester.is_none_or(|semester| semester < 3) {
        return Vec::new();
    }
    let (product, coach): (Vec<&Cell>, Vec<&Cell>) = cells
        .iter()
        .partition(|cell| cell.skill.category == Category::Product);
    let is_empty = |cell: &&&Cell| cell.evaluations.is_empty();
    let product_empty = product.iter().filter(is_empty).count() == product.len();
    let coach_empty = coach.iter().filter(is_empty).count();
    let coach = if coach_empty == coach.len() {
        Some(Signal::CoachEmpty)
    } else if coach_empty >= 4 {
        Some(Signal::CoachAlmostEmpty)
    } else {
        None
    };
    product_empty
        .then_some(Signal::ProductEmpty)
        .into_iter()
        .chain(coach)
        .collect()
}
