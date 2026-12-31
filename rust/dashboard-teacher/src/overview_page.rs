//! The overview: the parts that the user chose, in their order (specs 001, 056, 066, 068, 082).

use std::sync::Arc;

use domain::{LaidOutPage, PageLayout, PagePart, StudentDetailsStore, StudentTable};
use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, Global, Pixels, ScrollHandle, Window, div, px};
use ui::theme;

use crate::parts::card;
use crate::student_table::{SettingsPlace, TableEvent, TableView, no_students};

pub struct OverviewPage {
    store: Arc<dyn StudentDetailsStore>,
    /// The students after the filters, with everything that shows them.
    table: Entity<TableView>,
    layout: PageLayout,
    scroll: ScrollHandle,
}

/// So high a table is at most when there is something above or below it.
pub fn table_height(window: &Window) -> Pixels {
    (window.viewport_size().height - px(340.)).max(px(260.))
}

/// What the sidebar takes of the width of the window.
#[derive(Clone, Copy)]
pub struct SidebarWidth(pub f32);

impl Global for SidebarWidth {}

/// How wide a chart in a card is.
pub fn chart_width(window: &Window, cx: &App) -> f32 {
    let sidebar = cx.try_global::<SidebarWidth>().map_or(0., |width| width.0);
    f32::from(window.viewport_size().width) - sidebar - 120.
}

/// Everything on the page is off (spec 065, F5; spec 066, F7).
pub fn all_off(
    what: &'static str,
    title: &'static str,
    place: SettingsPlace,
    cx: &Context<TableView>,
) -> Div {
    let link = div()
        .id(title)
        .debug_selector(|| title.into())
        .underline()
        .cursor_pointer()
        .child(title)
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(TableEvent::Settings(place))));
    card()
        .debug_selector(|| "alles uit".into())
        .p(px(24.))
        .flex()
        .flex_wrap()
        .gap(px(5.))
        .text_color(theme::text_muted())
        .child(format!("Je hebt alle {what} uitgezet. Kies in"))
        .child(link)
        .child("wat je hier wilt zien.")
}

impl OverviewPage {
    pub fn new(store: Arc<dyn StudentDetailsStore>, cx: &mut Context<Self>) -> Self {
        let table = cx.new(|cx| TableView::new(StudentTable::Overview, store.clone(), cx));
        cx.observe(&table, |_, _, cx| cx.notify()).detach();
        let mut page = Self {
            layout: PageLayout::load(&*store, LaidOutPage::Overview),
            table,
            store,
            scroll: ScrollHandle::new(),
        };
        page.show_swarm(cx);
        page
    }

    pub fn table(&self) -> &Entity<TableView> {
        &self.table
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.read_layout(cx);
        self.table.update(cx, TableView::reload);
    }

    /// The page comes in sight: the settings may have changed.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.read_layout(cx);
        self.table.update(cx, TableView::show_again);
    }

    fn read_layout(&mut self, cx: &mut Context<Self>) {
        self.layout = PageLayout::load(&*self.store, LaidOutPage::Overview);
        self.show_swarm(cx);
        cx.notify();
    }

    fn show_swarm(&mut self, cx: &mut Context<Self>) {
        let is_shown = self.layout.has(PagePart::Swarm);
        self.table
            .update(cx, |table, cx| table.show_swarm(is_shown, cx));
    }

    pub fn has_search(&self) -> bool {
        self.layout.has(PagePart::DetailedTable)
    }

    /// The students to refresh. None is everyone (spec 066, F8).
    pub fn students_on_screen(&self, cx: &Context<impl Sized>) -> Option<Vec<i64>> {
        let table = self.table.read(cx);
        let shown = self.layout.shown();
        if self.has_search() {
            table.students_on_screen()
        } else if shown.is_empty() {
            None
        } else {
            table.chosen_students()
        }
    }

    fn parts(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Div> {
        let shown = self.layout.shown();
        let (most, width) = (table_height(window), chart_width(window, cx));
        let has_filters = self.layout.has_filters_in_table();
        let can_group = self.has_search();
        self.table
            .update(cx, |table, cx| match table.has_students() {
                None => Vec::new(),
                Some(false) => vec![no_students(cx)],
                Some(true) if shown.is_empty() => {
                    let title = "Instellingen › Overzicht";
                    vec![all_off("blokken", title, SettingsPlace::Overview, cx)]
                }
                Some(true) => {
                    let mut parts = Vec::new();
                    if !has_filters {
                        parts.extend(table.filter_bar(can_group, cx));
                    }
                    // Alone it fills the window.
                    let most = (shown != [PagePart::DetailedTable]).then_some(most);
                    for part in &shown {
                        let nobody = "Geen studenten die aan deze filters voldoen.";
                        parts.extend(match part {
                            PagePart::CompactTable => {
                                table.compact_card(most.unwrap_or_default(), nobody, cx)
                            }
                            PagePart::DetailedTable => table.detailed(has_filters, most, cx),
                            PagePart::Swarm => Some(table.swarm_card(width, cx)),
                            PagePart::WeekChart => Some(table.week_card(cx)),
                            PagePart::Workload | PagePart::ToReview | PagePart::WithColleague => {
                                None
                            }
                        });
                    }
                    parts
                }
            })
    }
}

impl Render for OverviewPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = self.parts(window, cx);
        div()
            .id("overview")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .children(self.table.read(cx).problem())
            .children(parts)
    }
}
