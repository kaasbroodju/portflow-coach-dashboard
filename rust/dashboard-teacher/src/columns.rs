//! Reading at the left and filling in at the right, with a divider between them that can be
//! moved (spec 078).

use std::sync::Arc;

use domain::Settings;
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, DragMoveEvent, Empty, Pixels, Point, ScrollHandle, Stateful, Window,
    div, px, relative,
};
use ui::theme;

use crate::parts::card;

/// The share of the left part, in percent.
const SPLIT: &str = "evaluation_split";
const DEFAULT_SPLIT: f32 = 70.;
const LEAST_LEFT: f32 = 400.;
const LEAST_RIGHT: f32 = 320.;
/// In a narrower window the parts are below each other.
const TWO_COLUMNS: f32 = 1100.;
const DIVIDER: f32 = 12.;

/// What is dragged, for GPUI.
struct Divider;

pub struct Columns {
    settings: Arc<dyn Settings + Send + Sync>,
    split: f32,
    is_saved: bool,
    left: ScrollHandle,
    right: ScrollHandle,
}

fn saved_split(saved: Option<String>) -> f32 {
    let split = saved.and_then(|split| split.parse().ok());
    split
        .filter(|split| (10.0..=90.0).contains(split))
        .unwrap_or(DEFAULT_SPLIT)
}

impl Columns {
    pub fn new(settings: Arc<dyn Settings + Send + Sync>) -> Self {
        Self {
            split: saved_split(settings.setting(SPLIT)),
            settings,
            is_saved: true,
            left: ScrollHandle::new(),
            right: ScrollHandle::new(),
        }
    }

    /// For other contents. The divider may have been moved on another page.
    pub fn scroll_to_top(&mut self) {
        self.left = ScrollHandle::new();
        self.right = ScrollHandle::new();
        self.split = saved_split(self.settings.setting(SPLIT));
    }

    pub fn scroll_left_to_top(&self) {
        self.left.set_offset(Point::default());
    }

    /// To be called when drawing: letting go of the divider gives no event.
    pub fn save_if_dropped<P>(&mut self, cx: &Context<P>) -> Result<(), &'static str> {
        if self.is_saved || cx.has_active_drag() {
            return Ok(());
        }
        self.is_saved = true;
        let saved = self
            .settings
            .set_setting(SPLIT, &format!("{:.1}", self.split));
        saved.map_err(|_| "De verdeling kon niet worden bewaard.")
    }

    fn drag(&mut self, left: Pixels, width: Pixels) {
        let most = width - px(LEAST_RIGHT + DIVIDER);
        let left = (left - px(DIVIDER / 2.)).min(most).max(px(LEAST_LEFT));
        self.split = left / width * 100.;
        self.is_saved = false;
    }

    /// `of_page` finds these columns in the page. The head stays in sight.
    pub fn show<P: 'static>(
        &self,
        head: Option<Div>,
        left: AnyElement,
        right: AnyElement,
        of_page: fn(&mut P) -> &mut Self,
        window: &Window,
        cx: &Context<P>,
    ) -> Stateful<Div> {
        let shown = div().id("columns").flex_1().min_h_0().flex();
        let left_card = card().flex().flex_col().children(head);
        if window.viewport_size().width < px(TWO_COLUMNS) {
            return shown
                .flex_col()
                .gap(px(12.))
                .overflow_y_scroll()
                .track_scroll(&self.left)
                .child(
                    left_card
                        .flex_none()
                        .child(div().px(px(32.)).py(px(28.)).child(left)),
                )
                .child(card().flex_none().px(px(32.)).py(px(28.)).child(right));
        }
        let left = div()
            .id("left")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.left)
            .px(px(32.))
            .py(px(28.))
            .child(left);
        let left = left_card
            .debug_selector(|| "links".into())
            .h_full()
            .flex_basis(relative(self.split / 100.))
            .flex_grow(0.)
            .flex_shrink_1()
            .min_w(px(LEAST_LEFT))
            .child(left);
        let right = card()
            .debug_selector(|| "rechts".into())
            .id("right")
            .h_full()
            .flex_1()
            .flex_basis(px(0.))
            .min_w(px(LEAST_RIGHT))
            .overflow_y_scroll()
            .track_scroll(&self.right)
            .px(px(32.))
            .py(px(28.))
            .child(right);
        shown
            .on_drag_move(
                cx.listener(move |page, event: &DragMoveEvent<Divider>, _, cx| {
                    let bounds = event.bounds;
                    let left = event.event.position.x - bounds.left();
                    of_page(page).drag(left, bounds.size.width);
                    cx.notify();
                }),
            )
            .child(left)
            .child(divider())
            .child(right)
    }
}

fn divider() -> Stateful<Div> {
    let grip = div()
        .w(px(4.))
        .h(px(36.))
        .rounded_full()
        .bg(theme::dot_grey());
    div()
        .id("divider")
        .debug_selector(|| "scheiding".into())
        .w(px(DIVIDER))
        .h_full()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .cursor_col_resize()
        .hover(|style| style.bg(theme::chosen()))
        .child(grip)
        .on_drag(Divider, |_, _, _, cx| cx.new(|_| Empty))
}
