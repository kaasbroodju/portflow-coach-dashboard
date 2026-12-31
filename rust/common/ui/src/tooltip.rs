use gpui::prelude::*;
use gpui::{AnyView, App, Context, FontWeight, SharedString, Window, div, px};

use crate::{FONT, theme};

/// The text beside the mouse. The first line is the title, if there are more.
struct Tooltip(Vec<SharedString>);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let has_title = self.0.len() > 1;
        let lines = self.0.iter().enumerate().map(|(place, line)| {
            let line = div().child(line.clone());
            line.when(has_title && place == 0, |line| {
                line.font_weight(FontWeight::SEMIBOLD)
            })
        });
        div()
            .debug_selector(|| "tooltip".into())
            .font_family(FONT)
            .max_w(px(480.))
            .px(px(12.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .rounded(px(8.))
            .bg(theme::sidebar())
            .text_color(theme::sidebar_text_strong())
            .text_size(px(12.))
            .children(lines)
    }
}

/// For `.tooltip(…)` of an element.
pub fn tooltip<T: Into<SharedString>>(
    lines: impl IntoIterator<Item = T>,
) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let lines: Vec<SharedString> = lines.into_iter().map(Into::into).collect();
    move |_, cx| cx.new(|_| Tooltip(lines.clone())).into()
}
