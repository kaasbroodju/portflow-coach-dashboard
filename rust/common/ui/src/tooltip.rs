use gpui::prelude::*;
use gpui::{AnyView, App, Context, FontWeight, SharedString, Window, div, px};

use crate::{FONT, theme};

/// The text beside the mouse. The first line is the title, if there are more.
struct Tooltip(Vec<SharedString>);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let has_title = self.0.len() > 1;
        let lines = self.0.iter().enumerate().map(|(place, line)| {
            // Its own limit, or the box would be too low for text of more lines.
            let line = div().max_w(px(456.)).child(line.clone());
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{Modifiers, TestAppContext, point};

    use super::*;

    struct Page(SharedString);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let shown = div().id("place").size(px(50.));
            shown.tooltip(tooltip([self.0.clone()]))
        }
    }

    #[gpui::test]
    fn is_high_enough_for_a_long_text(cx: &mut TestAppContext) {
        let mut height = |text: &str| {
            let text = SharedString::from(text.to_string());
            let (_, cx) = cx.add_window_view(|_, _| Page(text));
            cx.run_until_parked();
            cx.simulate_mouse_move(point(px(10.), px(10.)), None, Modifiers::none());
            cx.executor().advance_clock(Duration::from_secs(2));
            cx.run_until_parked();
            cx.debug_bounds("tooltip").unwrap().size.height
        };
        let one_line = height("Kort");
        assert!(height(&"Een lange zin. ".repeat(12)) > one_line * 1.4);
    }
}
