//! A panel that opens below a button, and a list to choose from in such a panel.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    Anchor, AnyElement, App, Div, Entity, MouseButton, MouseDownEvent, Pixels, Point, SharedString,
    Stateful, Window, anchored, deferred, div, px,
};

use crate::{fold_arrow, theme};

#[derive(Default)]
struct State {
    is_open: bool,
    /// Where the click was that closed the panel. On the button, that same click must not open
    /// the panel again.
    closed_at: Option<Point<Pixels>>,
    ignores_click: bool,
}

/// Closes the panel, for after a choice.
#[derive(Clone)]
pub struct Close(Entity<State>);

impl Close {
    pub fn close(&self, cx: &mut App) {
        self.0.update(cx, |state, cx| {
            state.is_open = false;
            cx.notify();
        });
    }
}

type Panel = Box<dyn FnOnce(Close, &mut Window, &mut App) -> AnyElement>;

/// Opens the panel after a click on the button, and closes it after a click anywhere else.
#[derive(IntoElement)]
pub struct Popover {
    id: SharedString,
    button: Stateful<Div>,
    is_right_aligned: bool,
    panel: Panel,
}

impl Popover {
    pub fn new<P: IntoElement>(
        id: impl Into<SharedString>,
        button: Stateful<Div>,
        panel: impl FnOnce(Close, &mut Window, &mut App) -> P + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            button,
            is_right_aligned: false,
            panel: Box::new(|close, window, cx| panel(close, window, cx).into_any_element()),
        }
    }

    /// The right edges of the button and the panel line up, instead of the left ones.
    pub fn right_aligned(mut self) -> Self {
        self.is_right_aligned = true;
        self
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| State::default());
        let (pressed, clicked, outside) = (state.clone(), state.clone(), state.clone());
        let button = self
            .button
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                pressed.update(cx, |state, _| {
                    state.ignores_click = state.closed_at.take() == Some(event.position);
                });
            })
            .on_click(move |_, _, cx| {
                clicked.update(cx, |state, cx| {
                    state.is_open = !state.ignores_click;
                    cx.notify();
                });
            });
        let panel = state.read(cx).is_open.then(|| {
            let panel = (self.panel)(Close(state), window, cx);
            let panel = div()
                .occlude()
                .mt(px(6.))
                .on_mouse_down_out(move |event: &MouseDownEvent, _, cx| {
                    outside.update(cx, |state, cx| {
                        state.is_open = false;
                        state.closed_at = Some(event.position);
                        cx.notify();
                    });
                })
                .rounded(px(12.))
                .border_1()
                .border_color(theme::border())
                .bg(theme::card())
                .shadow_lg()
                .child(panel);
            let (corner, place) = if self.is_right_aligned {
                (Anchor::TopRight, div().right_0())
            } else {
                (Anchor::TopLeft, div().left_0())
            };
            let panel = anchored()
                .anchor(corner)
                .snap_to_window_with_margin(px(8.))
                .child(panel);
            place
                .absolute()
                .top_full()
                .child(deferred(panel).with_priority(1))
        });
        // With an id, so that parts of two panels with the same id stay apart.
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .child(button)
            .children(panel)
    }
}

type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The group of a line in a table: what is only a tool shows when the mouse is on the line.
pub const LINE: &str = "line";

/// Keeps its place when it is not shown, so nothing moves.
pub fn shown_with_line(part: Div) -> Div {
    part.opacity(0.)
        .group_hover(LINE, |style| style.opacity(1.))
}

/// A button that shows the chosen option, with a list of all options below it.
#[derive(IntoElement)]
pub struct Select {
    id: SharedString,
    options: Rc<[SharedString]>,
    chosen: usize,
    is_quiet: bool,
    on_choose: OnChoose,
}

impl Select {
    pub fn new(
        id: impl Into<SharedString>,
        options: impl Into<Rc<[SharedString]>>,
        chosen: usize,
        on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            options: options.into(),
            chosen,
            is_quiet: false,
            on_choose: Rc::new(on_choose),
        }
    }

    /// Looks like plain text, for in a table.
    pub fn quiet(mut self) -> Self {
        self.is_quiet = true;
        self
    }
}

impl RenderOnce for Select {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            id,
            options,
            chosen,
            is_quiet,
            on_choose,
        } = self;
        let selector = id.to_string();
        let shown = options.get(chosen).cloned().unwrap_or_default();
        let is_empty = shown.as_ref() == "–";
        let arrow = div().flex_none().child(fold_arrow(true));
        let shown = div().min_w_0().truncate().child(shown);
        let button = div()
            .id("button")
            .debug_selector(|| selector)
            .flex()
            .items_center()
            .text_size(px(14.))
            .cursor_pointer()
            .hover(|style| style.bg(theme::page()))
            .map(|button| {
                if is_quiet {
                    // Its text is right below the header of the column.
                    let button = button.ml(px(-4.)).px(px(4.)).py(px(3.)).gap(px(4.));
                    let shown = if is_empty {
                        shown_with_line(shown)
                    } else {
                        shown
                    };
                    let button = button.rounded(px(6.)).child(shown);
                    return button.child(shown_with_line(arrow));
                }
                button
                    .max_w(px(380.))
                    .px(px(12.))
                    .py(px(7.))
                    .gap(px(8.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme::border())
                    .bg(theme::card())
                    .child(shown)
                    .child(arrow)
            });
        Popover::new(id, button, move |close, _, _| {
            let options = options.iter().cloned().enumerate().map(|(place, label)| {
                let (close, on_choose) = (close.clone(), on_choose.clone());
                let selector = label.to_string();
                div()
                    .id(place)
                    .debug_selector(|| selector)
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .when(place == chosen, |option| option.bg(theme::chosen()))
                    .hover(|style| style.bg(theme::page()))
                    .child(label)
                    .on_click(move |_, window, cx| {
                        close.close(cx);
                        on_choose(place, window, cx);
                    })
            });
            div()
                .id("options")
                .p(px(6.))
                .min_w(px(180.))
                .max_h(px(420.))
                .overflow_y_scroll()
                .children(options)
        })
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, TestAppContext, VisualTestContext};

    use super::*;

    struct Page {
        chosen: usize,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let options = ["Een".into(), "Twee".into()];
            let page = cx.entity();
            let choose = move |place, _: &mut Window, cx: &mut App| {
                page.update(cx, |page: &mut Self, cx| {
                    page.chosen = place;
                    cx.notify();
                });
            };
            div().size_full().items_start().child(Select::new(
                "keuze",
                options,
                self.chosen,
                choose,
            ))
        }
    }

    fn click(cx: &mut VisualTestContext, name: &'static str) {
        let place = cx.debug_bounds(name).unwrap().center();
        cx.simulate_click(place, Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn opens_chooses_and_closes(cx: &mut TestAppContext) {
        let (page, cx) = cx.add_window_view(|_, _| Page { chosen: 0 });
        cx.run_until_parked();
        assert!(cx.debug_bounds("Twee").is_none());
        click(cx, "keuze");
        click(cx, "Twee");
        assert_eq!(page.read_with(cx, |page, _| page.chosen), 1);
        assert!(
            cx.debug_bounds("Twee").is_none(),
            "it closes after a choice"
        );

        click(cx, "keuze");
        click(cx, "keuze");
        assert!(cx.debug_bounds("Twee").is_none(), "the button closes it");
        click(cx, "keuze");
        assert!(cx.debug_bounds("Twee").is_some());
        let far = gpui::point(px(500.), px(500.));
        cx.simulate_click(far, Modifiers::none());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("Twee").is_none(),
            "a click outside closes it"
        );
        click(cx, "keuze");
        assert!(cx.debug_bounds("Twee").is_some());
    }
}
