//! The user's own assessment as Portflow keeps it, and what the dashboard fills in there
//! (specs 073 and 074; docs/portflow-API-reverse-engineer.md, §4.16).

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use crate::{AskedSkill, Draft, DraftSkill, Skill, SubmitRole, Token, has_text};

/// Goes back to Portflow as it came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LevelId {
    Number(i64),
    Text(String),
}

impl LevelId {
    fn text(&self) -> String {
        match self {
            Self::Number(id) => id.to_string(),
            Self::Text(id) => id.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Criterion {
    pub id: i64,
    pub name: String,
    pub is_excluded: bool,
    /// The levels to choose from, with their labels.
    pub levels: Vec<(LevelId, String)>,
}

/// A level and a comment. The id is a number, or null for something unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CriterionEvaluation {
    pub id: Option<i64>,
    pub criterion: Option<i64>,
    pub level: Option<LevelId>,
    /// HTML
    pub comment: String,
}

/// The user's review of one request in Portflow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnReview {
    pub id: i64,
    /// HTML
    pub comment: String,
    pub criteria: Vec<Criterion>,
    pub evaluations: Vec<CriterionEvaluation>,
    pub sub_evaluations: Vec<CriterionEvaluation>,
}

/// A part of the assessment that can be overwritten apart from the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    General,
    /// The code of the skill.
    Skill(&'static str),
}

/// What will be filled in in one place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewContent {
    pub field: Field,
    /// "PL Plannen"
    pub label: String,
    /// There is something in Portflow already (spec 073, F6).
    pub is_conflict: bool,
    /// None when the user gives no level.
    level: Option<LevelId>,
    text: String,
    evaluation: Option<i64>,
}

/// What the draft puts in Portflow, and why some of it cannot go.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub contents: Vec<NewContent>,
    pub remarks: Vec<String>,
}

pub(crate) fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;");
    text.replace('<', "&lt;").replace('>', "&gt;")
}

/// Every line becomes a paragraph; "<" and "&" stay text (spec 073, F3).
pub fn to_html(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    let paragraphs = text
        .lines()
        .map(|line| format!("<p>{}</p>", escaped(line.trim())));
    paragraphs.collect()
}

impl Criterion {
    fn level(&self, level: u8) -> Option<LevelId> {
        let fits = |label: &str| {
            let label = label.trim();
            label == level.to_string() || (level == 0 && label.to_lowercase() == "startniveau")
        };
        let mut levels = self.levels.iter();
        let (id, _) = levels.find(|(_, label)| fits(label))?;
        Some(LevelId::Text(id.text()))
    }

    /// The start level is 0.
    fn label(&self, level: &LevelId) -> String {
        let mut levels = self.levels.iter();
        let found = levels.find(|(id, _)| id.text() == level.text());
        match found.map(|(_, label)| label.trim()) {
            Some(label) if label.to_lowercase() == "startniveau" => "0".into(),
            Some(label) => label.into(),
            None => level.text(),
        }
    }
}

impl CriterionEvaluation {
    fn is_filled_in(&self) -> bool {
        self.level.is_some() || has_text(&self.comment)
    }
}

impl OwnReview {
    fn of_skill(&self, skill: &Skill) -> Option<(&Criterion, &CriterionEvaluation)> {
        let criteria = self.criteria.iter().filter(|criterion| {
            let known = crate::skill_of_goal(&crate::LEF, &criterion.name);
            !criterion.is_excluded && known.is_some_and(|known| known.code == skill.code)
        });
        let mut found = criteria.filter_map(|criterion| {
            let mut evaluations = self.evaluations.iter();
            let own = evaluations.find(|own| own.criterion == Some(criterion.id))?;
            Some((criterion, own))
        });
        found.next()
    }

    pub fn plan(&self, skills: &[Skill], draft: &Draft) -> Plan {
        let draft = draft.trimmed();
        let mut plan = Plan::default();
        if !draft.general.is_empty() {
            plan.contents.push(NewContent {
                field: Field::General,
                label: "Algemene toelichting".into(),
                is_conflict: has_text(&self.comment),
                level: None,
                text: draft.general.clone(),
                evaluation: None,
            });
        }
        for skill in skills {
            let Some(DraftSkill { level, text }) = draft.skills.get(skill.code) else {
                continue;
            };
            let code = skill.code;
            let Some((criterion, own)) = self.of_skill(skill) else {
                let remark =
                    format!("{code} staat niet in dit verzoek in Portflow; niet verstuurd.");
                plan.remarks.push(remark);
                continue;
            };
            let id = level.and_then(|level| criterion.level(level));
            if let (Some(level), None) = (level, &id) {
                plan.remarks.push(format!(
                    "Niveau {level} bestaat in Portflow niet bij {code}; {code} is niet verstuurd."
                ));
                continue;
            }
            plan.contents.push(NewContent {
                field: Field::Skill(code),
                label: format!("{code} {}", skill.name),
                is_conflict: own.is_filled_in(),
                level: id,
                text: text.clone(),
                evaluation: own.id,
            });
        }
        plan
    }

    /// With only the given parts replaced (spec 073, F4). What the user filled in here counts: an
    /// empty level or text also empties the one in Portflow (spec 087, R7).
    pub fn filled_in(&self, contents: &[NewContent]) -> Self {
        let mut review = self.clone();
        for new in contents {
            if new.field == Field::General {
                review.comment = to_html(&new.text);
                continue;
            }
            let mut evaluations = review.evaluations.iter_mut();
            let Some(own) = evaluations.find(|own| own.id == new.evaluation) else {
                continue;
            };
            own.level.clone_from(&new.level);
            own.comment = to_html(&new.text);
        }
        review
    }

    /// What the user sees before anything is sent (spec 074, F2-F4).
    pub fn summary(&self, skills: &[Skill], asked: &[AskedSkill], draft: &Draft) -> SendSummary {
        let Plan {
            contents,
            mut remarks,
        } = self.plan(skills, draft);
        let conflicts: BTreeSet<Field> = contents
            .iter()
            .filter(|new| new.is_conflict)
            .map(|new| new.field)
            .collect();
        let draft = draft.trimmed();
        let rows = asked.iter().map(|asked| {
            let own = draft.skills.get(asked.skill.code);
            let there = self.of_skill(&asked.skill);
            SummaryRow {
                skill: asked.skill,
                claimed: asked.claimed,
                level: own.and_then(|own| own.level),
                has_text: own.is_some_and(|own| !own.text.is_empty()),
                there: there.map(|(criterion, own)| InPortflow {
                    level: own.level.as_ref().map(|level| criterion.label(level)),
                    has_text: has_text(&own.comment),
                }),
                is_conflict: conflicts.contains(&Field::Skill(asked.skill.code)),
            }
        });
        let rows: Vec<SummaryRow> = rows.collect();
        remarks.extend(rows.iter().filter_map(SummaryRow::lost));
        SendSummary {
            rows,
            has_general: !draft.general.is_empty(),
            has_general_there: has_text(&self.comment),
            is_general_conflict: conflicts.contains(&Field::General),
            remarks,
            can_send: !draft.is_empty(),
        }
    }
}

/// What Portflow has for a skill now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InPortflow {
    pub level: Option<String>,
    pub has_text: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SummaryRow {
    pub skill: Skill,
    pub claimed: Option<u8>,
    pub level: Option<u8>,
    pub has_text: bool,
    /// None when the skill is not in the request in Portflow.
    pub there: Option<InPortflow>,
    pub is_conflict: bool,
}

impl SummaryRow {
    /// What Portflow has and the user left empty here, so that it disappears.
    fn lost(&self) -> Option<String> {
        let there = self.there.as_ref().filter(|_| self.is_conflict)?;
        let level = there.level.as_ref().filter(|_| self.level.is_none());
        let level = level.map(|level| format!("niveau {level}"));
        let text = (there.has_text && !self.has_text).then(|| "een toelichting".to_string());
        let lost: Vec<String> = level.into_iter().chain(text).collect();
        (!lost.is_empty()).then(|| {
            format!(
                "Bij {} staat in Portflow {}, en hier niet. Met Overschrijven verdwijnt dat.",
                self.skill.code,
                lost.join(" en ")
            )
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SendSummary {
    pub rows: Vec<SummaryRow>,
    pub has_general: bool,
    pub has_general_there: bool,
    pub is_general_conflict: bool,
    pub remarks: Vec<String>,
    /// Something was filled in.
    pub can_send: bool,
}

impl SendSummary {
    /// What may have been forgotten, also the level of a skill with a text: that is allowed, but it
    /// can be a mistake (spec 087, R7). The general comment may be missing.
    pub fn missing(&self) -> Vec<String> {
        let without_level = self.rows.iter().filter(|row| row.level.is_none()).count();
        let without_text = self.rows.iter().filter(|row| !row.has_text).count();
        let missing = [
            (without_level, "een niveau"),
            (without_text, "een toelichting"),
        ];
        let missing = missing.into_iter().filter(|(count, _)| *count > 0);
        let missing = missing.map(|(count, what)| {
            let skills = if count == 1 {
                "vaardigheid"
            } else {
                "vaardigheden"
            };
            format!("Bij {count} {skills} ontbreekt {what}.")
        });
        missing.collect()
    }

    pub fn has_conflicts(&self) -> bool {
        self.is_general_conflict || self.rows.iter().any(|row| row.is_conflict)
    }
}

/// Why Portflow did not do what was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewError {
    Unauthorized,
    Unreachable,
    /// With the status of the answer.
    Refused(u16),
    /// The answer was not what the dashboard knows.
    Unexpected,
}

/// Everything that the dashboard can change in Portflow about an assessment. Only after the user
/// agreed (spec 085, F7). Nothing is tried again by itself.
pub trait PortflowReviews: Send + Sync {
    /// Starts the review if that was not done yet, as the web app of Portflow does.
    fn start_review(&self, token: &Token, invitation: i64) -> Result<OwnReview, ReviewError>;
    /// As a draft.
    fn save_review(
        &self,
        token: &Token,
        portfolio: i64,
        review: &OwnReview,
    ) -> Result<(), ReviewError>;
    /// Final: the student sees it.
    fn submit_review(
        &self,
        token: &Token,
        portfolio: i64,
        review: &OwnReview,
        role: SubmitRole,
    ) -> Result<(), ReviewError>;
}
