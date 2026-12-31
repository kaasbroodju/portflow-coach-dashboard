//! The diagram from request to skill to asked level to answer (spec 084, F1, F6, F8). Only the
//! places; the window draws it.

use super::{Answer, AskedAndGiven};
use crate::skills::{Category, Skill};

const WIDTH: f32 = 1000.;
/// Of a block.
const NODE: f32 = 12.;
/// Where the four steps are.
const COLUMNS: [f32; 4] = [0., 190., 470., 760.];
/// The flows together are about this high.
const HEIGHT: f32 = 640.;
/// The least room for a block, so that its label can be read.
const SLOT: f32 = 16.;
const GAP: f32 = 3.;
const SKILL_GAP: f32 = 14.;

#[derive(Clone, Debug, PartialEq)]
pub struct SankeyNode {
    pub x: f32,
    pub y: f32,
    pub height: f32,
    pub label: String,
    pub count: usize,
    /// None for all requests together.
    pub category: Option<Category>,
}

/// A flow between two blocks. It leaves and arrives horizontally.
#[derive(Clone, Debug, PartialEq)]
pub struct Ribbon {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub height: f32,
    pub category: Category,
    /// "PL · gevraagd 2 · gegeven 1: 1"
    pub text: String,
}

impl Ribbon {
    /// Whether a point is on the flow.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let ((x0, y0), (x1, y1)) = (self.from, self.to);
        if !(x0..=x1).contains(&x) {
            return false;
        }
        // The part of the way at which the curve is at x; it only goes forward.
        let middle = (x0 + x1) / 2.;
        let (mut low, mut high) = (0., 1.);
        for _ in 0..20 {
            let part: f32 = (low + high) / 2.;
            let rest = 1. - part;
            let at =
                x0 * rest.powi(3) + middle * 3. * part * rest * (rest + part) + x1 * part.powi(3);
            if at < x {
                low = part;
            } else {
                high = part;
            }
        }
        let arrived = low * low * (3. - 2. * low);
        let top = y0 + (y1 - y0) * arrived;
        (top..=top + self.height).contains(&y)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sankey {
    pub width: f32,
    pub height: f32,
    /// The width of a block.
    pub node: f32,
    pub nodes: Vec<SankeyNode>,
    pub ribbons: Vec<Ribbon>,
}

/// 0 to 4 first, then other scales, then without a level.
fn order(level: Option<&str>) -> (u8, u32, String) {
    match level.map(|level| (level, level.parse())) {
        None => (2, 0, String::new()),
        Some((_, Ok(number))) => (0, number, String::new()),
        Some((level, Err(_))) => (1, 0, level.into()),
    }
}

/// The blocks of one skill in one step, with how many there are of each.
struct Step<'a, T> {
    entries: Vec<(&'a T, usize, String)>,
}

impl<'a, T: PartialEq> Step<'a, T> {
    fn new(
        values: impl Iterator<Item = &'a T>,
        level: fn(&T) -> Option<&str>,
        label: fn(&T) -> String,
    ) -> Self {
        let mut entries: Vec<(&T, usize, String)> = Vec::new();
        for value in values {
            match entries.iter_mut().find(|(known, ..)| *known == value) {
                Some((_, count, _)) => *count += 1,
                None => entries.push((value, 1, label(value))),
            }
        }
        entries.sort_by_key(|(value, ..)| order(level(value)));
        Self { entries }
    }
}

struct Drawing {
    /// How high one unit is.
    unit: f32,
    nodes: Vec<SankeyNode>,
    ribbons: Vec<Ribbon>,
}

impl Drawing {
    fn thickness(&self, count: usize) -> f32 {
        (count as f32 * self.unit).max(1.)
    }

    fn slot(&self, count: usize) -> f32 {
        self.thickness(count).max(SLOT)
    }

    fn stack_height<T>(&self, step: &Step<T>) -> f32 {
        let slots = step.entries.iter().map(|(_, count, _)| self.slot(*count));
        slots.sum::<f32>() + GAP * (step.entries.len() as f32 - 1.)
    }

    /// Gives the top of the block.
    fn node(
        &mut self,
        column: usize,
        y: f32,
        count: usize,
        label: &str,
        category: Option<Category>,
    ) -> f32 {
        self.nodes.push(SankeyNode {
            x: COLUMNS[column],
            y,
            height: self.thickness(count),
            label: label.into(),
            count,
            category,
        });
        y
    }

    /// Blocks below each other, in the middle of the room of the skill.
    fn stack<T>(
        &mut self,
        column: usize,
        (top, room): (f32, f32),
        step: &Step<T>,
        category: Category,
    ) -> Vec<f32> {
        let mut y = top + (room - self.stack_height(step)) / 2.;
        let mut tops = Vec::new();
        for (_, count, label) in &step.entries {
            let slot = self.slot(*count);
            let at = y + (slot - self.thickness(*count)) / 2.;
            tops.push(self.node(column, at, *count, label, Some(category)));
            y += slot + GAP;
        }
        tops
    }

    /// From the block in this column to the next one.
    fn ribbon(
        &mut self,
        column: usize,
        (from, to): (f32, f32),
        count: usize,
        category: Category,
        text: String,
    ) {
        self.ribbons.push(Ribbon {
            from: (COLUMNS[column] + NODE, from),
            to: (COLUMNS[column + 1], to),
            height: self.thickness(count),
            category,
            text: format!("{text}: {count}"),
        });
    }
}

/// None when there is nothing to show. Every answer is one block per skill, whatever level was
/// asked.
pub fn sankey(skills: &[Skill], answers: &[AskedAndGiven]) -> Option<Sankey> {
    if answers.is_empty() {
        return None;
    }
    let mut drawing = Drawing {
        unit: (HEIGHT / answers.len() as f32).clamp(1., 24.),
        nodes: Vec::new(),
        ribbons: Vec::new(),
    };
    let mut y = 0.;
    // The top, the number and the skill of each block of a skill.
    let mut of_skills: Vec<(f32, usize, &Skill)> = Vec::new();
    for skill in skills {
        let of_skill = answers.iter().filter(|answer| answer.skill == *skill);
        let of_skill: Vec<&AskedAndGiven> = of_skill.collect();
        if of_skill.is_empty() {
            continue;
        }
        let asked = Step::new(
            of_skill.iter().map(|answer| &answer.asked),
            |level| level.as_deref(),
            |level| match level {
                None => "geen niveau gevraagd".into(),
                Some(level) => format!("gevraagd {level}"),
            },
        );
        let given = Step::new(
            of_skill.iter().map(|answer| &answer.answer),
            |answer| match answer {
                Answer::Level(level) => Some(level),
                Answer::Denied => None,
            },
            |answer| match answer {
                Answer::Level(level) => format!("gegeven {level}"),
                Answer::Denied => "geweigerd".into(),
            },
        );
        let count = of_skill.len();
        let room = drawing.stack_height(&asked);
        let room = room.max(drawing.stack_height(&given));
        let room = room.max(drawing.thickness(count));
        let category = skill.category;
        let asked_tops = drawing.stack(2, (y, room), &asked, category);
        let given_tops = drawing.stack(3, (y, room), &given, category);
        let top = y + (room - drawing.thickness(count)) / 2.;
        drawing.node(1, top, count, skill.code, Some(category));
        of_skills.push((top, count, skill));

        let mut leaving = top;
        let mut arriving = given_tops;
        for ((asked, count, label), top) in asked.entries.iter().zip(asked_tops) {
            let text = format!("{} · {label}", skill.code);
            drawing.ribbon(1, (leaving, top), *count, category, text.clone());
            leaving += drawing.thickness(*count);
            let mut from = top;
            for ((answer, _, label), to) in given.entries.iter().zip(&mut arriving) {
                let both =
                    |unit: &&&AskedAndGiven| unit.asked == **asked && unit.answer == **answer;
                let count = of_skill.iter().filter(both).count();
                if count > 0 {
                    let text = format!("{text} · {label}");
                    drawing.ribbon(2, (from, *to), count, category, text);
                    from += drawing.thickness(count);
                    *to += drawing.thickness(count);
                }
            }
        }
        y += room + SKILL_GAP;
    }
    let (first, ..) = of_skills.first()?;
    let (last, count, _) = of_skills.last()?;
    let end = last + drawing.thickness(*count);
    let all = drawing.thickness(answers.len());
    let mut from = drawing.node(
        0,
        (first + end - all) / 2.,
        answers.len(),
        "aanvragen",
        None,
    );
    for (top, count, skill) in of_skills {
        drawing.ribbon(0, (from, top), count, skill.category, skill.code.into());
        from += drawing.thickness(count);
    }
    Some(Sankey {
        width: WIDTH,
        height: y,
        node: NODE,
        nodes: drawing.nodes,
        ribbons: drawing.ribbons,
    })
}
