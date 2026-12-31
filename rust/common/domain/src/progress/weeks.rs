//! The evaluations of one student per week (spec 032, F3).

use jiff::ToSpan;
use jiff::civil::Date;

use crate::period::{date_text, day};
use crate::{
    Assessment, OverviewStore, PendingEvaluation, Period, Progress, Selection, Skill, StoreError,
};

/// From below to above in a week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BlockKind {
    Achieved,
    /// Handed in with a colleague of the user.
    WithColleague,
    WithMe,
}

/// The kinds that are not in the charts with weeks (spec 051, F4).
const HIDDEN_KINDS: &str = "week_chart_hidden";

impl BlockKind {
    pub const ALL: [Self; 3] = [Self::Achieved, Self::WithColleague, Self::WithMe];

    /// As it is stored.
    fn key(self) -> &'static str {
        match self {
            Self::Achieved => "achieved",
            Self::WithColleague => "pending_other",
            Self::WithMe => "pending",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Achieved => "behaald",
            Self::WithColleague => "ingediend bij collega (?)",
            Self::WithMe => "ingediend bij mij (?)",
        }
    }
}

/// One choice for every chart.
pub fn hidden_kinds(store: &(impl OverviewStore + ?Sized)) -> Vec<BlockKind> {
    let saved = store.saved_list(HIDDEN_KINDS).unwrap_or_default();
    let is_hidden = |kind: &BlockKind| saved.iter().any(|key| key == kind.key());
    BlockKind::ALL.into_iter().filter(is_hidden).collect()
}

/// Hides the kind, or shows it again.
pub fn toggle_kind(
    store: &(impl OverviewStore + ?Sized),
    kind: BlockKind,
) -> Result<(), StoreError> {
    let mut hidden = hidden_kinds(store);
    if hidden.contains(&kind) {
        hidden.retain(|known| *known != kind);
    } else {
        hidden.push(kind);
    }
    let hidden: Vec<&str> = hidden.into_iter().map(BlockKind::key).collect();
    store.save_list(HIDDEN_KINDS, &hidden)
}

/// One evaluation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub skill: Skill,
    pub kind: BlockKind,
    /// "OC 1", or "OC ?" while it is not assessed.
    pub label: String,
    pub details: String,
    /// What a click shows.
    pub selection: Selection,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Week {
    /// The first week of the period is 1.
    pub number: usize,
    pub monday: Date,
    /// The lowest one first.
    pub blocks: Vec<Block>,
}

impl Week {
    /// Without the kinds that are switched off (spec 051, F2).
    pub fn shown(&self, hidden: &[BlockKind]) -> Vec<&Block> {
        let blocks = self.blocks.iter();
        blocks
            .filter(|block| !hidden.contains(&block.kind))
            .collect()
    }
}

/// The weeks of the period, from Monday to Sunday. An evaluation is in the week in which it was
/// handed in; without a date it is left out. The progress has to be of the same period.
pub fn weeks(progress: &Progress, period: Period) -> Vec<Week> {
    let mut weeks: Vec<Week> = mondays(period)
        .into_iter()
        .enumerate()
        .map(|(place, monday)| Week {
            number: place + 1,
            monday,
            blocks: Vec::new(),
        })
        .collect();
    for (day, block) in dated(progress, period) {
        if let Some(week) = weeks.iter_mut().rfind(|week| week.monday <= day) {
            week.blocks.push(block);
        }
    }
    for week in &mut weeks {
        week.blocks.sort_by_key(|block| block.kind);
    }
    weeks
}

/// The first day of every week of the period.
pub(crate) fn mondays(period: Period) -> Vec<Date> {
    if period.start > period.end {
        return Vec::new();
    }
    let mondays = monday(period.start).series(1.week());
    mondays.take_while(|monday| *monday <= period.end).collect()
}

/// The evaluations with the day on which they were handed in, as far as that is in the period.
pub(crate) fn dated(progress: &Progress, period: Period) -> Vec<(Date, Block)> {
    let mut found = Vec::new();
    let mut add = |date: &str, block: Block| {
        let day = day(date).filter(|day| period.start <= *day && *day <= period.end);
        found.extend(day.map(|day| (day, block)));
    };
    for cell in &progress.cells {
        for evaluation in &cell.evaluations {
            add(&evaluation.submitted, achieved(cell.skill, evaluation));
        }
        if let Some(pending) = &cell.pending {
            add(&pending.date, handed_in(cell.skill, pending));
        }
    }
    found
}

fn monday(day: Date) -> Date {
    let days = i64::from(day.weekday().to_monday_zero_offset());
    day.saturating_sub(days.days())
}

fn known_date(date: &str) -> String {
    day(date).map_or_else(|| "datum onbekend".into(), date_text)
}

fn achieved(skill: Skill, evaluation: &Assessment) -> Block {
    let level = &evaluation.level;
    let mut details = format!(
        "{}: niveau {level}, ingediend {}",
        skill.name,
        known_date(&evaluation.submitted)
    );
    let assessed = day(&evaluation.date);
    if let Some(assessed) = assessed.filter(|_| assessed != day(&evaluation.submitted)) {
        details += &format!(", beoordeeld {}", date_text(assessed));
    }
    if let Some(assessor) = &evaluation.assessor {
        details += &format!(" door {assessor}");
    }
    Block {
        skill,
        kind: BlockKind::Achieved,
        label: format!("{} {level}", skill.code),
        details,
        selection: match evaluation.request_id {
            Some(id) => Selection::request(id),
            None => Selection {
                requests: Vec::new(),
                loose: vec![evaluation.id],
            },
        },
    }
}

fn handed_in(skill: Skill, pending: &PendingEvaluation) -> Block {
    let mut details = format!(
        "{}: {} {}, nog niet beoordeeld",
        skill.name,
        pending.submitted_to(),
        known_date(&pending.date)
    );
    if let Some(title) = pending.title.as_ref().filter(|title| !title.is_empty()) {
        details += &format!(" ({title})");
    }
    Block {
        skill,
        kind: if pending.to_me {
            BlockKind::WithMe
        } else {
            BlockKind::WithColleague
        },
        label: format!("{} ?", skill.code),
        details,
        selection: pending
            .request_id
            .map(Selection::request)
            .unwrap_or_default(),
    }
}
