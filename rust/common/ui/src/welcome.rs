use gpui::prelude::*;
use gpui::{Context, SharedString, Window, div, px};

use crate::theme;

/// The first screen, until the dashboard has pages of its own.
pub struct Welcome {
    edition: SharedString,
}

impl Welcome {
    pub fn new(edition: impl Into<SharedString>) -> Self {
        Self {
            edition: edition.into(),
        }
    }

    pub fn edition(&self) -> &str {
        &self.edition
    }
}

impl Render for Welcome {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .bg(theme::sidebar())
            .text_color(theme::sidebar_text())
            .child(
                div()
                    .debug_selector(|| "wordmark".into())
                    .text_size(px(32.))
                    .text_color(theme::sidebar_text_strong())
                    .child(">_ portflow"),
            )
            .child(self.edition.clone())
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    #[gpui::test]
    fn draws_the_wordmark_inside_the_window(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Welcome::new("coach dashboard"));
        cx.run_until_parked();

        let wordmark = cx.debug_bounds("wordmark").expect("the wordmark is drawn");
        let window = cx.update(|window, _| window.viewport_size());
        assert!(wordmark.size.width > px(0.) && wordmark.size.height > px(0.));
        assert!(wordmark.right() <= window.width && wordmark.bottom() <= window.height);
    }
}
