//! The students after the filters of a page, as a detailed or a compact table and in charts
//! (spec 001; spec 019, F4-F9; specs 023, 028, 029, 056, 066 and 068).

mod cells;
mod compact;
mod list;
mod table;
mod toolbar;

pub use compact::column_value;
pub use table::{column_cell, column_hint, columns_width};

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use domain::{
    BlockKind, Column, Count, Filters, Grouping, LEF, LevelKind, Overview, OverviewStore, Period,
    Settings, Sort, StoreError, StudentChoices, StudentDetailsStore, StudentRow, StudentTable,
    Swarm, WeekCount, hidden_kinds, swarm, toggle_kind, week_counts,
};
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, EventEmitter, Focusable, FontWeight, ScrollHandle, SharedString,
    Stateful, Window, div, px,
};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use sync::Scope;
use ui::{Emphasis, Icon, TextField, button, icon, theme, tooltip};

use crate::charts::{self, OnKind, swarm_dots, swarm_legend, week_bars};
use crate::evaluation_parts::{SIDE, tag};
use crate::level_colours::LevelColours;
use crate::parts::{Loading, card, heading};
use crate::reading_panel::Read;

/// The setting that is "0" when the filters are unfolded (spec 028, F5).
fn compact_key(table: StudentTable) -> &'static str {
    match table {
        StudentTable::Overview => "filters_compact_overview",
        StudentTable::Evaluations => "filters_compact_evaluations",
        StudentTable::List => "filters_compact_students",
    }
}

/// Whose evaluations the page with evaluations is about. Not the same choice as on the overview.
const EVALUATIONS_WHO: &str = "evaluations_who";
const WHO: &str = "wie";

/// A part of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPlace {
    Period,
    Overview,
    Evaluations,
    Ai,
    Index,
    Themes,
}

/// What the table asks of the page around it.
pub enum TableEvent {
    /// A student changed.
    Changed,
    Add,
    /// Opens the page of this student (spec 032, F1).
    Open(i64),
    /// Opens the page of this request.
    OpenEvaluation(i64),
    /// Opens the settings, with this part in sight.
    Settings(SettingsPlace),
    /// Shows the texts of evaluations.
    Read(Read),
    /// Opens the form of this student.
    Edit(i64),
    /// Opens the page where the choices of this column are managed (spec 022, F2).
    Manage(Column),
}

/// The period of the user, or else the running semester (spec 001, F22).
pub fn current_period(store: &(impl Settings + ?Sized)) -> Period {
    let today = || TimeZone::system().to_datetime(Timestamp::now()).date();
    Period::saved(store).unwrap_or_else(|| Period::running_semester(today()))
}

fn load(store: &dyn OverviewStore) -> Result<Overview, StoreError> {
    store.overview(&LEF, current_period(store))
}

/// What refreshing by itself fetches: the overview with its saved filters (spec 063, F8).
pub fn automatic_scope(store: &dyn OverviewStore) -> Scope {
    let Ok(overview) = load(store) else {
        return Scope::Everyone;
    };
    let filters = Filters::from_saved(&store.saved_filters(StudentTable::Overview), &overview);
    let students = overview.shown(&filters, "").into_iter();
    Scope::Screen(students.map(|row| row.id).collect())
}

/// The choice "wie" of the page with evaluations is stored apart (spec 068, F6).
fn saved_filters(store: &dyn OverviewStore, table: StudentTable) -> HashMap<String, String> {
    let mut saved = store.saved_filters(table);
    if table == StudentTable::Evaluations {
        saved.remove(WHO);
        saved.extend(store.setting(EVALUATIONS_WHO).map(|who| (WHO.into(), who)));
    }
    saved
}

/// A line of the table.
enum Line {
    Group {
        title: SharedString,
        subtitle: SharedString,
        colour: Option<String>,
        count: usize,
    },
    /// The place in `Overview::students`.
    Student(usize),
}

/// Students with filters: with their progress, or the list with their basic data.
pub struct TableView {
    table: StudentTable,
    store: Arc<dyn StudentDetailsStore>,
    /// What the lists in the cells offer. Only for the student list.
    choices: list::Choices,
    /// The cell of an own column that the user is typing in.
    editing: Option<cells::Editing>,
    /// The next load keeps every student in place (spec 022, F3).
    keeps_places: bool,
    /// None until it is loaded for the first time.
    overview: Option<Overview>,
    loading: Loading,
    filters: Filters,
    sort: Sort,
    search: Entity<TextField>,
    /// What the lines were made for.
    searched: String,
    is_compact: bool,
    column_choices: HashMap<String, bool>,
    column_order: Vec<String>,
    colours: LevelColours,
    columns: Vec<Column>,
    lines: Vec<Line>,
    /// The students that the page is about, as places in `Overview::students`: without searching,
    /// and with evaluations only after the choice "wie".
    chosen: Vec<usize>,
    /// The same students per project.
    compact: Vec<compact::CompactLine>,
    period: Period,
    is_period_saved: bool,
    hidden_kinds: Vec<BlockKind>,
    weeks: Vec<WeekCount>,
    /// None when the page does not show it.
    swarm: Option<Swarm>,
    /// The student whose name has the mouse (spec 056, F6).
    highlighted: Option<i64>,
    problem: Option<SharedString>,
    /// Sideways.
    scroll: ScrollHandle,
}

impl EventEmitter<TableEvent> for TableView {}

impl TableView {
    pub fn new(
        table: StudentTable,
        store: Arc<dyn StudentDetailsStore>,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| TextField::new("Zoek op naam, project of gilde", cx));
        cx.observe(&search, |this, search, cx| {
            if search.read(cx).text() != this.searched {
                this.arrange(cx);
            }
        })
        .detach();
        let mut page = Self {
            table,
            choices: list::Choices::default(),
            editing: None,
            keeps_places: false,
            overview: None,
            loading: Loading::default(),
            filters: Filters::default(),
            sort: Sort::default(),
            search,
            searched: String::new(),
            is_compact: store.setting(compact_key(table)).as_deref() != Some("0"),
            column_choices: store.column_choices(table),
            column_order: store.column_order(),
            colours: LevelColours::load(&*store),
            columns: Vec::new(),
            lines: Vec::new(),
            chosen: Vec::new(),
            compact: Vec::new(),
            period: current_period(&*store),
            is_period_saved: false,
            hidden_kinds: hidden_kinds(&*store),
            weeks: Vec::new(),
            swarm: None,
            highlighted: None,
            problem: None,
            scroll: ScrollHandle::new(),
            store,
        };
        page.reload(cx);
        page
    }

    /// Reads the students again, outside the thread that draws.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if self.loading.start() {
            self.read_choices();
            self.load(cx);
        }
    }

    /// Only the students. It reads nothing on the thread that draws.
    pub fn reload_rows(&mut self, cx: &mut Context<Self>) {
        if self.loading.start() {
            self.load(cx);
        }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let table = self.table;
        let is_first = self.overview.is_none();
        let loading = cx.background_spawn(async move {
            let overview = load(&*store).map_err(|error| error.to_string())?;
            let filters =
                is_first.then(|| Filters::from_saved(&saved_filters(&*store, table), &overview));
            let choices = match table {
                StudentTable::Overview | StudentTable::Evaluations => StudentChoices::default(),
                StudentTable::List => store.student_choices().map_err(|error| error.to_string())?,
            };
            Ok::<_, String>((overview, filters, choices))
        });
        cx.spawn(async move |this, cx| {
            let loaded = loading.await;
            let _ = this.update(cx, |this, cx| {
                let mut keeps_places = false;
                match loaded {
                    Ok((overview, filters, choices)) => {
                        let ids = |overview: &Overview| -> Vec<i64> {
                            overview.students.iter().map(|row| row.id).collect()
                        };
                        let is_same = this.overview.as_ref().map(ids) == Some(ids(&overview));
                        keeps_places = std::mem::take(&mut this.keeps_places) && is_same;
                        this.choices = list::Choices::new(choices, &overview.custom_columns);
                        this.filters = filters
                            .unwrap_or_else(|| this.filters.clone())
                            .valid(&overview);
                        this.overview = Some(overview);
                        this.problem = None;
                    }
                    Err(error) => {
                        let problem = format!("De studenten konden niet worden gelezen: {error}");
                        this.problem = Some(problem.into());
                    }
                }
                if keeps_places {
                    cx.notify();
                } else {
                    this.arrange(cx);
                }
                if this.loading.finish() {
                    this.reload(cx);
                }
            });
        })
        .detach();
    }

    /// The choices that can also be made on another page.
    fn read_choices(&mut self) {
        let store = &*self.store;
        self.column_choices = store.column_choices(self.table);
        self.column_order = store.column_order();
        self.colours = LevelColours::load(store);
        self.hidden_kinds = hidden_kinds(store);
        self.period = current_period(store);
        self.is_period_saved = Period::saved(store).is_some();
    }

    /// The page comes in sight again. The students are the same.
    pub fn show_again(&mut self, cx: &mut Context<Self>) {
        self.read_choices();
        self.highlighted = None;
        self.arrange(cx);
    }

    pub fn show_swarm(&mut self, is_shown: bool, cx: &mut Context<Self>) {
        if self.swarm.is_some() != is_shown {
            self.swarm = is_shown.then(Swarm::default);
            self.arrange(cx);
        }
    }

    /// Works out the lines and the columns of the table, and the charts.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        self.searched = self.search.read(cx).text().to_string();
        let Some(overview) = &self.overview else {
            return;
        };
        let places = overview.students.iter().enumerate();
        let places: HashMap<i64, usize> = places.map(|(place, row)| (row.id, place)).collect();
        let shown = overview.shown(&self.filters, &self.searched);
        let grouping = self.filters.grouping;
        let grouping = grouping.unwrap_or_else(|| overview.standard_grouping());
        let (choices, order) = (&self.column_choices, &self.column_order);
        self.columns = overview.columns_in_groups(self.table, choices, order, grouping);
        if self.table != StudentTable::List {
            let chosen = match self.table {
                StudentTable::Evaluations => overview.shown(
                    &Filters {
                        who: self.filters.who,
                        ..Filters::default()
                    },
                    "",
                ),
                StudentTable::Overview | StudentTable::List => overview.shown(&self.filters, ""),
            };
            self.chosen = chosen.iter().map(|row| places[&row.id]).collect();
            self.weeks = week_counts(chosen.iter().copied(), self.period);
            if self.swarm.is_some() {
                let rows = chosen.iter().copied();
                self.swarm = Some(swarm(rows, self.period, &self.hidden_kinds));
            }
            let projects = overview.groups(chosen, Grouping::Squad, Sort::default());
            self.compact = compact::lines(&projects, &places);
        }
        self.lines.clear();
        for group in overview.groups(shown, grouping, self.sort) {
            if let Some(title) = group.title {
                self.lines.push(Line::Group {
                    title: title.into(),
                    subtitle: group.subtitle.into(),
                    colour: group.colour,
                    count: group.students.len(),
                });
            }
            let students = group.students.iter();
            let students = students.map(|row| Line::Student(places[&row.id]));
            self.lines.extend(students);
        }
        self.keep_editing();
    }

    pub fn counts(&self) -> Option<[Count; 3]> {
        let overview = self.overview.as_ref()?;
        (!overview.students.is_empty()).then(|| overview.counts())
    }

    /// In the order of the table, each student once. None when there are no students at all.
    pub fn students_on_screen(&self) -> Option<Vec<i64>> {
        let students = &self.overview.as_ref()?.students;
        if students.is_empty() {
            return None;
        }
        let mut seen = HashSet::new();
        let ids = self.lines.iter().filter_map(|line| match line {
            Line::Student(place) => Some(students[*place].id),
            Line::Group { .. } => None,
        });
        Some(ids.filter(|id| seen.insert(*id)).collect())
    }

    /// The students that the page is about, also when there is no table.
    pub fn chosen_students(&self) -> Option<Vec<i64>> {
        let students = &self.overview.as_ref()?.students;
        let ids = self.chosen.iter().map(|place| students[*place].id);
        (!students.is_empty()).then(|| ids.collect())
    }

    pub fn chosen_rows(&self) -> impl Iterator<Item = &StudentRow> {
        let students = self.overview.iter().flat_map(|overview| &overview.students);
        let students: Vec<&StudentRow> = students.collect();
        self.chosen.iter().map(move |place| students[*place])
    }

    /// What differs from the standard in the filters of this table.
    fn changed_filters(&self) -> HashMap<String, String> {
        let mut changed = self.filters.changed();
        if self.table == StudentTable::Evaluations {
            changed.remove(WHO);
        }
        changed
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.search.focus_handle(cx);
        window.focus(&focus, cx);
        self.search.update(cx, TextField::select_everything);
    }

    fn filter(&mut self, filters: Filters, cx: &mut Context<Self>) {
        self.filters = match &self.overview {
            Some(overview) => filters.valid(overview),
            None => filters,
        };
        let mut result = self.store.save_filters(self.table, &self.changed_filters());
        if self.table == StudentTable::Evaluations {
            let who = self
                .store
                .set_setting(EVALUATIONS_WHO, &self.filters.who.key());
            result = result.and(who);
        }
        self.saved(result);
        self.arrange(cx);
    }

    fn set_hidden(&mut self, student: i64, is_hidden: bool, cx: &mut Context<Self>) {
        let result = self.store.set_hidden(student, is_hidden);
        if result.is_ok()
            && let Some(overview) = &mut self.overview
            && let Some(row) = overview.students.iter_mut().find(|row| row.id == student)
        {
            row.is_hidden = is_hidden;
        }
        self.saved(result);
        self.arrange(cx);
        cx.emit(TableEvent::Changed);
    }

    /// Saves a change of one student, and shows it.
    fn change(&mut self, result: Result<(), StoreError>, cx: &mut Context<Self>) {
        let is_saved = result.is_ok();
        self.saved(result);
        if is_saved {
            self.keeps_places = true;
            self.reload(cx);
            cx.emit(TableEvent::Changed);
        }
        cx.notify();
    }

    fn toggle_column(&mut self, column: Column, cx: &mut Context<Self>) {
        let is_on = self.columns.contains(&column);
        self.column_choices.insert(column.key(self.table), !is_on);
        let result = self
            .store
            .save_column_choices(self.table, &self.column_choices);
        self.saved(result);
        self.arrange(cx);
    }

    pub fn toggle_kind(&mut self, kind: BlockKind, cx: &mut Context<Self>) {
        let result = toggle_kind(&*self.store, kind);
        self.saved(result);
        self.hidden_kinds = hidden_kinds(&*self.store);
        self.arrange(cx);
    }

    fn toggle_colour(&mut self, kind: LevelKind, cx: &mut Context<Self>) {
        let result = self.store.save_colours_off(&self.colours.toggled(kind));
        self.colours = LevelColours::load(&*self.store);
        self.saved(result);
        cx.notify();
    }

    fn toggle_compact(&mut self, cx: &mut Context<Self>) {
        self.is_compact = !self.is_compact;
        let compact = if self.is_compact { "1" } else { "0" };
        let result = self.store.set_setting(compact_key(self.table), compact);
        self.saved(result);
        cx.notify();
    }

    fn saved(&mut self, result: Result<(), StoreError>) {
        self.problem = result
            .is_err()
            .then(|| "De keuze kon niet worden bewaard.".into());
    }
}

/// Spec 001, F20.
pub fn no_students(cx: &mut Context<TableView>) -> Div {
    let title = div()
        .text_size(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .child("Nog geen studenten");
    let hint = "Verbind rechtsboven met Portflow. Studenten die hun portfolio met jou delen, \
                komen hier vanzelf te staan.";
    card()
        .debug_selector(|| "no-students".into())
        .px(px(32.))
        .py(px(28.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(title)
        .child(div().text_color(theme::text_muted()).child(hint))
        .child(div().flex().child(add_button("Studenten toevoegen", cx)))
}

/// Spec 004, F2.
fn add_button(label: &'static str, cx: &mut Context<TableView>) -> Stateful<Div> {
    button(label, Emphasis::Primary)
        .flex_none()
        .on_click(cx.listener(|_, _, _, cx| cx.emit(TableEvent::Add)))
}

impl TableView {
    /// None until it is loaded for the first time.
    pub fn has_students(&self) -> Option<bool> {
        let overview = self.overview.as_ref()?;
        Some(!overview.students.is_empty())
    }

    pub fn problem(&self) -> Option<Div> {
        self.problem.clone().map(|problem| {
            div()
                .debug_selector(|| "overview-problem".into())
                .text_color(theme::accent())
                .child(problem)
        })
    }

    /// The table with everything around it. It fills its place, or is `most` high at most.
    pub fn detailed(&self, has_filters: bool, cx: &mut Context<Self>) -> Option<Div> {
        let overview = self.overview.as_ref()?;
        let shown = card()
            .flex()
            .flex_col()
            .flex_none()
            .child(self.toolbar(overview, has_filters, cx))
            .child(self.table(overview, cx))
            .child(self.footer(overview));
        Some(shown)
    }

    /// "Evaluaties per week" of the students of the page. The page with evaluations has the period
    /// at the top.
    pub fn week_card(&self, cx: &mut Context<Self>) -> Div {
        let on_kind = self.on_kind(cx);
        self.period_card("Evaluaties per week", cx).child(week_bars(
            &self.weeks,
            &self.hidden_kinds,
            &self.colours,
            &on_kind,
        ))
    }

    /// Spec 056. `width` is about how wide the card is.
    pub fn swarm_card(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let shown = self.period_card("Evaluaties per dag", cx);
        let Some(swarm) = self.swarm.as_ref().filter(|swarm| swarm.all > 0) else {
            return shown.child(charts::empty(charts::NOTHING));
        };
        let mondays: Vec<Date> = self.weeks.iter().map(|week| week.monday).collect();
        let on_kind = self.on_kind(cx);
        shown
            .child(if swarm.dots.is_empty() {
                charts::empty(charts::ALL_HIDDEN)
            } else {
                swarm_dots(swarm, &mondays, width, self.highlighted, |dot, request| {
                    dot.on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(TableEvent::OpenEvaluation(request));
                    }))
                })
            })
            .child(swarm_legend(&self.hidden_kinds, &on_kind))
    }

    fn on_kind(&self, cx: &Context<Self>) -> OnKind {
        let table = cx.entity();
        Rc::new(move |kind, _, cx| table.update(cx, |table, cx| table.toggle_kind(kind, cx)))
    }

    /// A card about the period, with the way to change it (spec 029, F5).
    fn period_card(&self, title: &'static str, cx: &Context<Self>) -> Div {
        card_with_icon(title, Some(self.period_icon(title, cx))).child(self.period_text())
    }

    fn period_icon(&self, place: &'static str, cx: &Context<Self>) -> Stateful<Div> {
        period_icon(place).on_click(cx.listener(|_, _, _, cx| {
            cx.emit(TableEvent::Settings(SettingsPlace::Period));
        }))
    }

    fn period_text(&self) -> Div {
        period_text(self.period, self.is_period_saved)
    }

    /// For a page without a card about the period.
    pub fn period_line(&self, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(self.period_text())
            .child(self.period_icon("los", cx))
    }

    /// The name of a student: a click opens their page, and the mouse on it shows their dots.
    fn name_link(
        &self,
        id: gpui::ElementId,
        row: &StudentRow,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let student = row.id;
        div()
            .id(id)
            .min_w_0()
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|style| style.underline())
            .child(row.name.clone())
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(TableEvent::Open(student))))
            .when(self.swarm.is_some(), |name| {
                name.on_hover(cx.listener(move |this, is_over: &bool, _, cx| {
                    if *is_over {
                        this.highlighted = Some(student);
                    } else if this.highlighted == Some(student) {
                        this.highlighted = None;
                    }
                    cx.notify();
                }))
            })
    }
}

/// "Assessment ingeleverd", which opens the request (spec 059, F2).
fn assessment_mark(row: &StudentRow, cx: &Context<TableView>) -> Option<Stateful<Div>> {
    let assessment = row.progress.full_assessments.last()?;
    let request = assessment.request_id;
    let selector = format!("assessment van {}", row.name);
    let mark = tag("Assessment ingeleverd", theme::assessment())
        .id("assessment")
        .debug_selector(|| selector)
        .when_some(request, |mark, request| {
            mark.cursor_pointer()
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(TableEvent::OpenEvaluation(request));
                }))
        });
    Some(mark)
}

pub fn chart_card(title: &'static str) -> Div {
    card_with_icon(title, None)
}

/// With an icon at the right of the title.
pub fn card_with_icon(title: &'static str, icon: Option<Stateful<Div>>) -> Div {
    let title = heading(title).debug_selector(|| format!("kaart {title}"));
    let head = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .child(title)
        .children(icon);
    card()
        .flex_none()
        .px(px(SIDE))
        .py(px(28.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(head)
}

/// Opens the setting of the period. `place` tells the icons on one page apart.
pub fn period_icon(place: &'static str) -> Stateful<Div> {
    let name = "semesterperiode aanpassen";
    div()
        .id(SharedString::from(format!("{name} {place}")))
        .debug_selector(|| name.into())
        .flex_none()
        .p(px(6.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|style| style.bg(theme::page()))
        .tooltip(tooltip(["Semesterperiode aanpassen"]))
        .child(icon(Icon::Sliders, px(18.)).text_color(theme::text_muted()))
}

pub fn period_text(period: Period, is_saved: bool) -> Div {
    let note = if is_saved {
        ""
    } else {
        " (het lopende semester)"
    };
    let period = period.text();
    let text = format!("{period}{note}");
    div()
        .text_size(px(14.))
        .text_color(theme::text_muted())
        .debug_selector(|| period)
        .child(text)
}

/// The list with basic data is a page of its own.
impl Render for TableView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.has_students() {
            None => None,
            Some(false) => Some(no_students(cx)),
            Some(true) => self.detailed(true, cx),
        };
        div()
            .id("students-page")
            .size_full()
            .overflow_y_scroll()
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(24.))
            .children(self.problem())
            .children(content)
    }
}
