//! "Statistieken": the levels that students asked of the user, and what the user gave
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

/// How often the user gave this level when that one was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deviation {
    pub asked: String,
    pub given: String,
    pub count: usize,
    /// How often per skill, in the order of the skills.
    pub skills: Vec<(Skill, usize)>,
}

/// Spec 084, F10; spec 087, R10.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnswerCounts {
    pub given: usize,
    pub denied: usize,
    /// Compared with the level that was asked.
    pub same: usize,
    pub lower: usize,
    pub higher: usize,
    /// In the order of the levels.
    pub deviations: Vec<Deviation>,
}

/// With fewer levels a percentage says nothing.
const ENOUGH: usize = 10;

impl AnswerCounts {
    pub fn new(skills: &[Skill], answers: &[AskedAndGiven]) -> Self {
        let mut counts = Self::default();
        let mut deviations: BTreeMap<(&str, &str), BTreeMap<usize, usize>> = BTreeMap::new();
        for answer in answers {
            let Answer::Level(given) = &answer.answer else {
                counts.denied += 1;
                continue;
            };
            counts.given += 1;
            let Some(asked) = &answer.asked else {
                continue;
            };
            let side = match (given.parse::<u32>(), asked.parse::<u32>()) {
                (Ok(given), Ok(asked)) if given < asked => &mut counts.lower,
                (Ok(given), Ok(asked)) if given > asked => &mut counts.higher,
                (Ok(_), Ok(_)) => &mut counts.same,
                // Another scale.
                _ if given == asked => &mut counts.same,
                _ => continue,
            };
            *side += 1;
            let place = skills.iter().position(|skill| *skill == answer.skill);
            if let Some(place) = place.filter(|_| given != asked) {
                let skills = deviations.entry((asked, given)).or_default();
                *skills.entry(place).or_default() += 1;
            }
        }
        let deviations = deviations.into_iter();
        counts.deviations = deviations
            .map(|((asked, given), counts)| Deviation {
                asked: asked.into(),
                given: given.into(),
                count: counts.values().sum(),
                skills: counts
                    .into_iter()
                    .map(|(place, count)| (skills[place], count))
                    .collect(),
            })
            .collect();
        counts
    }

    pub fn compared(&self) -> usize {
        self.same + self.lower + self.higher
    }

    /// "8 (80%)", of what can be compared.
    fn share(&self, count: usize) -> String {
        let compared = self.compared();
        if compared < ENOUGH {
            return count.to_string();
        }
        let percent = (100 * count + compared / 2) / compared;
        format!("{count} ({percent}%)")
    }

    /// "26 niveaus gegeven · 20 (83%) zoals gevraagd · 4 (17%) lager · 1 geweigerd". What did not
    /// happen is not in it.
    pub fn text(&self) -> String {
        let unasked = self.given - self.compared();
        let levels = if self.given == 1 { "niveau" } else { "niveaus" };
        let parts = [
            (self.given, format!("{} {levels} gegeven", self.given)),
            (
                self.same,
                format!("{} zoals gevraagd", self.share(self.same)),
            ),
            (self.lower, format!("{} lager", self.share(self.lower))),
            (self.higher, format!("{} hoger", self.share(self.higher))),
            (unasked, format!("{unasked} zonder gevraagd niveau")),
            (self.denied, format!("{} geweigerd", self.denied)),
        ];
        let parts = parts.into_iter().filter(|(count, _)| *count > 0);
        let parts: Vec<String> = parts.map(|(_, part)| part).collect();
        parts.join(" · ")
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
