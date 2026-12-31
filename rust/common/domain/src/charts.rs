//! The evaluations of a group of students in time: per week (spec 029) and per day (spec 056).

#[cfg(test)]
mod tests;

use jiff::ToSpan;
use jiff::civil::Date;

use crate::progress::{dated, mondays};
use crate::{BlockKind, Category, Period, StudentRow};

/// How many evaluations were handed in in a week.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeekCount {
    /// The first week of the period is 1.
    pub number: usize,
    pub monday: Date,
    /// In the order of `BlockKind::ALL`.
    counts: [usize; 3],
}

impl WeekCount {
    pub fn count(&self, kind: BlockKind) -> usize {
        self.counts[kind as usize]
    }

    /// Without the kinds that are switched off (spec 051, F2).
    pub fn total(&self, hidden: &[BlockKind]) -> usize {
        let shown = BlockKind::ALL.into_iter();
        let shown = shown.filter(|kind| !hidden.contains(kind));
        shown.map(|kind| self.count(kind)).sum()
    }

    /// "W4, 21/9 – 27/9: 3 behaald, 0 ingediend bij collega, 2 ingediend bij mij"
    pub fn text(&self, hidden: &[BlockKind]) -> String {
        let shown = BlockKind::ALL.into_iter();
        let shown = shown.filter(|kind| !hidden.contains(kind));
        let counts = shown.map(|kind| {
            let label = kind.label().trim_end_matches(" (?)");
            format!("{} {label}", self.count(kind))
        });
        let counts: Vec<String> = counts.collect();
        format!(
            "{}: {}",
            week_text(self.number, self.monday),
            counts.join(", ")
        )
    }
}

/// "W4, 21/9 – 27/9"
pub(crate) fn week_text(number: usize, monday: Date) -> String {
    let sunday = monday.saturating_add(6.days());
    let short = |day: Date| format!("{}/{}", day.day(), day.month());
    format!("W{number}, {} – {}", short(monday), short(sunday))
}

/// Which evaluations count is decided by the progress rules.
pub fn week_counts<'a>(
    rows: impl IntoIterator<Item = &'a StudentRow>,
    period: Period,
) -> Vec<WeekCount> {
    let mondays = mondays(period).into_iter().enumerate();
    let mut weeks: Vec<WeekCount> = mondays
        .map(|(place, monday)| WeekCount {
            number: place + 1,
            monday,
            counts: [0; 3],
        })
        .collect();
    for row in rows {
        for (day, block) in dated(&row.progress, period) {
            if let Some(week) = weeks.iter_mut().rfind(|week| week.monday <= day) {
                week.counts[block.kind as usize] += 1;
            }
        }
    }
    weeks
}

/// The smallest of 1, 2, 5, 10, 20, … that reaches the highest value in at most so many steps.
pub fn round_step(highest: usize, most: usize) -> usize {
    let mut size = 1;
    loop {
        for step in [size, 2 * size, 5 * size] {
            if step * most >= highest {
                return step;
            }
        }
        size *= 10;
    }
}

/// The width of a swarm, in the unit of its places. The window scales it.
pub const SWARM_WIDTH: f32 = 1000.;
pub const SWARM_RADIUS: f32 = 5.;
/// Between two dots.
const SWARM_GAP: f32 = 1.;

/// One evaluation, on the day on which it was handed in.
#[derive(Clone, Debug, PartialEq)]
pub struct Dot {
    pub day: Date,
    pub category: Category,
    pub student: i64,
    pub request: Option<i64>,
    pub details: String,
    /// The middle of the dot, from the left.
    pub x: f32,
    /// The middle of the dot, from above.
    pub y: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swarm {
    pub dots: Vec<Dot>,
    /// Also of the kinds that are switched off.
    pub all: usize,
    pub height: f32,
}

/// Each evaluation is a dot; dots that would touch move up or down, around a line in the middle.
pub fn swarm<'a>(
    rows: impl IntoIterator<Item = &'a StudentRow>,
    period: Period,
    hidden: &[BlockKind],
) -> Swarm {
    let mondays = mondays(period);
    let Some(first) = mondays.first().copied() else {
        return Swarm::default();
    };
    let day_width = SWARM_WIDTH / (7 * mondays.len()) as f32;
    let mut all = 0;
    let mut dots = Vec::new();
    for row in rows {
        for (day, block) in dated(&row.progress, period) {
            all += 1;
            if hidden.contains(&block.kind) {
                continue;
            }
            let days = (day - first).get_days();
            dots.push(Dot {
                day,
                category: block.skill.category,
                student: row.id,
                request: block.selection.requests.first().copied(),
                details: format!("{} · {} {}", row.name, block.skill.code, block.details),
                x: (days as f32 + 0.5) * day_width,
                y: 0.,
            });
        }
    }
    // The categories of a day stay together.
    dots.sort_by(|a, b| (a.day, a.category, &a.details).cmp(&(b.day, b.category, &b.details)));
    spread(&mut dots);
    let highest = dots.iter().map(|dot| dot.y.abs()).fold(0., f32::max);
    let middle = highest + SWARM_RADIUS + 4.;
    for dot in &mut dots {
        dot.y += middle;
    }
    Swarm {
        dots,
        all,
        height: 2. * middle,
    }
}

/// Gives every dot, from left to right, the place closest to the middle that is still free.
fn spread(dots: &mut [Dot]) {
    let distance = 2. * SWARM_RADIUS + SWARM_GAP;
    let mut near: Vec<(f32, f32)> = Vec::new();
    for dot in dots {
        near.retain(|(x, _)| dot.x - x < distance);
        let above_and_below = near.iter().flat_map(|(x, y)| {
            let room = (distance.powi(2) - (dot.x - x).powi(2)).max(0.).sqrt();
            [y + room, y - room]
        });
        let mut places: Vec<f32> = [0.].into_iter().chain(above_and_below).collect();
        places.sort_by(|a, b| a.abs().total_cmp(&b.abs()).then(a.total_cmp(b)));
        let is_free = |place: &&f32| {
            let mut near = near.iter();
            near.all(|(x, y)| {
                (dot.x - x).powi(2) + (*place - y).powi(2) >= distance.powi(2) - 0.001
            })
        };
        dot.y = places.iter().find(is_free).copied().unwrap_or_default();
        near.push((dot.x, dot.y));
    }
}
