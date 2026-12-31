//! What the pages under "Beheer" have in common.

use domain::Count;
use gpui::prelude::*;
use gpui::{Div, FontWeight, SharedString, Stateful, div, px};
use ui::theme::Label;
use ui::{theme, tooltip};

/// More people than this become "+3".
const MOST_AVATARS: usize = 8;

/// Something changed that other pages show too.
pub struct ListChanged;

/// "1 student", "2 studenten"
pub fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

pub fn card() -> Div {
    div()
        .rounded(px(12.))
        .border_1()
        .border_color(theme::border())
        .bg(theme::card())
}

pub fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(17.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

pub fn muted(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(14.))
        .text_color(theme::text_muted())
        .child(text.into())
}

/// "**8** semesters, waarvan **3** actief"
pub fn shown_count(count: Count) -> Div {
    let number = |value: usize| {
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(value.to_string())
    };
    let value = number(count.value).when(count.needs_attention, |value| {
        value.text_color(theme::attention())
    });
    let label = match count.active {
        Some(_) => format!("{}, waarvan", count.label),
        None => count.label.into(),
    };
    div()
        .flex()
        .gap(px(5.))
        .child(value)
        .child(label)
        .children(count.active.map(number))
        .when(count.active.is_some(), |shown| shown.child("actief"))
}

pub fn students_text(count: usize) -> String {
    counted(count, "student", "studenten")
}

/// The coloured square with a number, a code or initials.
pub fn block(text: impl Into<SharedString>, label: Label) -> Div {
    div()
        .size(px(48.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .bg(label.background)
        .text_color(label.text)
        .text_size(px(17.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

pub fn item_card(block: Div, texts: Div) -> Div {
    let head = div()
        .flex()
        .items_center()
        .gap(px(14.))
        .child(block)
        .child(texts.flex_1().min_w_0());
    card()
        .w(px(300.))
        .p(px(20.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(head)
}

pub fn avatars(names: &[&str]) -> Option<Div> {
    if names.is_empty() {
        return None;
    }
    let circle = |text: String| {
        let Label {
            background,
            text: colour,
        } = theme::initials();
        div()
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(background)
            .text_color(colour)
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text)
    };
    let shown = names.iter().take(MOST_AVATARS).enumerate();
    let shown = shown.map(|(place, name)| {
        circle(domain::initials(name))
            .id(("avatar", place))
            .tooltip(tooltip([name.to_string()]))
    });
    let more = names.len().saturating_sub(MOST_AVATARS);
    Some(
        div()
            .flex()
            .gap(px(4.))
            .children(shown)
            .when(more > 0, |row| row.child(circle(format!("+{more}")))),
    )
}

/// The question before something is deleted.
pub fn confirmation(
    title: String,
    consequence: String,
    cancel: Stateful<Div>,
    delete: Stateful<Div>,
) -> Div {
    card()
        .debug_selector(|| "confirmation".into())
        .border_color(theme::accent())
        .p(px(20.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(heading(title))
        .child(consequence)
        .child(div().flex().gap(px(8.)).child(cancel).child(delete))
}

/// What was just done.
pub fn note_line(note: SharedString) -> Div {
    div()
        .debug_selector(|| "note".into())
        .px(px(16.))
        .py(px(10.))
        .rounded(px(8.))
        .bg(theme::chosen())
        .child(note)
}

pub fn problem_line(problem: SharedString) -> Div {
    div()
        .debug_selector(|| "problem".into())
        .text_color(theme::accent())
        .child(problem)
}
