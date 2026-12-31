//! What the AI gets to read about a request, taken from what is stored (spec 067, F8-F10; spec
//! 075, F1 and F2).

#[cfg(test)]
mod tests;

use jiff::civil::Date;
use jiff::tz::TimeZone;

use super::{AiRequest, SentCounts};
use crate::rich_text::mentioned;
use crate::{
    Conversation, EvidenceKind, Message, Period, Skill, SkillConversation, Talk, TextBlock,
    local_day,
};

const NO_TITLE: &str = "Evaluatieverzoek";

/// Evidence that the student names with "@".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedEvidence {
    pub id: i64,
    pub name: String,
    /// None when it is not stored, like the date.
    pub kind: Option<EvidenceKind>,
    pub created: Option<Date>,
    /// The earlier evaluations of the same skill that name it: the title and the day.
    pub used_before: Vec<(String, Date)>,
    /// The day of the last change, when that was after those evaluations.
    pub changed_after: Option<Date>,
}

/// Another evaluation of the same skill in the semester, not after this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EarlierEvaluation {
    pub day: Date,
    /// None for an assessment without a request.
    pub request: Option<i64>,
    pub title: String,
    /// "beoordeeld", "geweigerd", …
    pub status: &'static str,
    /// What the student wrote.
    pub own: Option<Message>,
    /// The names of what the student named.
    pub evidence: Vec<(i64, String)>,
    /// The newest first.
    pub assessments: Vec<Message>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiSkill {
    pub skill: Skill,
    /// The highest level that was given for another request.
    pub current: Option<u8>,
    pub claimed: Option<u8>,
    pub text: Vec<TextBlock>,
    /// The newest first.
    pub earlier: Vec<EarlierEvaluation>,
    /// In the order in which they are named.
    pub evidence: Vec<NamedEvidence>,
    /// Everything that was said about that evidence, the newest first.
    pub talks: Vec<Talk>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiReading {
    pub title: String,
    pub student: String,
    pub submitted: Option<Date>,
    /// About the request as a whole.
    pub general: Vec<Message>,
    /// In the order of the skills.
    pub skills: Vec<AiSkill>,
}

impl AiReading {
    pub fn counts(&self) -> SentCounts {
        let mut evidence: Vec<&NamedEvidence> = Vec::new();
        for named in self.skills.iter().flat_map(|skill| &skill.evidence) {
            if evidence.iter().all(|known| known.id != named.id) {
                evidence.push(named);
            }
        }
        let files = evidence.iter();
        let files = files.filter(|named| named.kind == Some(EvidenceKind::File));
        let talks = || self.skills.iter().flat_map(|skill| &skill.talks);
        let requests = talks().filter(|talk| talk.is_request);
        SentCounts {
            skills: self.skills.len(),
            evidence: evidence.len(),
            files: files.count(),
            earlier: self.skills.iter().map(|skill| skill.earlier.len()).sum(),
            feedback: requests.map(|talk| 1 + talk.others()).sum(),
            remarks: talks().filter(|talk| !talk.is_request).count(),
            ..SentCounts::default()
        }
    }
}

impl AiRequest {
    /// None when it is not known which skills the student asks about.
    pub fn reading(&self, skills: &[Skill], period: Period, zone: &TimeZone) -> Option<AiReading> {
        let mut conversations = self.texts.conversations(skills);
        let place = conversations
            .iter()
            .position(|conversation| conversation.request_id == Some(self.id))?;
        let current = conversations.remove(place);
        let mut talks = self.evidence.talks(zone);
        // Moments in UTC, so their texts are in order; comments get a higher id later.
        talks.sort_by_key(|talk| {
            let mut comments = self.evidence.comments.iter();
            let comment = comments.find(|comment| comment.id == talk.id);
            comment.map(|comment| (&comment.created_at, comment.id))
        });
        talks.reverse();
        let asked = current.skills.iter();
        let asked =
            asked.map(|asked| self.skill(&current, asked, &conversations, &talks, (period, zone)));
        Some(AiReading {
            skills: asked.collect(),
            title: current.title.clone().unwrap_or_else(|| NO_TITLE.into()),
            student: self.texts.student_name.clone(),
            submitted: current.submitted,
            general: current.general,
        })
    }

    fn skill(
        &self,
        current: &Conversation,
        asked: &SkillConversation,
        others: &[Conversation],
        talks: &[Talk],
        (period, zone): (Period, &TimeZone),
    ) -> AiSkill {
        let own = asked.by_student.first();
        let of_skill = || {
            others.iter().filter_map(|conversation| {
                let mut skills = conversation.skills.iter();
                let skill = skills.find(|other| other.skill == asked.skill)?;
                Some((conversation, skill))
            })
        };
        let until = own.and_then(|own| own.date);
        let earlier = of_skill().filter_map(|(conversation, skill)| {
            let earlier = self.earlier(conversation, skill)?;
            let is_in = period.start <= earlier.day && earlier.day <= period.end;
            let is_before = until.is_none_or(|until| earlier.day <= until);
            (is_in && is_before).then_some(earlier)
        });
        let mut earlier: Vec<EarlierEvaluation> = earlier.collect();
        earlier.sort_by_key(|evaluation| evaluation.day);
        earlier.reverse();
        let evidence: Vec<NamedEvidence> = self
            .named(own, &current.general)
            .into_iter()
            .map(|(id, name)| self.evidence(id, name, &earlier, zone))
            .collect();
        let given = of_skill().flat_map(|(_, skill)| &skill.by_assessors);
        let about = talks.iter().filter(|talk| {
            let mut evidence = evidence.iter();
            evidence.any(|named| named.id == talk.evidence_id)
        });
        AiSkill {
            skill: asked.skill,
            current: given.filter_map(level).max(),
            claimed: own.and_then(level),
            text: own.map(|own| own.text.clone()).unwrap_or_default(),
            talks: about.cloned().collect(),
            earlier,
            evidence,
        }
    }

    /// First in the self-evaluation of the skill, and then in what the student wrote about the
    /// request as a whole.
    fn named(&self, own: Option<&Message>, general: &[Message]) -> Vec<(i64, String)> {
        let general = general.iter().filter(|message| message.is_student);
        let texts = own.into_iter().chain(general);
        let named = mentioned(texts.flat_map(|message| &message.text));
        let named = named.into_iter().map(|(id, label)| {
            let item = self.evidence.item(id);
            let name = item.map(|item| item.name.clone()).unwrap_or_default();
            (id, if name.is_empty() { label } else { name })
        });
        named.collect()
    }

    fn evidence(
        &self,
        id: i64,
        name: String,
        earlier: &[EarlierEvaluation],
        zone: &TimeZone,
    ) -> NamedEvidence {
        let item = self.evidence.item(id);
        let uses = earlier.iter().filter(|earlier| {
            earlier.request.is_some() && earlier.evidence.iter().any(|(used, _)| *used == id)
        });
        let used_before: Vec<(String, Date)> =
            uses.map(|used| (used.title.clone(), used.day)).collect();
        let last_use = used_before.iter().map(|(_, day)| *day).max();
        let changed = item.and_then(|item| local_day(&item.updated_at, zone));
        NamedEvidence {
            id,
            name,
            kind: item.map(|item| item.kind()),
            created: item.and_then(|item| local_day(&item.created_at, zone)),
            changed_after: changed.filter(|day| last_use.is_some_and(|used| *day > used)),
            used_before,
        }
    }

    fn earlier(
        &self,
        conversation: &Conversation,
        skill: &SkillConversation,
    ) -> Option<EarlierEvaluation> {
        let own = skill.by_student.first();
        let all = skill.by_student.iter().chain(&skill.by_assessors);
        let first = all.filter_map(|message| message.date).min();
        Some(EarlierEvaluation {
            day: match own {
                Some(own) => own.date?,
                None => first?,
            },
            request: conversation.request_id,
            title: conversation
                .title
                .clone()
                .unwrap_or_else(|| NO_TITLE.into()),
            status: match conversation.status.as_deref().unwrap_or_default() {
                "not_started" => "open, nog niet begonnen",
                "in_progress" => "open, in behandeling",
                "scored" => "beoordeeld",
                "denied" => "geweigerd",
                "not_scored" => "nog niet beoordeeld",
                _ => "",
            },
            own: own.cloned(),
            evidence: self.named(own, &conversation.general),
            assessments: skill.by_assessors.iter().rev().cloned().collect(),
        })
    }
}

fn level(message: &Message) -> Option<u8> {
    message.level.as_ref()?.parse().ok()
}
