//! In the settings: which parts the overview and the page with evaluations show, and the columns
//! of the tables with progress (specs 065, 066, 068 and 082).

use std::rc::Rc;
use std::sync::Arc;

use domain::{
    Column, Direction, LEF, LaidOutPage, Overview, OverviewStore, PageLayout, PagePart, StoreError,
    StudentTable,
};
use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, Stateful, Window, div, px};
use ui::{checkbox, theme};

use crate::parts::{heading, move_button, muted, problem_line};
use crate::student_table::current_period;

const TABLE: StudentTable = StudentTable::Overview;

pub struct LayoutSettings {
    store: Arc<dyn OverviewStore>,
    overview: PageLayout,
    evaluations: PageLayout,
    /// In the order of the user, and whether they show.
    columns: Vec<(Column, String, bool)>,
    problem: Option<&'static str>,
}

impl LayoutSettings {
    pub fn new(store: Arc<dyn OverviewStore>) -> Self {
        Self {
            overview: PageLayout::load(&*store, LaidOutPage::Overview),
            evaluations: PageLayout::load(&*store, LaidOutPage::Evaluations),
            columns: Vec::new(),
            problem: None,
            store,
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.overview = PageLayout::load(&*self.store, LaidOutPage::Overview);
        self.evaluations = PageLayout::load(&*self.store, LaidOutPage::Evaluations);
        if let Ok(overview) = self.students() {
            let (choices, order) = (self.store.column_choices(TABLE), self.store.column_order());
            let shown = overview.columns(TABLE, &choices, &order);
            let columns = overview.ordered_columns(TABLE, &order).into_iter();
            let columns = columns.map(|column| {
                let title = overview.column_title(column);
                (column, title, shown.contains(&column))
            });
            self.columns = columns.collect();
        }
        cx.notify();
    }

    /// Which columns show by themselves depends on what is filled in.
    fn students(&self) -> Result<Overview, StoreError> {
        self.store.overview(&LEF, current_period(&*self.store))
    }

    fn saved(&mut self, result: Result<(), StoreError>, cx: &mut Context<Self>) {
        self.problem = result
            .is_err()
            .then_some("De keuze kon niet worden bewaard.");
        self.reload(cx);
    }

    fn layout(&self, page: LaidOutPage) -> &PageLayout {
        match page {
            LaidOutPage::Overview => &self.overview,
            LaidOutPage::Evaluations => &self.evaluations,
        }
    }

    /// Next to the title of the folded section.
    pub fn summary(&self, page: LaidOutPage) -> String {
        let summary = self.layout(page).summary();
        if page == LaidOutPage::Evaluations && self.overview.has(PagePart::Swarm) {
            format!("{summary} · beeswarm op Overzicht")
        } else {
            summary
        }
    }

    fn change(
        &mut self,
        page: LaidOutPage,
        change: impl Fn(&mut PageLayout),
        cx: &mut Context<Self>,
    ) {
        let mut layout = PageLayout::load(&*self.store, page);
        change(&mut layout);
        let result = layout.save(&*self.store);
        self.saved(result, cx);
    }

    fn toggle_column(&mut self, column: Column, is_on: bool, cx: &mut Context<Self>) {
        let mut choices = self.store.column_choices(TABLE);
        choices.insert(column.key(TABLE), !is_on);
        let result = self.store.save_column_choices(TABLE, &choices);
        self.saved(result, cx);
    }

    fn move_column(&mut self, column: Column, direction: Direction, cx: &mut Context<Self>) {
        let result = self.students().and_then(|overview| {
            let order = overview.moved_column(column, direction, &self.store.column_order());
            self.store.save_column_order(&order)
        });
        self.saved(result, cx);
    }

    /// The content of the section of a page.
    pub fn section(settings: &Entity<Self>, page: LaidOutPage, cx: &App) -> Div {
        let this = settings.read(cx);
        let parts = this.layout(page).parts();
        let lines = parts.iter().enumerate().map(|(place, &(part, is_on))| {
            let toggle = {
                let settings = settings.clone();
                move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                    settings.update(cx, |this, cx| {
                        this.change(page, |layout| layout.toggle(part), cx);
                    });
                }
            };
            let label = part.label();
            let tick = checkbox(label, is_on).on_click(toggle);
            let settings = settings.clone();
            let on_move: OnMove = Rc::new(move |direction, cx| {
                settings.update(cx, |this, cx| {
                    this.change(page, |layout| layout.move_part(part, direction), cx);
                });
            });
            ordered_line(tick, label, place, parts.len(), on_move)
        });
        let lines: Vec<_> = lines.collect();
        let columns = this.columns.iter().enumerate();
        let columns = columns.map(|(place, (column, title, is_on))| {
            let (column, is_on) = (*column, *is_on);
            let name = format!("kolom {title}");
            let tick = if column == Column::Levels {
                checkbox(format!("{title} (altijd aan)"), true).opacity(0.6)
            } else {
                let settings = settings.clone();
                checkbox(title.clone(), is_on).on_click(move |_, _, cx| {
                    settings.update(cx, |this, cx| this.toggle_column(column, is_on, cx));
                })
            };
            let selector = name.clone();
            let settings = settings.clone();
            let on_move: OnMove = Rc::new(move |direction, cx| {
                settings.update(cx, |this, cx| this.move_column(column, direction, cx));
            });
            let tick = tick.debug_selector(|| selector);
            ordered_line(tick, &name, place, this.columns.len(), on_move)
        });
        let columns: Vec<_> = columns.collect();
        // The swarm is on the overview, but can be switched here too (spec 066, F6).
        let swarm = (page == LaidOutPage::Evaluations).then(|| {
            let settings = settings.clone();
            let is_on = this.overview.has(PagePart::Swarm);
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(muted("Op Overzicht"))
                .child(checkbox("Beeswarm (evaluaties per dag)", is_on).on_click(
                    move |_, _, cx| {
                        settings.update(cx, |this, cx| {
                            let toggle = |layout: &mut PageLayout| layout.toggle(PagePart::Swarm);
                            this.change(LaidOutPage::Overview, toggle, cx);
                        });
                    },
                ))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .children(this.problem.map(|problem| problem_line(problem.into())))
            .child(muted(
                "Kies wat je op de pagina ziet, en met ↑ en ↓ in welke volgorde.",
            ))
            .child(div().id("parts").children(lines))
            .children(swarm)
            .child(heading("Kolommen van de voortgangstabellen").text_size(px(15.)))
            .child(muted(
                "Voor de compacte en de gedetailleerde tabel, op Overzicht, Evaluaties en de \
                 pagina van een student. Student staat altijd vooraan.",
            ))
            .child(div().id("columns").children(columns))
    }
}

type OnMove = Rc<dyn Fn(Direction, &mut App)>;

/// A choice with "↑" and "↓" behind it.
fn ordered_line(
    tick: Stateful<Div>,
    name: &str,
    place: usize,
    count: usize,
    on_move: OnMove,
) -> Stateful<Div> {
    let button = |direction, is_possible: bool| {
        let on_move = on_move.clone();
        move_button(direction, name, is_possible).when(is_possible, |button| {
            button.on_click(move |_, _, cx| on_move(direction, cx))
        })
    };
    div()
        .id(place)
        .flex()
        .items_center()
        .gap(px(4.))
        .border_t_1()
        .border_color(theme::border())
        .py(px(4.))
        .child(tick.flex_1().min_w_0())
        .child(button(Direction::Up, place > 0))
        .child(button(Direction::Down, place + 1 < count))
}
