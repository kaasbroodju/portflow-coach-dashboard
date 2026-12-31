use gpui::prelude::*;
use gpui::{Div, SharedString, Stateful, div, px};

use crate::theme;

/// A choice that is on or off. The whole line can be clicked.
pub fn checkbox(label: impl Into<SharedString>, is_on: bool) -> Stateful<Div> {
    let label = label.into();
    let selector = label.to_string();
    let (fill, line) = if is_on {
        (theme::primary(), theme::primary())
    } else {
        (theme::card(), theme::text_muted())
    };
    let mark = div()
        .flex_none()
        .mt(px(3.))
        .size(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(line)
        .bg(fill)
        .text_size(px(12.))
        .text_color(theme::sidebar_text_strong())
        .when(is_on, |mark| mark.child("✓"));
    div()
        .id(label.clone())
        .debug_selector(move || selector)
        .flex()
        .gap(px(10.))
        .cursor_pointer()
        .child(mark)
        .child(div().flex_1().min_w_0().child(label))
}
