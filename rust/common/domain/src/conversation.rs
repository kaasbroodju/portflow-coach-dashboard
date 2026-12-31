//! A review request as a conversation per skill: first the student, then the assessors
//! (spec 037).

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};

use jiff::civil::Date;

use crate::period::{date_text, day};
use crate::{Category, Evaluation, Kind, Skill, TextBlock, name_key, rich_text};

/// Which evaluations to read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub requests: Vec<i64>,
    /// The evaluations that do not belong to a request.
    pub loose: Vec<i64>,
}

impl Selection {
    pub fn request(id: i64) -> Self {
        Self {
            requests: vec![id],
            loose: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.requests.is_empty() && self.loose.is_empty()
    }

    pub(crate) fn add_request(&mut self, id: i64) {
        if !self.requests.contains(&id) {
            self.requests.push(id);
        }
    }
}

/// What one person wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub author: String,
    /// "zelfevaluatie", "gildemeester", …
    pub role: String,
    pub level: Option<String>,
    pub date: Option<Date>,
    pub is_student: bool,
    pub text: Vec<TextBlock>,
}

impl Message {
    /// Behind the author: "zelfevaluatie · niveau 1 · 22-9-2026"
    pub fn about(&self) -> String {
        let level = self.level.as_ref().map(|level| format!("niveau {level}"));
        let parts = [self.role.clone()].into_iter().chain(level);
        let parts: Vec<String> = parts.chain(self.date.map(date_text)).collect();
        parts.join(" · ")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillConversation {
    pub skill: Skill,
    pub by_student: Vec<Message>,
    pub by_assessors: Vec<Message>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversation {
    /// None for an evaluation without a request.
    pub request_id: Option<i64>,
    /// Of the request, as Portflow gives it.
    pub status: Option<String>,
    pub title: Option<String>,
    pub submitted: Option<Date>,
    /// About the request as a whole: the note with it, the student, and then the assessors.
    pub general: Vec<Message>,
    /// In the order of the skills.
    pub skills: Vec<SkillConversation>,
}

/// An evaluation with what was written with it, as HTML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenEvaluation {
    pub evaluation: Evaluation,
    pub text: String,
}

/// What an assessor or the student wrote about a request as a whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneralComment {
    pub request_id: i64,
    pub is_student: bool,
    pub author: String,
    pub date: String,
    pub text: String,
}

/// Someone in the lists of coaches and guild masters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roles {
    pub name: String,
    pub is_coach: bool,
    pub is_guild_master: bool,
}

/// What is stored about the chosen evaluations of one student.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredTexts {
    pub student_name: String,
    pub staff: Vec<Roles>,
    pub evaluations: Vec<WrittenEvaluation>,
    /// By request.
    pub notes: HashMap<i64, String>,
    /// In the order in which they are shown.
    pub comments: Vec<GeneralComment>,
}

impl StoredTexts {
    /// A conversation per request, and one per evaluation without a request; the newest first.
    pub fn conversations(&self, skills: &[Skill]) -> Vec<Conversation> {
        let mut groups: BTreeMap<_, Vec<&WrittenEvaluation>> = BTreeMap::new();
        for written in &self.evaluations {
            let evaluation = &written.evaluation;
            let key = match evaluation.request_id {
                Some(request) => (0, request),
                None => (1, evaluation.id),
            };
            groups.entry(key).or_default().push(written);
        }
        let mut conversations: Vec<Conversation> = groups
            .into_values()
            .map(|mut group| {
                group.sort_by_key(|written| (&written.evaluation.date, written.evaluation.id));
                let request = group[0].evaluation.request_id;
                self.conversation(skills, request, &group)
            })
            .collect();
        conversations.sort_by_key(|conversation| conversation.submitted);
        conversations.reverse();
        conversations
    }

    /// Of the only request in here; also when it has no evaluations.
    pub(crate) fn of_request(&self, skills: &[Skill], request: i64) -> Conversation {
        let mut group: Vec<_> = self.evaluations.iter().collect();
        group.sort_by_key(|written| (&written.evaluation.date, written.evaluation.id));
        self.conversation(skills, Some(request), &group)
    }

    fn conversation(
        &self,
        skills: &[Skill],
        request: Option<i64>,
        group: &[&WrittenEvaluation],
    ) -> Conversation {
        let first_day = |kind: Option<Kind>| {
            group
                .iter()
                .map(|written| &written.evaluation)
                .filter(|evaluation| kind.is_none_or(|kind| evaluation.kind == kind))
                .filter_map(|evaluation| day(&evaluation.date))
                .min()
        };
        let by = |skill: &Skill, kind: Kind| -> Vec<Message> {
            let written = group.iter().filter(|written| {
                written.evaluation.skill == skill.code && written.evaluation.kind == kind
            });
            written
                .map(|written| self.message(skill, written))
                .collect()
        };
        let talks = skills.iter().map(|skill| SkillConversation {
            skill: *skill,
            by_student: by(skill, Kind::SelfEvaluation),
            by_assessors: by(skill, Kind::Assessed),
        });
        let talks: Vec<SkillConversation> = talks
            .filter(|talk| !talk.by_student.is_empty() || !talk.by_assessors.is_empty())
            .collect();
        let mut titles = group
            .iter()
            .filter_map(|written| written.evaluation.request_title.as_deref());
        let title = titles.find(|title| !title.is_empty());
        let discussed: Vec<Skill> = talks.iter().map(|talk| talk.skill).collect();
        let first = group.first().map(|written| &written.evaluation);
        Conversation {
            request_id: request,
            status: first.and_then(|evaluation| evaluation.request_status.clone()),
            title: title.map(Into::into),
            submitted: first_day(Some(Kind::SelfEvaluation)).or_else(|| first_day(None)),
            general: request.map_or_else(Vec::new, |request| self.general(request, &discussed)),
            skills: talks,
        }
    }

    fn message(&self, skill: &Skill, written: &WrittenEvaluation) -> Message {
        let evaluation = &written.evaluation;
        let is_student = evaluation.kind == Kind::SelfEvaluation;
        let assessor = evaluation.assessor.as_deref().unwrap_or_default();
        Message {
            author: if is_student {
                self.student_name.clone()
            } else {
                known(assessor)
            },
            role: if is_student {
                "zelfevaluatie".into()
            } else {
                self.role(assessor, skill.category).into()
            },
            level: evaluation.level.clone().filter(|level| !level.is_empty()),
            date: day(&evaluation.date),
            is_student,
            text: rich_text(&written.text),
        }
    }

    /// Only what has text.
    fn general(&self, request: i64, skills: &[Skill]) -> Vec<Message> {
        let note = self.notes.get(&request).map(|note| Message {
            author: self.student_name.clone(),
            role: "toelichting bij het verzoek".into(),
            level: None,
            date: None,
            is_student: true,
            text: rich_text(note),
        });
        let comments = self.comments.iter();
        let comments = comments
            .filter(|comment| comment.request_id == request)
            .map(|comment| Message {
                author: if comment.is_student {
                    self.student_name.clone()
                } else {
                    known(&comment.author)
                },
                role: if comment.is_student {
                    "zelfevaluatie".into()
                } else {
                    self.role_for_all(&comment.author, skills)
                },
                level: None,
                date: day(&comment.date),
                is_student: comment.is_student,
                text: rich_text(&comment.text),
            });
        let messages = note.into_iter().chain(comments);
        messages
            .filter(|message| !message.text.is_empty())
            .collect()
    }

    /// Someone who is both assesses the product skills as guild master, and the others as coach.
    fn role(&self, name: &str, category: Category) -> &'static str {
        let key = name_key(name);
        let mut staff = self.staff.iter();
        let roles = staff.find(|person| name_key(&person.name) == key);
        match roles.map_or((false, false), |person| {
            (person.is_coach, person.is_guild_master)
        }) {
            (true, true) if category == Category::Product => "gildemeester",
            (true, _) => "coach",
            (false, true) => "gildemeester",
            (false, false) => "overig",
        }
    }

    fn role_for_all(&self, name: &str, skills: &[Skill]) -> String {
        let mut roles: Vec<&str> = Vec::new();
        for skill in skills {
            let role = self.role(name, skill.category);
            if !roles.contains(&role) {
                roles.push(role);
            }
        }
        roles.join(" en ")
    }
}

fn known(name: &str) -> String {
    if name.trim().is_empty() {
        "Onbekend".into()
    } else {
        name.into()
    }
}
