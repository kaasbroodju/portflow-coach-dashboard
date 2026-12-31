//! What the pages with evaluations have in common.

use domain::{AskedSkill, Category, Cell, CellColour, RequestLine, Skill, TextBlock};
use gpui::prelude::*;
use gpui::{Div, FontWeight, SharedString, Stateful, div, px};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use ui::theme::{self, Label};
use ui::{OnEvidence, rich_text, rich_text_with_evidence, tooltip};

use crate::parts::{avatar, card, heading, muted};

pub fn today() -> Date {
    TimeZone::system().to_datetime(Timestamp::now()).date()
}

/// The colours of a kind, and that of its "?".
pub fn colours(kind: &str) -> (Label, gpui::Rgba) {
    let label = match kind {
        "n0" => theme::no_evaluation(),
        "n1" => theme::one_evaluation(),
        "n2" => theme::two_evaluations(),
        "pending" => return (theme::waits_for_me(), theme::waits_for_me_mark()),
        "pending_other" => {
            return (
                theme::waits_for_colleague(),
                theme::waits_for_colleague_mark(),
            );
        }
        _ => theme::empty(),
    };
    (label, label.text)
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

/// "2026-10-27" becomes "27-10-2026".
fn shown_date(date: &str) -> String {
    let day = date.get(..10).and_then(|day| {
        let day: jiff::civil::Date = day.parse().ok()?;
        Some(day.strftime("%d-%m-%Y").to_string())
    });
    match day {
        Some(day) => day,
        None if date.is_empty() => "datum onbekend".into(),
        None => date.into(),
    }
}

/// Spec 001, F9.
fn details(cell: &Cell) -> Vec<String> {
    let evaluations = cell.evaluations.iter().map(|evaluation| {
        let date = shown_date(&evaluation.date);
        let assessor = evaluation.assessor.as_deref().unwrap_or("onbekend");
        format!("Niveau {} · {date} · {assessor}", evaluation.level)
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

/// The levels of a skill (spec 001, F6, F7, F9).
pub fn level_cell(
    id: usize,
    selector: String,
    cell: &Cell,
    colours_off: &[String],
) -> Stateful<Div> {
    let kind = match (&cell.pending, cell.colour()) {
        (Some(pending), _) if pending.to_me => "pending",
        (Some(_), _) => "pending_other",
        (None, CellColour::None) => "n0",
        (None, CellColour::One) => "n1",
        (None, CellColour::TwoOrMore) => "n2",
        (None, CellColour::Grey | CellColour::NoAccess) => "",
    };
    let (mut colour, mut mark) = colours(kind);
    if colours_off.iter().any(|off| off == kind) {
        colour = theme::plain();
        mark = colour.text;
    }
    let text = cell.text();
    // Only the "?" has a colour of its own.
    let (levels, has_mark) = match text.strip_suffix('?') {
        Some(levels) if cell.pending.is_some() => (levels.to_string(), true),
        _ => (text, false),
    };
    let label = div()
        .id(("cell", id))
        .debug_selector(|| selector)
        .min_w(px(38.))
        .h(px(24.))
        .px(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(colour.text)
        .child(levels)
        .when(has_mark, |label| {
            label.child(
                div()
                    .text_color(mark)
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .child("?"),
            )
        });
    let label = if cell.colour() == CellColour::NoAccess {
        label
            .font_weight(FontWeight::NORMAL)
            .text_color(theme::text_faint())
    } else {
        label.bg(colour.background)
    };
    let details = details(cell);
    label.when(!details.is_empty(), |label| label.tooltip(tooltip(details)))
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

/// A card with lines, and their number behind the title. Without lines it says why.
pub fn list_card(title: &'static str, lines: Vec<Stateful<Div>>, empty: &'static str) -> Div {
    let count = lines.len();
    let head = div()
        .px(px(24.))
        .py(px(18.))
        .flex()
        .items_center()
        .gap(px(6.))
        .child(heading(title))
        .when(count > 0, |head| {
            let selector = format!("{title} · {count}");
            head.child(muted(format!("· {count}")).debug_selector(|| selector))
        });
    card()
        .flex_none()
        .flex()
        .flex_col()
        .child(head)
        .children(lines)
        .when(count == 0, |card| {
            let empty = muted(empty).debug_selector(|| empty.into());
            card.child(empty.px(px(24.)).pb(px(20.)))
        })
}

pub fn list_line(id: impl Into<gpui::ElementId>, selector: String) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(|| selector)
        .px(px(24.))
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

/// When it was handed in, and how long it waits.
pub fn line_dates(line: &RequestLine) -> [Div; 2] {
    let submitted = div()
        .w(px(150.))
        .flex_none()
        .text_size(px(13.))
        .text_color(theme::text_muted())
        .child(line.submitted_text());
    let waiting = div()
        .w(px(70.))
        .flex_none()
        .flex()
        .justify_end()
        .font_weight(FontWeight::SEMIBOLD)
        .child(line.waiting(today()));
    [submitted, waiting]
}

/// An open request of any student (spec 030, F1; spec 052, F4).
pub fn request_line(place: usize, line: &RequestLine) -> Stateful<Div> {
    let with = (!line.to_me).then(|| {
        div()
            .flex_basis(px(140.))
            .flex_grow(1.)
            .min_w_0()
            .text_size(px(13.))
            .text_color(theme::waits_for_colleague().text)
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
        .children(line_dates(line))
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
