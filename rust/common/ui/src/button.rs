use gpui::prelude::*;
use gpui::{Div, SharedString, Stateful, div, px};

use crate::theme;

/// How much a button stands out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Emphasis {
    /// The step that makes most sense now.
    Primary,
    Plain,
    /// For what is on every card or line.
    Quiet,
    /// A step that cannot be undone.
    Caution,
}

pub fn button(label: impl Into<SharedString>, emphasis: Emphasis) -> Stateful<Div> {
    let label = label.into();
    let selector = label.to_string();
    let shape = div()
        .id(label.clone())
        .debug_selector(move || selector)
        .px(px(14.))
        .py(px(7.))
        .rounded(px(8.))
        .border_1()
        .text_size(px(14.))
        .cursor_pointer()
        .child(label);
    match emphasis {
        Emphasis::Primary => shape
            .bg(theme::primary())
            .border_color(theme::primary())
            .text_color(theme::sidebar_text_strong())
            .hover(|style| style.bg(theme::primary_hover())),
        Emphasis::Plain => shape
            .bg(theme::card())
            .border_color(theme::border())
            .text_color(theme::text())
            .hover(|style| style.bg(theme::page())),
        Emphasis::Quiet => shape
            .px(px(8.))
            .py(px(4.))
            .border_color(gpui::transparent_black())
            .text_size(px(13.))
            .text_color(theme::text_muted())
            .hover(|style| style.bg(theme::page()).text_color(theme::text())),
        Emphasis::Caution => shape
            .bg(theme::card())
            .border_color(theme::accent())
            .text_color(theme::caution())
            .hover(|style| style.bg(theme::caution_hover())),
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, TestAppContext, Window};

    use super::*;

    struct Buttons;

    impl Render for Buttons {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .child(button("Kort", Emphasis::Plain))
                .child(button("Een veel langere tekst", Emphasis::Primary))
        }
    }

    #[gpui::test]
    fn shows_its_label(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Buttons);
        cx.run_until_parked();
        let short = cx.debug_bounds("Kort").unwrap().size.width;
        let long = cx
            .debug_bounds("Een veel langere tekst")
            .unwrap()
            .size
            .width;
        assert!(long > short, "{long} > {short}");
    }
}
