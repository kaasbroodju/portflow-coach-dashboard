//! "Mijn beoordelingen": the levels that students asked of the user, and what the user gave
//! (spec 084). One unit is one skill in one review request that the user gave a level or denied.

mod sankey;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap, HashSet};

pub use sankey::{Ribbon, Sankey, SankeyNode, sankey};

use crate::names::normalize_name;
use crate::period::Period;
use crate::progress::{Evaluation, Kind, full_assessment_requests};
use crate::skills::Skill;
use crate::{OverviewStore, StoreError};

/// A request that the user denied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Denial {
    pub request: i64,
    pub student: i64,
    /// The day; empty when it is not known.
    pub created: String,
    /// The codes that the student asked about.
    pub skills: Vec<String>,
}

/// A student with everything that was assessed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessedStudent {
    pub id: i64,
    pub portflow_id: Option<i64>,
    pub start_date: Option<String>,
    pub evaluations: Vec<Evaluation>,
}

/// A request to the user, open or finished.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentRequest {
    pub request: i64,
    pub student_portflow_id: Option<i64>,
    pub status: String,
    pub created_at: String,
}

/// Everything that is stored about the requests to the user.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AssessmentHistory {
    pub students: Vec<AssessedStudent>,
    pub received: Vec<SentRequest>,
    pub denials: Vec<Denial>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Answer {
    Level(String),
    Denied,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedAndGiven {
    pub skill: Skill,
    /// None when the student chose no level.
    pub asked: Option<String>,
    pub answer: Answer,
}

fn is_open(status: &str) -> bool {
    matches!(status, "not_started" | "in_progress")
}

impl AssessmentHistory {
    /// Also gives the number of requests to the user that cannot be shown. Without a period
    /// everything counts.
    pub fn answers(
        &self,
        skills: &[Skill],
        user: Option<&str>,
        period: Option<Period>,
    ) -> (Vec<AskedAndGiven>, usize) {
        let user = user.map(normalize_name).unwrap_or_default();
        if user.is_empty() {
            return (Vec::new(), 0);
        }
        let place = |code: &str| skills.iter().position(|skill| skill.code == code);
        let received: HashMap<i64, &SentRequest> = self
            .received
            .iter()
            .map(|request| (request.request, request))
            .collect();

        // Self-assessments never count.
        let mut skipped = HashSet::new();
        let mut asked: HashMap<(i64, &str), (i64, &Evaluation)> = HashMap::new();
        for student in &self.students {
            skipped.extend(full_assessment_requests(skills, &student.evaluations));
            for evaluation in &student.evaluations {
                if evaluation.kind == Kind::SelfEvaluation
                    && let Some(request) = evaluation.request_id
                {
                    asked.insert((request, &evaluation.skill), (student.id, evaluation));
                }
            }
        }
        for denial in &self.denials {
            let is_asked = |skill: &Skill| denial.skills.iter().any(|code| code == skill.code);
            if skills.iter().all(is_asked) {
                skipped.insert(denial.request);
            }
        }

        // Per skill of a request; an evaluation without a request stands on its own. None is an
        // answer without a level, or one that is not given yet.
        type Key = (usize, i64, i64);
        let mut found: BTreeMap<Key, (Option<Answer>, &str)> = BTreeMap::new();
        for student in &self.students {
            for evaluation in &student.evaluations {
                let assessor = evaluation.assessor.as_deref().unwrap_or_default();
                if evaluation.kind != Kind::Assessed || normalize_name(assessor) != user {
                    continue;
                }
                let Some(skill) = place(&evaluation.skill) else {
                    continue;
                };
                let request = evaluation.request_id.and_then(|id| received.get(&id));
                let is_draft = request.is_some_and(|request| is_open(&request.status));
                let level = evaluation.level.clone();
                let level = level.filter(|level| !is_draft && !level.is_empty());
                let request = evaluation.request_id.unwrap_or(-evaluation.id);
                let answer = (level.map(Answer::Level), evaluation.date.as_str());
                found.insert((skill, student.id, request), answer);
            }
        }
        let unknown = self.received.iter().filter(|request| {
            let id = request.request;
            let student = self.students.iter().find(|student| {
                student.portflow_id.is_some() && student.portflow_id == request.student_portflow_id
            });
            let is_known = found.keys().any(|(_, _, request)| *request == id)
                || student.is_some_and(|student| {
                    let mut asked = asked.iter();
                    asked.any(|((request, _), (of, _))| *request == id && *of == student.id)
                });
            let day = request.created_at.get(..10).unwrap_or_default();
            !skipped.contains(&id)
                && !is_open(&request.status)
                && !is_known
                && period.is_none_or(|period| period.contains(day))
        });
        let unknown = unknown.count();
        for denial in &self.denials {
            for skill in denial.skills.iter().filter_map(|code| place(code)) {
                let answer = (Some(Answer::Denied), denial.created.as_str());
                found.insert((skill, denial.student, denial.request), answer);
            }
        }

        let answers = found.into_iter();
        let answers = answers.filter_map(|((skill, student, request), (answer, date))| {
            let start = self.students.iter().find(|known| known.id == student);
            let start = start.and_then(|student| student.start_date.as_deref());
            let period = period.map(|period| period.of_student(start, None));
            if skipped.contains(&request) || period.is_some_and(|period| !period.contains(date)) {
                return None;
            }
            let skill = skills[skill];
            let asked = asked.get(&(request, skill.code));
            let asked = asked.map(|(_, evaluation)| evaluation.level.clone());
            Some(AskedAndGiven {
                skill,
                asked: asked.flatten().filter(|level| !level.is_empty()),
                answer: answer?,
            })
        });
        (answers.collect(), unknown)
    }
}

/// Spec 084, F10.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnswerCounts {
    pub total: usize,
    pub given: usize,
    pub denied: usize,
    /// Compared with the level that was asked.
    pub same: usize,
    pub lower: usize,
    pub higher: usize,
}

impl AnswerCounts {
    pub fn new<'a>(answers: impl IntoIterator<Item = &'a AskedAndGiven>) -> Self {
        let mut counts = Self::default();
        for answer in answers {
            counts.total += 1;
            let Answer::Level(given) = &answer.answer else {
                counts.denied += 1;
                continue;
            };
            counts.given += 1;
            let Some(asked) = &answer.asked else {
                continue;
            };
            match (given.parse::<u32>(), asked.parse::<u32>()) {
                (Ok(given), Ok(asked)) if given < asked => counts.lower += 1,
                (Ok(given), Ok(asked)) if given > asked => counts.higher += 1,
                (Ok(_), Ok(_)) => counts.same += 1,
                // Another scale.
                _ if given == asked => counts.same += 1,
                _ => {}
            }
        }
        counts
    }

    pub fn compared(&self) -> usize {
        self.same + self.lower + self.higher
    }

    /// "8 (80%)", of what can be compared.
    pub fn share(&self, count: usize) -> String {
        let percent = (100 * count + self.compared() / 2) / self.compared().max(1);
        format!("{count} ({percent}%)")
    }
}

const PERIOD: &str = "my_assessments_period";
const EVERYTHING: &str = "alles";

/// Whether the page shows everything, and not only this semester (spec 084, F5).
pub fn shows_all_assessments(store: &(impl OverviewStore + ?Sized)) -> bool {
    store.setting(PERIOD).as_deref() == Some(EVERYTHING)
}

pub fn show_all_assessments(
    store: &(impl OverviewStore + ?Sized),
    everything: bool,
) -> Result<(), StoreError> {
    store.set_setting(PERIOD, if everything { EVERYTHING } else { "huidig" })
}
