//! What the pages under "Beheer" have in common.

use domain::{Count, Direction};
use gpui::prelude::*;
use gpui::{
    Deferred, Div, FontWeight, Point, SharedString, Stateful, Window, anchored, deferred, div, px,
};
use ui::theme::Label;
use ui::{Emphasis, button, theme, tooltip};

/// More people than this become "+3".
const MOST_AVATARS: usize = 8;

/// Something changed that other pages show too.
pub struct ListChanged;

/// Opens the page of this student (spec 032, F1).
pub struct OpenStudent(pub i64);

/// One load at a time. During a fetch round a page is asked to reload after every student.
#[derive(Default)]
pub struct Loading {
    is_busy: bool,
    is_outdated: bool,
}

impl Loading {
    /// False when it is busy: then `finish` says to load again.
    pub fn start(&mut self) -> bool {
        self.is_outdated = self.is_busy;
        !std::mem::replace(&mut self.is_busy, true)
    }

    /// Whether something changed during the loading.
    pub fn finish(&mut self) -> bool {
        self.is_busy = false;
        std::mem::take(&mut self.is_outdated)
    }
}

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

/// The title of a card (spec 002, F20).
pub fn heading(text: impl Into<SharedString>) -> Div {
    title(text, 20.)
}

/// The title of a card in a grid, a panel at the side or a question.
pub fn small_heading(text: impl Into<SharedString>) -> Div {
    title(text, 18.)
}

/// The title of a part in a card.
pub fn subheading(text: impl Into<SharedString>) -> Div {
    title(text, 16.)
}

fn title(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// Wider than this, the parts of a line are too far apart (spec 087, R16).
pub const READING_WIDTH: f32 = 1120.;

/// The cards of a page below each other. `table` is what a table on the page needs.
pub fn page_content(table: Option<f32>) -> Div {
    div()
        .flex_none()
        .w_full()
        .max_w(px(READING_WIDTH.max(table.unwrap_or_default())))
        .flex()
        .flex_col()
        .gap(px(24.))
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
        .items_start()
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

/// The initials of a person in a circle.
pub fn avatar(text: String) -> Div {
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
}

pub fn avatars(names: &[&str]) -> Option<Div> {
    if names.is_empty() {
        return None;
    }
    let shown = names.iter().take(MOST_AVATARS).enumerate();
    let shown = shown.map(|(place, name)| {
        avatar(domain::initials(name))
            .id(("avatar", place))
            .tooltip(tooltip([name.to_string()]))
    });
    let more = names.len().saturating_sub(MOST_AVATARS);
    Some(
        div()
            .flex()
            .gap(px(4.))
            .children(shown)
            .when(more > 0, |row| row.child(avatar(format!("+{more}")))),
    )
}

/// One of the ways to add something, with the button that starts it.
pub fn way_card(title: &'static str, hint: impl Into<SharedString>, button: Stateful<Div>) -> Div {
    card()
        .w(px(300.))
        .p(px(24.))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(12.))
        .child(small_heading(title))
        .child(muted(hint))
        .child(div().flex_1())
        .child(button)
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
        .child(small_heading(title))
        .child(consequence)
        .child(div().flex().gap(px(8.)).child(cancel).child(delete))
}

/// For something that is not often needed.
pub fn text_link(label: &'static str) -> Stateful<Div> {
    div()
        .id(label)
        .debug_selector(|| label.into())
        .cursor_pointer()
        .text_size(px(13.))
        .text_color(theme::text_muted())
        .hover(|style| style.underline())
        .child(label)
}

/// Above a field: what it is for, and at the right the link that copies its text.
pub fn copy_line(label: impl Into<SharedString>, copy: Stateful<Div>, is_copied: bool) -> Div {
    let copied = muted("Gekopieerd").text_size(px(13.));
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .flex_1()
                .font_weight(FontWeight::SEMIBOLD)
                .child(label.into()),
        )
        .when(is_copied, |line| {
            line.child(copied.debug_selector(|| "Gekopieerd".into()))
        })
        .child(copy)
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

/// Moves a line of a list one place, with "↑" or "↓". Faint at the end of the list.
pub fn move_button(direction: Direction, name: &str, is_possible: bool) -> Stateful<Div> {
    let (arrow, way) = match direction {
        Direction::Up => ("↑", "omhoog"),
        Direction::Down => ("↓", "omlaag"),
    };
    let selector = format!("{way} {name}");
    div()
        .id(way)
        .debug_selector(|| selector)
        .px(px(9.))
        .py(px(5.))
        .rounded(px(8.))
        .text_color(if is_possible {
            theme::text()
        } else {
            theme::dot_grey()
        })
        .when(is_possible, |button| {
            button
                .cursor_pointer()
                .hover(|style| style.bg(theme::page()))
        })
        .child(arrow)
}

/// A button on a line of a list; `name` tells the lines apart.
pub fn line_button(label: &'static str, name: &str) -> Stateful<Div> {
    let selector = format!("{label} {name}");
    button(label, Emphasis::Quiet).debug_selector(|| selector)
}

/// A line of a list with a code, texts and buttons.
pub fn list_line(code: &str) -> Div {
    let code = div()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(6.))
        .bg(theme::page())
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(code.to_string());
    div()
        .py(px(8.))
        .flex()
        .items_center()
        .gap(px(14.))
        .border_t_1()
        .border_color(theme::border())
        .child(div().w(px(170.)).flex_none().flex().child(code))
}

/// The counts at the top of a page.
pub fn counts_bar(counts: impl IntoIterator<Item = Count>) -> Div {
    card()
        .flex_none()
        .px(px(20.))
        .py(px(14.))
        .flex()
        .items_center()
        .gap(px(28.))
        .children(counts.into_iter().map(shown_count))
}

/// A field with its label above it.
pub fn labelled(label: impl Into<SharedString>, field: impl IntoElement) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(4.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(label.into()))
        .child(field)
}

/// A question over the whole window, also when the part that asks it is scrolled.
pub fn question_window(
    selector: &'static str,
    title: &'static str,
    width: f32,
    body: Div,
    foot: Div,
    window: &Window,
) -> Deferred {
    let size = window.viewport_size();
    let body = div()
        .id("question")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(px(24.))
        .child(body);
    let foot = div()
        .px(px(24.))
        .pt(px(16.))
        .border_t_1()
        .border_color(theme::border())
        .child(foot);
    let dialog = div()
        .debug_selector(|| selector.into())
        .w(px(width))
        .max_w(size.width - px(40.))
        .max_h(size.height - px(40.))
        .py(px(20.))
        .flex()
        .flex_col()
        .gap(px(14.))
        .rounded(px(12.))
        .bg(theme::card())
        .text_size(px(14.))
        .shadow_lg()
        .child(small_heading(title).px(px(24.)))
        .child(body)
        .child(foot);
    let shown = div()
        .occlude()
        .w(size.width)
        .h(size.height)
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::shade())
        .child(dialog);
    deferred(anchored().position(Point::default()).child(shown)).with_priority(2)
}

/// The round of a choice.
pub fn radio(is_chosen: bool) -> Div {
    div()
        .size(px(16.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(theme::text_muted())
        .when(is_chosen, |round| {
            round.child(div().size(px(8.)).rounded_full().bg(theme::primary()))
        })
}

pub fn radio_line(label: &'static str, is_chosen: bool) -> Stateful<Div> {
    div()
        .id(label)
        .debug_selector(|| label.into())
        .py(px(5.))
        .flex()
        .items_center()
        .gap(px(10.))
        .cursor_pointer()
        .child(radio(is_chosen))
        .child(label)
}
