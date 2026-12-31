//! The menu on the left, which can be folded to its icons (specs 002 and 061).

use std::time::Duration;

use domain::{Settings, SettingsItem, collapse_sidebar, is_sidebar_collapsed};
use gpui::prelude::*;
use gpui::{App, Context, Div, FontWeight, SharedString, Stateful, Task, div, px};
use ui::{Icon, icon, theme, tooltip};

use crate::overview_page::SidebarWidth;
use crate::parts::counted;
use crate::shell::{Page, Shell};

const WIDTH: f32 = 260.;
const NARROW: f32 = 72.;
/// So that it stays folded when the mouse only passes by.
const UNFOLD_AFTER: Duration = Duration::from_millis(200);

pub struct Sidebar {
    is_collapsed: bool,
    /// While the mouse is on it.
    is_unfolded: bool,
    unfolding: Option<Task<()>>,
}

impl Sidebar {
    pub fn load(store: &dyn Settings, cx: &mut App) -> Self {
        let sidebar = Self {
            is_collapsed: is_sidebar_collapsed(store),
            is_unfolded: false,
            unfolding: None,
        };
        cx.set_global(SidebarWidth(sidebar.width()));
        sidebar
    }

    /// What it takes of the page. Unfolded by the mouse it is on top of the page.
    fn width(&self) -> f32 {
        if self.is_collapsed { NARROW } else { WIDTH }
    }

    fn shows_labels(&self) -> bool {
        !self.is_collapsed || self.is_unfolded
    }

    /// The room for it, beside the page.
    pub fn place(&self) -> Div {
        div().w(px(self.width())).h_full().flex_none()
    }

    fn item(&self, name: &'static str, picture: Icon, is_active: bool) -> Stateful<Div> {
        let colour = if is_active {
            theme::sidebar_text_strong()
        } else {
            theme::sidebar_text()
        };
        div()
            .id(name)
            .debug_selector(|| name.into())
            .relative()
            .flex_none()
            .h(px(46.))
            .mb(px(4.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(8.))
            .text_size(px(16.))
            .text_color(colour)
            .cursor_pointer()
            .when(is_active, |item| item.bg(theme::sidebar_active()))
            .hover(|style| style.bg(theme::sidebar_active()))
            .child(icon(picture, px(20.)).text_color(colour))
            .when(self.shows_labels(), |item| {
                item.child(div().flex_1().whitespace_nowrap().child(name))
            })
    }

    /// The number of a menu item. When the sidebar is folded it is on the icon, also while the
    /// mouse is there.
    fn counter(&self, count: usize) -> Div {
        let counter = div()
            .flex()
            .justify_center()
            .rounded_full()
            .bg(theme::accent())
            .text_color(theme::card())
            .font_weight(FontWeight::SEMIBOLD)
            .child(count.to_string());
        if self.is_collapsed {
            counter
                .absolute()
                .left(px(24.))
                .top(px(4.))
                .min_w(px(16.))
                .px(px(4.))
                .text_size(px(10.))
                .line_height(px(16.))
        } else {
            counter.min_w(px(22.)).px(px(7.)).text_size(px(12.))
        }
    }
}

impl Shell {
    fn page_item(&self, page: Page, cx: &Context<Self>) -> Stateful<Div> {
        let active = if self.page.is_opened_from_another() {
            self.came_from
        } else {
            self.page
        };
        self.sidebar
            .item(page.title(), page.icon(), page == active)
            .on_click(cx.listener(move |this, _, _, cx| this.open(page, cx)))
    }

    fn hovers_sidebar(&mut self, is_over: bool, cx: &mut Context<Self>) {
        self.sidebar.unfolding = None;
        if !is_over {
            self.sidebar.is_unfolded = false;
            cx.notify();
        } else if self.sidebar.is_collapsed {
            self.sidebar.unfolding = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(UNFOLD_AFTER).await;
                let _ = this.update(cx, |this, cx| {
                    this.sidebar.is_unfolded = true;
                    cx.notify();
                });
            }));
        }
    }

    /// The choice is remembered (spec 061, F6). Without that it still counts until the end.
    fn collapse_sidebar(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        self.sidebar.is_collapsed = collapsed;
        self.sidebar.is_unfolded = false;
        self.sidebar.unfolding = None;
        cx.set_global(SidebarWidth(self.sidebar.width()));
        let _ = collapse_sidebar(&*self.store, collapsed);
        cx.refresh_windows();
    }

    fn wordmark(&self) -> Div {
        let shows_labels = self.sidebar.shows_labels();
        let words = |words: Div| {
            if shows_labels {
                words
            } else {
                words.invisible()
            }
        };
        let name = div()
            .flex()
            .text_size(px(21.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::sidebar_text_strong())
            .child(div().text_color(theme::mint()).child(">_"))
            .child(words(div().child("\u{a0}portflow")));
        let below = div()
            .pl(px(38.))
            .text_size(px(13.))
            .text_color(theme::sidebar_muted())
            .child("coach dashboard");
        div()
            .flex_none()
            .px(px(10.))
            .pb(px(28.))
            .whitespace_nowrap()
            .font_family(self.monospace)
            .child(name)
            .child(words(below))
    }

    fn menu(&self, cx: &Context<Self>) -> Stateful<Div> {
        let sidebar = &self.sidebar;
        let arrow: SharedString = if self.is_management_open {
            "▾".into()
        } else {
            "▸".into()
        };
        let management = sidebar
            .item("Beheer", Icon::Grid, false)
            .when(sidebar.shows_labels(), |item| item.child(arrow))
            .on_click(cx.listener(|this, _, _, cx| {
                this.is_management_open = !this.is_management_open;
                cx.notify();
            }));
        let pages = self.is_management_open.then(|| {
            let pages = Page::MANAGEMENT.map(|page| self.page_item(page, cx));
            div()
                .flex_none()
                .when(!sidebar.is_collapsed, |pages| pages.pl(px(16.)))
                .children(pages)
        });
        let count = self.evaluations.read(cx).count();
        let evaluations = self
            .page_item(Page::Evaluations, cx)
            .when(count > 0, |item| {
                let name = format!("{count} te beoordelen");
                item.child(sidebar.counter(count).debug_selector(|| name))
            });
        let feedback = self.feedback.read(cx);
        let count = feedback.count();
        let feedback = feedback.is_on().then(|| {
            let item = self.page_item(Page::Feedback, cx);
            item.when(count > 0, |item| {
                let verb = if count == 1 { "wacht" } else { "wachten" };
                let requests = counted(count, "feedbackverzoek", "feedbackverzoeken");
                let hint = format!("{requests} {verb} op jouw antwoord");
                item.child(sidebar.counter(count).debug_selector(|| requests))
                    .tooltip(tooltip([hint]))
            })
        });
        let settings = SettingsItem::load(&*self.store)
            .is_in_sidebar()
            .then(|| self.page_item(Page::Settings, cx));
        div()
            .id("menu")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .child(self.page_item(Page::Overview, cx))
            .child(evaluations)
            .child(self.page_item(Page::MyAssessments, cx))
            .children(feedback)
            .child(management)
            .children(pages)
            .children(settings)
    }

    /// On top of the page, so that it can unfold without moving it.
    pub(crate) fn draw_sidebar(&self, cx: &Context<Self>) -> Stateful<Div> {
        let sidebar = &self.sidebar;
        let is_collapsed = sidebar.is_collapsed;
        let (name, picture) = if is_collapsed {
            ("Uitklappen", Icon::ChevronsRight)
        } else {
            ("Inklappen", Icon::ChevronsLeft)
        };
        let fold = sidebar
            .item(name, picture, false)
            .on_click(cx.listener(move |this, _, _, cx| this.collapse_sidebar(!is_collapsed, cx)));
        let width = if sidebar.shows_labels() {
            WIDTH
        } else {
            NARROW
        };
        let side = if is_collapsed { 14. } else { 18. };
        div()
            .id("sidebar")
            .debug_selector(|| "zijbalk".into())
            .occlude()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(px(width))
            .px(px(side))
            .pt(px(28.))
            .pb(px(12.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme::sidebar())
            .when(sidebar.is_unfolded, |sidebar| sidebar.shadow_lg())
            .child(self.wordmark())
            .child(self.menu(cx))
            .child(fold)
            .on_hover(cx.listener(|this, is_over: &bool, _, cx| {
                this.hovers_sidebar(*is_over, cx);
            }))
    }
}
