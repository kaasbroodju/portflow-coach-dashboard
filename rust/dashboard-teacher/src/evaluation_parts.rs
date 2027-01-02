//! What the pages with evaluations have in common.

use domain::{
    AskedSkill, Category, Cell, CellColour, ColourScheme, LevelKind, PendingEvaluation,
    RequestLine, Skill, Slot, TextBlock, date_text,
};
use gpui::prelude::*;
use gpui::{Div, FontWeight, SharedString, Stateful, div, px};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use ui::theme::{self, Label};
use ui::{OnEvidence, rich_text, rich_text_with_evidence, tooltip};

use crate::level_colours::{LevelColours, coloured};
use crate::parts::{avatar, card, heading, muted};

pub fn today() -> Date {
    TimeZone::system().to_datetime(Timestamp::now()).date()
}

pub fn tag(text: impl Into<gpui::SharedString>, colours: Label) -> Div {
    div()
        .flex_none()
        .px(px(7.))
        .rounded_full()
        .bg(colours.background)
        .text_color(colours.text)
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// "2026-10-07" becomes "7-10-2026".
fn shown_date(date: &str) -> String {
    let day = date.get(..10).and_then(|day| {
        let day: jiff::civil::Date = day.parse().ok()?;
        Some(date_text(day))
    });
    match day {
        Some(day) => day,
        None if date.is_empty() => "datum onbekend".into(),
        None => date.into(),
    }
}

/// Spec 001, F9; spec 044, F4.
fn details(cell: &Cell, has_moments: bool) -> Vec<String> {
    let shown = if has_moments {
        &cell.moments
    } else {
        &cell.evaluations
    };
    let evaluations = shown.iter().enumerate().map(|(place, evaluation)| {
        let date = shown_date(&evaluation.date);
        let assessor = evaluation.assessor.as_deref().unwrap_or("onbekend");
        let level = &evaluation.level;
        let level = match (has_moments, level.is_empty()) {
            (false, _) => format!("Niveau {level}"),
            (true, false) => format!("Peilmoment {} · niveau {level}", place + 1),
            (true, true) => format!(
                "Peilmoment {} · geen niveau ingevuld (startniveau, 1 of 2)",
                place + 1
            ),
        };
        format!("{level} · {date} · {assessor}")
    });
    let pending = cell.pending.iter().map(|pending| {
        let title = pending.title.as_deref().filter(|title| !title.is_empty());
        format!(
            "? {} · {} {}",
            title.unwrap_or("Evaluatieverzoek"),
            pending.submitted_to(),
            shown_date(&pending.date),
        )
    });
    let lines: Vec<String> = evaluations.chain(pending).collect();
    if lines.is_empty() {
        return lines;
    }
    [cell.skill.name.to_string()]
        .into_iter()
        .chain(lines)
        .collect()
}

fn waits_with(pending: &PendingEvaluation) -> LevelKind {
    if pending.to_me {
        LevelKind::WithMe
    } else {
        LevelKind::WithColleague
    }
}

fn mark(colour: gpui::Rgba) -> Div {
    div()
        .text_color(colour)
        .font_weight(FontWeight::EXTRA_BOLD)
        .child("?")
}

/// The levels of a skill (spec 001, F6, F7, F9).
pub fn level_cell(
    id: usize,
    selector: String,
    cell: &Cell,
    colours: &LevelColours,
) -> Stateful<Div> {
    let has_moments = colours.scheme == ColourScheme::Hcai && cell.has_access();
    let label = if has_moments {
        moments(cell, colours)
    } else {
        levels(cell, colours)
    };
    let details = details(cell, has_moments);
    label
        .h(px(24.))
        .id(("cell", id))
        .debug_selector(|| selector)
        .when(!details.is_empty(), |label| label.tooltip(tooltip(details)))
}

fn levels(cell: &Cell, colours: &LevelColours) -> Div {
    let kind = match (&cell.pending, cell.colour()) {
        (Some(pending), _) => Some(waits_with(pending)),
        (None, CellColour::None) => Some(LevelKind::NoEvaluation),
        (None, CellColour::One) => Some(LevelKind::OneEvaluation),
        (None, CellColour::TwoOrMore) => Some(LevelKind::TwoEvaluations),
        (None, CellColour::Grey | CellColour::NoAccess) => None,
    };
    let text = cell.text();
    // Only the "?" has a colour of its own.
    let (levels, has_mark) = match text.strip_suffix('?') {
        Some(levels) if cell.pending.is_some() => (levels.to_string(), true),
        _ => (text, false),
    };
    let label = match kind {
        Some(kind) => {
            let colour = colours.shown(kind);
            let of_mark = colour.map_or(theme::plain().text, |(_, mark)| mark);
            coloured(colour.map(|(label, _)| label))
                .font_weight(FontWeight::SEMIBOLD)
                .child(levels)
                .when(has_mark, |label| label.child(mark(of_mark)))
        }
        None if cell.has_access() => div().bg(theme::page()),
        None => div().child(levels).text_color(theme::text_faint()),
    };
    label
        .min_w(px(38.))
        .px(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
}

/// A place per moment of assessment (spec 044, F4).
fn moments(cell: &Cell, colours: &LevelColours) -> Div {
    let places = cell.slots().into_iter().enumerate();
    let places = places.map(|(place, slot)| {
        let label = match slot {
            Slot::Moment(moment) => {
                let kind = LevelKind::Moment((place + 1).min(4) as u8);
                let colour = colours.shown(kind).map(|(label, _)| label);
                let level = match moment.level.as_str() {
                    "" => "–".to_string(),
                    level => level.to_string(),
                };
                coloured(colour).child(level)
            }
            Slot::Pending(pending) => {
                let colour = colours.shown(waits_with(pending));
                let of_mark = colour.map_or(theme::plain().text, |(_, mark)| mark);
                coloured(colour.map(|(label, _)| label)).child(mark(of_mark))
            }
            Slot::Empty => div().bg(theme::page()),
        };
        label
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
    });
    div()
        .w(px(colours.cell_width() - 6.))
        .flex()
        .gap(px(2.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .children(places)
}

/// Spec 062, F1.
pub fn skill_code(place: usize, skill: &Skill) -> Stateful<Div> {
    let colours = theme::skill_code(skill.category);
    div()
        .id(("skill", place))
        .flex_none()
        .px(px(7.))
        .py(px(1.))
        .rounded(px(6.))
        .bg(colours.background)
        .text_color(colours.text)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(skill.code)
        .tooltip(tooltip([skill.name]))
}

pub fn category_name(category: Category) -> &'static str {
    match category {
        Category::Product => "product",
        Category::Social => "sociaal",
        Category::Personal => "persoonsvormend",
    }
}

/// On both sides of a line in a card.
pub const SIDE: f32 = 32.;

/// A card with lines, and their number behind the title. Without lines it says why.
pub fn list_card(title: &'static str, lines: Vec<Stateful<Div>>, empty: &'static str) -> Div {
    let count = lines.len();
    let number = (count > 0).then(|| {
        let selector = format!("{title} · {count}");
        muted(format!("· {count}")).debug_selector(|| selector)
    });
    card_with_lines(heading(title), number, lines, empty)
}

/// Without the number: the menu shows that one.
pub fn uncounted_list_card(
    title: &'static str,
    lines: Vec<Stateful<Div>>,
    empty: &'static str,
) -> Div {
    let title = heading(title).debug_selector(|| title.into());
    card_with_lines(title, None, lines, empty)
}

fn card_with_lines(
    title: Div,
    number: Option<Div>,
    lines: Vec<Stateful<Div>>,
    empty: &'static str,
) -> Div {
    let is_empty = lines.is_empty();
    let head = div()
        .px(px(SIDE))
        .py(px(18.))
        .flex()
        .items_center()
        .gap(px(6.))
        .child(title)
        .children(number);
    card()
        .flex_none()
        .flex()
        .flex_col()
        .child(head)
        .children(lines)
        .when(is_empty, |card| {
            let empty = muted(empty).debug_selector(|| empty.into());
            card.child(empty.px(px(SIDE)).pb(px(20.)))
        })
}

pub fn list_line(id: impl Into<gpui::ElementId>, selector: String) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(|| selector)
        .px(px(SIDE))
        .py(px(9.))
        .flex()
        .items_center()
        .gap(px(14.))
        .border_t_1()
        .border_color(theme::border())
        .text_size(px(14.))
}

/// The title with a mark behind it, and a text below; the line may be too short for them.
pub fn line_title(
    title: impl Into<SharedString>,
    mark: Option<&'static str>,
    below: impl Into<SharedString>,
) -> Div {
    let below = below.into();
    div()
        .flex_basis(px(200.))
        .flex_grow(1.4)
        .flex_shrink_1()
        .min_w_0()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.into()),
                )
                .children(mark.map(|mark| tag(mark, theme::role()).debug_selector(|| mark.into()))),
        )
        .when(!below.is_empty(), |texts| {
            texts.child(
                div()
                    .truncate()
                    .text_color(theme::text_muted())
                    .child(below),
            )
        })
}

/// The skills of a request, or why there are none.
pub fn line_skills(line: &RequestLine) -> Div {
    let skills = line.skills.iter().enumerate();
    let skills = skills.map(|(place, skill)| skill_code(place, skill));
    let reason = line.no_skills.map(|reason| {
        muted(reason.text())
            .id("reason")
            .debug_selector(|| reason.text().into())
            .when_some(reason.explanation(), |reason, explanation| {
                reason.tooltip(tooltip([explanation]))
            })
    });
    div()
        .flex_basis(px(160.))
        .flex_grow(1.)
        .min_w_0()
        .flex()
        .flex_wrap()
        .gap(px(4.))
        .when(line.is_full_assessment, |skills| {
            skills.child(tag("Assessment ingeleverd", theme::assessment()))
        })
        .children(skills)
        .children(reason)
}

/// The one moment of a line, such as "5 dagen geleden"; the exact days are in the tooltip
/// (spec 087).
pub fn line_moment(text: String, days: Vec<String>) -> Stateful<Div> {
    let selector = text.clone();
    div()
        .id("moment")
        .debug_selector(|| selector)
        .w(px(150.))
        .flex_none()
        .flex()
        .justify_end()
        .child(text)
        .when(!days.is_empty(), |moment| moment.tooltip(tooltip(days)))
}

/// How long ago it was handed in.
pub fn line_waiting(line: &RequestLine) -> Stateful<Div> {
    let day = line.submitted_text().into_iter().collect();
    line_moment(line.waiting(today()), day).font_weight(FontWeight::SEMIBOLD)
}

/// An open request of any student (spec 030, F1; spec 052, F4).
pub fn request_line(place: usize, line: &RequestLine) -> Stateful<Div> {
    let with = (!line.to_me).then(|| {
        div()
            .flex_basis(px(140.))
            .flex_grow(1.)
            .min_w_0()
            .text_size(px(13.))
            .text_color(theme::with_colleague())
            .child(line.with.clone())
    });
    list_line(place, format!("verzoek {}", line.title))
        .child(avatar(domain::initials(&line.student_name)))
        .child(line_title(
            line.student_name.clone(),
            None,
            line.title.clone(),
        ))
        .child(line_skills(line))
        .children(with)
        .child(line_waiting(line))
}

/// "vraagt 2"
pub fn claimed_text(verb: &str, level: Option<u8>) -> String {
    match level {
        Some(level) => format!("{verb} {level}"),
        None => format!("{verb} –"),
    }
}

/// "gildemeester beoordeelt · student vraagt 2" (spec 055, F7).
pub fn assessor_text(asked: &AskedSkill) -> String {
    let assessor = match asked.skill.category {
        Category::Product => "gildemeester",
        Category::Social | Category::Personal => "coach",
    };
    let claimed = claimed_text("student vraagt", asked.claimed);
    format!("{assessor} beoordeelt · {claimed}")
}

/// What someone wrote, with who and when above it. The caller gives it its colour and place.
pub fn bubble(
    id: impl Into<gpui::ElementId>,
    author: &str,
    about: String,
    version: Option<i64>,
    text: &[TextBlock],
    on_evidence: Option<OnEvidence>,
) -> Stateful<Div> {
    let selector = format!("{author} · {about}");
    let version = version.map(|version| {
        let hint = format!("Bij versie {version} van het bewijsstuk");
        tag(format!("V{version}"), theme::empty())
            .id("version")
            .tooltip(tooltip([hint]))
    });
    let head = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(5.))
        .text_size(px(12.))
        .text_color(theme::text_muted())
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(author.to_string()),
        )
        .child(format!("· {about}"))
        .children(version);
    div()
        .id(id)
        .debug_selector(|| selector)
        .px(px(12.))
        .py(px(10.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(8.))
        .child(head)
        .when(text.is_empty(), |shown| shown.child(muted("(geen tekst)")))
        .child(match on_evidence {
            Some(on_evidence) => rich_text_with_evidence("text", text, on_evidence),
            None => rich_text("text", text),
        })
}
