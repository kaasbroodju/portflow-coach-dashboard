//! The page with evaluations: the parts that the user chose, in their order (specs 029, 030, 052,
//! 057, 065, 068 and 082).

use std::sync::Arc;

use domain::{
    EvaluationStore, LEF, LaidOutPage, PageLayout, PagePart, RequestLine, StoreError,
    StudentDetailsStore, StudentTable, WorkItem, Workload, colleague_requests,
};
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, EventEmitter, ScrollHandle, SharedString, Stateful, Window, div, px,
};
use jiff::tz::TimeZone;
use ui::theme;

use crate::charts::{self, workload_chart};
use crate::evaluation_page::OpenEvaluation;
use crate::evaluation_parts::{list_card, request_line, today};
use crate::overview_page::all_off;
use crate::parts::{Loading, OpenStudent, muted, page_content, problem_line, text_link};
use crate::student_table::{SettingsPlace, TableEvent, TableView, chart_card, current_period};

/// About the requests to the user, whatever the choice "wie".
struct Loaded {
    to_me: Vec<RequestLine>,
    were_fetched: bool,
    /// Hidden until the student handed in the self-evaluation.
    unready: usize,
    work: Workload,
}

pub struct EvaluationsPage {
    store: Arc<dyn EvaluationStore>,
    /// The chosen students, with everything that shows them.
    table: Entity<TableView>,
    layout: PageLayout,
    loaded: Option<Loaded>,
    loading: Loading,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
}

impl EventEmitter<OpenEvaluation> for EvaluationsPage {}
impl EventEmitter<OpenStudent> for EvaluationsPage {}

fn load(store: &dyn EvaluationStore) -> Result<Loaded, StoreError> {
    let requests = store.requests_to_me()?;
    let zone = TimeZone::system();
    let user = store.setting("portflow_user_name");
    let histories = store.request_histories()?;
    let items = histories.iter();
    let items: Vec<WorkItem> = items
        .filter_map(|request| request.work(user.as_deref(), &zone))
        .collect();
    Ok(Loaded {
        to_me: requests.lines(&LEF, &zone),
        were_fetched: requests.were_fetched,
        unready: requests.unready,
        work: Workload::new(&items, current_period(store), today()),
    })
}

impl EvaluationsPage {
    pub fn new(
        store: Arc<impl EvaluationStore + StudentDetailsStore + 'static>,
        cx: &mut Context<Self>,
    ) -> Self {
        let table = cx.new(|cx| TableView::new(StudentTable::Evaluations, store.clone(), cx));
        cx.observe(&table, |_, _, cx| cx.notify()).detach();
        let mut page = Self {
            table,
            layout: PageLayout::load(&*store, LaidOutPage::Evaluations),
            store,
            loaded: None,
            loading: Loading::default(),
            problem: None,
            scroll: ScrollHandle::new(),
        };
        page.load(cx);
        page
    }

    pub fn table(&self) -> &Entity<TableView> {
        &self.table
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.table.update(cx, TableView::reload);
        self.load(cx);
    }

    /// The page comes in sight: the settings may have changed.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.layout = PageLayout::load(&*self.store, LaidOutPage::Evaluations);
        self.table.update(cx, TableView::show_again);
        cx.notify();
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        if !self.loading.start() {
            return;
        }
        let store = self.store.clone();
        let loading =
            cx.background_spawn(async move { load(&*store).map_err(|error| error.to_string()) });
        cx.spawn(async move |this, cx| {
            let loaded = loading.await;
            let _ = this.update(cx, |this, cx| {
                match loaded {
                    Ok(loaded) => {
                        this.loaded = Some(loaded);
                        this.problem = None;
                    }
                    Err(error) => {
                        let problem = format!("De evaluaties konden niet worden gelezen: {error}");
                        this.problem = Some(problem.into());
                    }
                }
                cx.notify();
                if this.loading.finish() {
                    this.load(cx);
                }
            });
        })
        .detach();
    }

    /// How many requests wait for the user: the number in the menu (spec 030, F6).
    pub fn count(&self) -> usize {
        self.loaded.as_ref().map_or(0, |loaded| loaded.to_me.len())
    }

    /// The chosen students, for refreshing. None is everyone (spec 065, F6).
    pub fn students_on_screen(&self, cx: &Context<impl Sized>) -> Option<Vec<i64>> {
        let students = self.table.read(cx).chosen_students();
        students.filter(|_| self.layout.uses_who())
    }

    fn part(&self, part: PagePart, cx: &mut Context<Self>) -> Option<Div> {
        let loaded = self.loaded.as_ref()?;
        let table = self.table.clone();
        // Each list in a parent of its own: the lines are numbered.
        let list = |id: &'static str, list: Div| div().flex_none().child(div().id(id).child(list));
        match part {
            PagePart::CompactTable => table.update(cx, |table, cx| {
                table.compact_card("Geen studenten bij deze keuze.", cx)
            }),
            PagePart::DetailedTable => table.update(cx, |table, cx| table.detailed(true, cx)),
            PagePart::WeekChart => Some(table.update(cx, |table, cx| table.week_card(cx))),
            PagePart::Workload => Some(work_card(loaded)),
            PagePart::ToReview => {
                let nothing = if loaded.were_fetched {
                    "Er wachten geen evaluatieverzoeken op jouw beoordeling."
                } else {
                    "De evaluatieverzoeken die op jouw beoordeling wachten, verschijnen hier na \
                     \"Verversen\"."
                };
                let lines = lines(&loaded.to_me, cx);
                let card = list_card("Te beoordelen door mij", lines, nothing);
                Some(
                    list("to-me", card)
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .children(unready_line(loaded.unready, cx)),
                )
            }
            PagePart::WithColleague => {
                let nothing = if loaded.were_fetched {
                    "Er liggen geen evaluatieverzoeken van deze studenten bij een collega."
                } else {
                    "De evaluatieverzoeken die bij een collega liggen, verschijnen hier na \
                     \"Verversen\"."
                };
                let requests = colleague_requests(table.read(cx).chosen_rows());
                let lines = lines(&requests, cx);
                Some(list(
                    "with-colleague",
                    list_card("Te beoordelen door collega", lines, nothing),
                ))
            }
            PagePart::Swarm => None,
        }
    }

    /// The period, and the choice "wie" as long as a part uses it (spec 065, F4). Above the first
    /// part that they are about.
    fn bar(&self, cx: &mut Context<Self>) -> Div {
        let uses_who = self.layout.uses_who();
        let (period, who) = self.table.update(cx, |table, cx| {
            (table.period_line(cx), table.who_select(cx))
        });
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(period)
            .children(who.filter(|_| uses_who))
    }
}

/// Nothing disappears without a word (spec 091, F3).
fn unready_line(count: usize, cx: &Context<EvaluationsPage>) -> Option<Div> {
    let text = match count {
        0 => return None,
        1 => "1 verzoek wacht nog op de zelfevaluatie van de student.".into(),
        count => format!("{count} verzoeken wachten nog op de zelfevaluatie van de student."),
    };
    let link = text_link("Instellen").underline();
    let link = link.on_click(cx.listener(|this, _, _, cx| {
        this.table.update(cx, |_, cx| {
            cx.emit(TableEvent::Settings(SettingsPlace::Evaluations));
        });
    }));
    let selector = text.clone();
    let line = div()
        .px(px(32.))
        .flex()
        .gap(px(8.))
        .child(muted(text).text_size(px(13.)))
        .child(link);
    Some(line.debug_selector(|| selector))
}

/// Spec 057, F1, F5.
fn work_card(loaded: &Loaded) -> Div {
    let card = chart_card("Mijn werkvoorraad");
    if !loaded.were_fetched {
        let hint = "Klik op Verversen om je evaluatieverzoeken op te halen.";
        card.child(charts::empty(hint))
    } else if loaded.work.is_empty() {
        let hint = "Nog geen evaluatieverzoeken aan jou in deze semesterperiode.";
        card.child(charts::empty(hint))
    } else {
        card.child(workload_chart(&loaded.work))
    }
}

/// A line opens the page of the request, or of the student when it has none.
fn lines(lines: &[RequestLine], cx: &Context<EvaluationsPage>) -> Vec<Stateful<Div>> {
    let lines = lines.iter().enumerate();
    lines
        .map(|(place, line)| {
            let shown = request_line(place, line);
            let (request, student) = (line.request_id, line.student);
            if request.is_none() && student.is_none() {
                return shown;
            }
            shown
                .cursor_pointer()
                .hover(|style| style.bg(theme::page()))
                .on_click(cx.listener(move |_, _, _, cx| match (request, student) {
                    (Some(request), _) => cx.emit(OpenEvaluation(request)),
                    (None, Some(student)) => cx.emit(OpenStudent(student)),
                    (None, None) => {}
                }))
        })
        .collect()
}

impl Render for EvaluationsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let table = self.table.read(cx).needed_width();
        let shown = self.layout.shown();
        let parts = if shown.is_empty() {
            let table = self.table.clone();
            let title = "Instellingen › Evaluaties";
            let place = SettingsPlace::Evaluations;
            vec![table.update(cx, |_, cx| all_off("onderdelen", title, place, cx))]
        } else {
            // What waits for the user does not depend on the period or on "wie".
            let first = shown.iter().position(|part| *part != PagePart::ToReview);
            let mut parts = Vec::new();
            for (place, part) in shown.into_iter().enumerate() {
                if first == Some(place) {
                    parts.push(self.bar(cx));
                }
                parts.extend(self.part(part, cx));
            }
            parts
        };
        div()
            .id("evaluations")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .child(
                page_content(Some(table))
                    .children(self.problem.clone().map(problem_line))
                    .children(self.table.read(cx).problem())
                    .children(parts),
            )
    }
}
