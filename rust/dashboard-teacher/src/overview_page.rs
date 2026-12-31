//! The overview of all students with their progress (spec 001; spec 019, F4-F9; spec 023; spec 028).

mod cells;
mod list;
mod table;
mod toolbar;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use domain::{
    Column, Count, Filters, LEF, Overview, OverviewStore, Period, Sort, StoreError, StudentChoices,
    StudentDetailsStore, StudentTable,
};
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, EventEmitter, Focusable, FontWeight, ScrollHandle, SharedString,
    Stateful, UniformListScrollHandle, Window, div, px,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use sync::Scope;
use ui::{Emphasis, TextField, button, theme};

/// The setting that is "0" when the filters are unfolded (spec 028, F5).
fn compact_key(table: StudentTable) -> &'static str {
    match table {
        StudentTable::Overview => "filters_compact_overview",
        StudentTable::List => "filters_compact_students",
    }
}

/// What the table asks of the page around it.
pub enum TableEvent {
    /// A student changed.
    Changed,
    Add,
    /// Opens the form of this student.
    Edit(i64),
    /// Opens the page where the choices of this column are managed (spec 022, F2).
    Manage(Column),
}

/// The period of the user, or else the running semester (spec 001, F22).
pub fn current_period(store: &dyn OverviewStore) -> Period {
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

/// A table of students, with filters: the overview, or the list with their basic data.
pub struct OverviewPage {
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
    is_loading: bool,
    /// Something changed during the loading.
    is_outdated: bool,
    filters: Filters,
    sort: Sort,
    search: Entity<TextField>,
    /// What the lines were made for.
    searched: String,
    is_compact: bool,
    column_choices: HashMap<String, bool>,
    colours_off: Vec<String>,
    columns: Vec<Column>,
    lines: Vec<Line>,
    problem: Option<SharedString>,
    /// Sideways.
    scroll: ScrollHandle,
    list_scroll: UniformListScrollHandle,
}

impl EventEmitter<TableEvent> for OverviewPage {}

impl OverviewPage {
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
            is_loading: false,
            is_outdated: false,
            filters: Filters::default(),
            sort: Sort::default(),
            search,
            searched: String::new(),
            is_compact: store.setting(compact_key(table)).as_deref() != Some("0"),
            column_choices: store.column_choices(table),
            colours_off: store.colours_off(),
            columns: Vec::new(),
            lines: Vec::new(),
            problem: None,
            scroll: ScrollHandle::new(),
            list_scroll: UniformListScrollHandle::new(),
            store,
        };
        page.reload(cx);
        page
    }

    /// Reads the students again, outside the thread that draws. During a fetch round this is
    /// asked for after every student, so one at a time.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if self.is_loading {
            self.is_outdated = true;
            return;
        }
        self.is_loading = true;
        let store = self.store.clone();
        let table = self.table;
        let is_first = self.overview.is_none();
        let loading = cx.background_spawn(async move {
            let overview = load(&*store).map_err(|error| error.to_string())?;
            let filters =
                is_first.then(|| Filters::from_saved(&store.saved_filters(table), &overview));
            let choices = match table {
                StudentTable::Overview => StudentChoices::default(),
                StudentTable::List => store.student_choices().map_err(|error| error.to_string())?,
            };
            Ok::<_, String>((overview, filters, choices))
        });
        cx.spawn(async move |this, cx| {
            let loaded = loading.await;
            let _ = this.update(cx, |this, cx| {
                this.is_loading = false;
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
                if std::mem::take(&mut this.is_outdated) {
                    this.reload(cx);
                }
            });
        })
        .detach();
    }

    /// Works out the lines and the columns of the table.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        self.searched = self.search.read(cx).text().to_string();
        let Some(overview) = &self.overview else {
            return;
        };
        self.columns = overview.columns(self.table, &self.column_choices);
        let places = overview.students.iter().enumerate();
        let places: HashMap<i64, usize> = places.map(|(place, row)| (row.id, place)).collect();
        let shown = overview.shown(&self.filters, &self.searched);
        let grouping = self.filters.grouping;
        let grouping = grouping.unwrap_or_else(|| overview.standard_grouping());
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
        let result = self.store.save_filters(self.table, &self.filters.changed());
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

    fn toggle_colour(&mut self, kind: &str, cx: &mut Context<Self>) {
        let count = self.colours_off.len();
        self.colours_off.retain(|off| off != kind);
        if self.colours_off.len() == count {
            self.colours_off.push(kind.into());
        }
        let result = self.store.save_colours_off(&self.colours_off);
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

fn card() -> Div {
    div()
        .rounded(px(12.))
        .border_1()
        .border_color(theme::border())
        .bg(theme::card())
}

/// Spec 001, F20.
fn no_students(cx: &mut Context<OverviewPage>) -> Div {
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
fn add_button(label: &'static str, cx: &mut Context<OverviewPage>) -> Stateful<Div> {
    button(label, Emphasis::Primary)
        .flex_none()
        .on_click(cx.listener(|_, _, _, cx| cx.emit(TableEvent::Add)))
}

impl Render for OverviewPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let problem = self.problem.clone().map(|problem| {
            div()
                .debug_selector(|| "overview-problem".into())
                .text_color(theme::accent())
                .child(problem)
        });
        let content = self.overview.as_ref().map(|overview| {
            if overview.students.is_empty() {
                return no_students(cx);
            }
            card()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(self.toolbar(overview, cx))
                .child(self.table(overview, cx))
                .child(self.footer(overview))
        });
        div()
            .size_full()
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(problem)
            .children(content)
    }
}
