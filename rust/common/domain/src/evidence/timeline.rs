//! The evidence as dots per skill, over the weeks of the period (spec 034, F2-F5).

use std::collections::BTreeMap;

use jiff::civil::Date;
use jiff::tz::TimeZone;

use super::{EvidenceKind, StudentEvidence, local_day};
use crate::{Period, Skill, date_text};

/// What was there on one day.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark<K> {
    /// From 0 at the start of the first week to 1 at the end of the last.
    pub place: f32,
    pub count: usize,
    /// None when they differ.
    pub kind: Option<K>,
    pub ids: Vec<i64>,
    pub lines: Vec<String>,
}

/// The marks of a row while they are collected.
pub(super) struct Marks<K>(BTreeMap<Date, Mark<K>>);

impl<K: PartialEq> Marks<K> {
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub fn add(&mut self, day: Date, id: i64, kind: K, line: String) {
        match self.0.get_mut(&day) {
            None => {
                let mark = Mark {
                    place: 0.,
                    count: 1,
                    kind: Some(kind),
                    ids: vec![id],
                    lines: vec![line],
                };
                self.0.insert(day, mark);
            }
            Some(mark) => {
                mark.count += 1;
                mark.kind = mark.kind.take().filter(|known| *known == kind);
                if !mark.ids.contains(&id) {
                    mark.ids.push(id);
                }
                mark.lines.push(line);
            }
        }
    }

    /// The oldest first.
    pub fn placed(self, period: Period) -> Vec<Mark<K>> {
        let first = first_monday(period);
        let days = |day: Date| (day - first).get_days() as f32;
        let span = ((days(period.end) / 7.).floor() + 1.) * 7.;
        let marks = self.0.into_iter().map(|(day, mark)| Mark {
            place: (days(day) + 0.5) / span,
            ..mark
        });
        marks.collect()
    }
}

fn first_monday(period: Period) -> Date {
    let days = i64::from(period.start.weekday().to_monday_zero_offset());
    period
        .start
        .checked_sub(jiff::Span::new().days(days))
        .unwrap_or(period.start)
}

pub(super) fn is_in(period: Period, day: Date) -> bool {
    period.start <= day && day <= period.end
}

#[derive(Clone, Debug, PartialEq)]
pub struct EvidenceRow {
    /// None for the evidence without a skill.
    pub skill: Option<Skill>,
    pub marks: Vec<Mark<EvidenceKind>>,
}

impl EvidenceRow {
    pub fn title(&self) -> &'static str {
        self.skill.map_or("Overig", |skill| skill.code)
    }

    pub fn explanation(&self) -> &'static str {
        let other = "Niet aan een vaardigheid gekoppeld";
        self.skill.map_or(other, |skill| skill.name)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EvidenceTimeline {
    /// One per skill, and then the others.
    pub rows: Vec<EvidenceRow>,
    /// How many pieces of evidence there are in the period.
    pub total: usize,
}

impl StudentEvidence {
    pub fn timeline(&self, skills: &[Skill], period: Period, zone: &TimeZone) -> EvidenceTimeline {
        let mut rows: Vec<(Option<Skill>, Marks<EvidenceKind>)> = skills
            .iter()
            .map(|skill| (Some(*skill), Marks::new()))
            .chain([(None, Marks::new())])
            .collect();
        let mut total = 0;
        let mut items: Vec<_> = self.items.iter().collect();
        items.sort_by_key(|item| (&item.created_at, item.id));
        for item in items {
            let day = local_day(&item.created_at, zone).filter(|day| is_in(period, *day));
            let Some(day) = day else {
                continue;
            };
            total += 1;
            let mut line = format!(
                "{} ({}), toegevoegd {}",
                item.shown_name(),
                item.kind().text(),
                date_text(day)
            );
            let updated = local_day(&item.updated_at, zone).filter(|updated| *updated != day);
            if let Some(updated) = updated {
                line += &format!(", laatste versie {}", date_text(updated));
            }
            if !item.collections.is_empty() {
                line += &format!(", collectie {}", item.collections);
            }
            line += ", ";
            line += &if item.skills.is_empty() {
                "geen vaardigheid".into()
            } else {
                item.skills.join(", ")
            };
            for (skill, marks) in &mut rows {
                let belongs = match skill {
                    Some(skill) => item.skills.iter().any(|code| code == skill.code),
                    None => item.skills.is_empty(),
                };
                if belongs {
                    marks.add(day, item.id, item.kind(), line.clone());
                }
            }
        }
        let rows = rows.into_iter().map(|(skill, marks)| EvidenceRow {
            skill,
            marks: marks.placed(period),
        });
        EvidenceTimeline {
            rows: rows.collect(),
            total,
        }
    }
}
