//! What was assessed on the page of one student (spec 032, F7; spec 059, F3-F5).

use std::collections::{BTreeMap, HashMap};

use jiff::civil::Date;

use super::{Evaluation, Kind, NotCounted, Rules, Student, full_assessment_requests};
use crate::names::normalize_name;
use crate::period::{date_text, day};
use crate::skills::Skill;

/// A skill in a request that was assessed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessedSkill {
    pub skill: Skill,
    pub level: Option<String>,
    pub assessor: String,
    pub by_me: bool,
    pub counts: bool,
}

/// A request of which at least one skill was assessed in the period.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessedRequest {
    pub request_id: i64,
    pub title: String,
    /// The last assessment of each skill, in the order of the skills.
    pub skills: Vec<AssessedSkill>,
    /// All skills at once: the self-assessment.
    pub is_full_assessment: bool,
    pub submitted: Option<Date>,
    /// The day of the last one.
    pub assessed: Date,
}

impl AssessedRequest {
    /// Each one once.
    pub fn assessors(&self) -> Vec<&str> {
        let mut assessors: Vec<&str> = Vec::new();
        for skill in &self.skills {
            if !assessors.contains(&&*skill.assessor) {
                assessors.push(&skill.assessor);
            }
        }
        assessors
    }

    pub fn is_by_me(&self) -> bool {
        self.skills.iter().any(|skill| skill.by_me)
    }
}

/// A skill in the self-assessment: what the student chose, and what the assessor gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfAssessed {
    pub skill: Skill,
    pub chosen: Option<String>,
    pub given: Option<String>,
    pub assessor: Option<String>,
}

impl SelfAssessed {
    pub fn differs(&self) -> bool {
        self.chosen.is_some() && self.given.is_some() && self.chosen != self.given
    }

    /// "2 → 1", "2" or "–"
    pub fn text(&self) -> String {
        let chosen = self.chosen.as_deref().unwrap_or("–");
        match &self.given {
            Some(given) => format!("{chosen} → {given}"),
            None => chosen.into(),
        }
    }

    pub fn details(&self) -> String {
        let chosen = match &self.chosen {
            Some(level) => format!("niveau {level}"),
            None => "geen niveau".into(),
        };
        let given = self.given.as_ref().map(|level| {
            let assessor = self.assessor.as_deref().unwrap_or("de beoordelaar");
            format!(", {assessor} gaf niveau {level}")
        });
        let name = self.skill.name;
        format!("{name}: student koos {chosen}{}", given.unwrap_or_default())
    }
}

/// The newest self-assessment that the student handed in in the period.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfAssessment {
    pub request_id: i64,
    pub title: String,
    pub submitted: Date,
    /// In the order of the skills.
    pub skills: Vec<SelfAssessed>,
}

impl SelfAssessment {
    pub fn submitted_text(&self) -> String {
        format!("ingediend {}", date_text(self.submitted))
    }
}

/// The evaluations of one request, the first one first.
type Requests<'e> = BTreeMap<i64, Vec<&'e Evaluation>>;

fn by_request(evaluations: &[Evaluation]) -> Requests<'_> {
    let mut requests = Requests::new();
    for evaluation in evaluations {
        if let Some(id) = evaluation.request_id {
            requests.entry(id).or_default().push(evaluation);
        }
    }
    for request in requests.values_mut() {
        request.sort_by_key(|evaluation| (&evaluation.date, evaluation.id));
    }
    requests
}

fn title(request: &[&Evaluation], otherwise: &str) -> String {
    let mut titles = request
        .iter()
        .filter_map(|evaluation| evaluation.request_title.as_deref());
    let title = titles.find(|title| !title.is_empty());
    title.unwrap_or(otherwise).into()
}

fn first_day<'e>(evaluations: impl Iterator<Item = &'e &'e Evaluation>) -> Option<Date> {
    evaluations
        .filter_map(|evaluation| day(&evaluation.date))
        .min()
}

impl Rules<'_> {
    fn is_excluded(&self, evaluation: &Evaluation) -> bool {
        let assessor = evaluation.assessor.as_deref().unwrap_or_default();
        self.excluded_assessors.contains(&normalize_name(assessor))
    }

    /// The newest assessment first. Those of an excluded assessor stay hidden; what does not
    /// count for another reason is there, and says so.
    pub fn assessed_requests(
        &self,
        student: Student,
        evaluations: &[Evaluation],
    ) -> Vec<AssessedRequest> {
        let period = self.period.of_student(student.start_date, student.end_date);
        let full = full_assessment_requests(self.skills, evaluations);
        let requests = by_request(evaluations).into_iter();
        let mut assessed: Vec<AssessedRequest> = requests
            .filter_map(|(request_id, request)| {
                let mut last: HashMap<&str, &Evaluation> = HashMap::new();
                let mut assessed = None;
                for evaluation in &request {
                    let day = day(&evaluation.date)
                        .filter(|day| period.start <= *day && *day <= period.end);
                    let is_shown = evaluation.kind == Kind::Assessed
                        && day.is_some()
                        && self.skill(&evaluation.skill).is_some()
                        && !self.is_excluded(evaluation);
                    if is_shown {
                        assessed = assessed.max(day);
                        last.insert(&evaluation.skill, evaluation);
                    }
                }
                let skills: Vec<AssessedSkill> = self
                    .skills
                    .iter()
                    .filter_map(|skill| {
                        let evaluation = last.get(skill.code)?;
                        let assessor = evaluation.assessor.clone();
                        let user = self.user.as_ref();
                        Some(AssessedSkill {
                            skill: *skill,
                            level: evaluation.level().map(Into::into),
                            by_me: assessor
                                .as_ref()
                                .is_some_and(|name| user == Some(&normalize_name(name))),
                            assessor: assessor.unwrap_or_else(|| "Onbekend".into()),
                            // The self-assessment has its own label (spec 059, F2).
                            counts: matches!(
                                self.not_counted(evaluation, period, &full),
                                None | Some(NotCounted::FullAssessment)
                            ),
                        })
                    })
                    .collect();
                let selfs = request
                    .iter()
                    .filter(|evaluation| evaluation.kind == Kind::SelfEvaluation);
                Some(AssessedRequest {
                    request_id,
                    title: title(&request, "Evaluatieverzoek"),
                    is_full_assessment: skills.len() == self.skills.len(),
                    skills,
                    submitted: first_day(selfs),
                    assessed: assessed?,
                })
            })
            .collect();
        assessed.sort_by_key(|request| (request.assessed, request.request_id));
        assessed.reverse();
        assessed
    }

    pub fn self_assessment(
        &self,
        student: Student,
        evaluations: &[Evaluation],
    ) -> Option<SelfAssessment> {
        let period = self.period.of_student(student.start_date, student.end_date);
        let full = full_assessment_requests(self.skills, evaluations);
        let handed_in = by_request(evaluations)
            .into_iter()
            .filter(|(id, _)| full.contains(id))
            .filter_map(|(id, request)| {
                let is_self = |evaluation: &&&Evaluation| evaluation.kind == Kind::SelfEvaluation;
                let submitted = first_day(request.iter().filter(is_self))
                    .or_else(|| first_day(request.iter()))?;
                Some((submitted, id, request))
            });
        let (submitted, request_id, request) = handed_in
            .filter(|(submitted, ..)| period.start <= *submitted && *submitted <= period.end)
            .max_by_key(|(submitted, id, _)| (*submitted, *id))?;
        let last = |skill: &Skill, kind| {
            request.iter().rfind(|evaluation| {
                evaluation.kind == kind
                    && evaluation.skill == skill.code
                    && (kind == Kind::SelfEvaluation
                        || evaluation.level().is_some() && !self.is_excluded(evaluation))
            })
        };
        let skills = self.skills.iter().map(|skill| {
            let given = last(skill, Kind::Assessed);
            SelfAssessed {
                skill: *skill,
                chosen: last(skill, Kind::SelfEvaluation)
                    .and_then(|evaluation| evaluation.level())
                    .map(Into::into),
                given: given
                    .and_then(|evaluation| evaluation.level())
                    .map(Into::into),
                assessor: given.and_then(|evaluation| evaluation.assessor.clone()),
            }
        });
        Some(SelfAssessment {
            request_id,
            title: title(&request, "Zelfassessment"),
            submitted,
            skills: skills.collect(),
        })
    }

    fn skill(&self, code: &str) -> Option<&Skill> {
        self.skills.iter().find(|skill| skill.code == code)
    }
}
