//! The open review requests: to the user, and to colleagues (specs 030 and 052).

use std::sync::Arc;

use domain::{
    EvaluationStore, Filters, LEF, Overview, RequestLine, StudentTable, Who, colleague_requests,
};
use gpui::prelude::*;
use gpui::{Context, Div, EventEmitter, ScrollHandle, SharedString, Stateful, Window, div, px};
use jiff::tz::TimeZone;
use ui::{Select, theme};

use crate::evaluation_page::OpenEvaluation;
use crate::evaluation_parts::{list_card, request_line};
use crate::overview_page::current_period;
use crate::parts::{Loading, OpenStudent, muted, problem_line};

/// Whose requests to a colleague are shown. Not the same choice as on the overview.
const WHO: &str = "evaluations_who";

struct Loaded {
    overview: Overview,
    who: Who,
    to_me: Vec<RequestLine>,
    were_fetched: bool,
    /// Of the chosen students.
    with_colleague: Vec<RequestLine>,
}

pub struct EvaluationsPage {
    store: Arc<dyn EvaluationStore>,
    loaded: Option<Loaded>,
    loading: Loading,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
}

impl EventEmitter<OpenEvaluation> for EvaluationsPage {}
impl EventEmitter<OpenStudent> for EvaluationsPage {}

fn load(store: &dyn EvaluationStore) -> Result<Loaded, domain::StoreError> {
    let overview = store.overview(&LEF, current_period(store))?;
    let requests = store.requests_to_me()?;
    let saved = store.setting(WHO).map(|who| ("wie".to_string(), who));
    let filters = Filters::from_saved(&saved.into_iter().collect(), &overview);
    let who = filters.who;
    Ok(Loaded {
        with_colleague: colleague_requests(overview.shown(&filters, "")),
        to_me: requests.lines(&LEF, &TimeZone::system()),
        were_fetched: requests.were_fetched,
        who,
        overview,
    })
}

impl EvaluationsPage {
    pub fn new(store: Arc<dyn EvaluationStore>, cx: &mut Context<Self>) -> Self {
        let mut page = Self {
            store,
            loaded: None,
            loading: Loading::default(),
            problem: None,
            scroll: ScrollHandle::new(),
        };
        page.reload(cx);
        page
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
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
                    this.reload(cx);
                }
            });
        })
        .detach();
    }

    /// How many requests wait for the user: the number in the menu (spec 030, F6).
    pub fn count(&self) -> usize {
        self.loaded.as_ref().map_or(0, |loaded| loaded.to_me.len())
    }

    /// The chosen students, for refreshing. None when there are no students at all.
    pub fn students_on_screen(&self) -> Option<Vec<i64>> {
        let loaded = self.loaded.as_ref()?;
        let students = loaded.shown();
        (!loaded.overview.students.is_empty())
            .then(|| students.into_iter().map(|row| row.id).collect())
    }

    fn choose(&mut self, who: Who, cx: &mut Context<Self>) {
        let saved = self.store.set_setting(WHO, &who.key());
        self.problem = saved
            .is_err()
            .then(|| "De keuze kon niet worden bewaard.".into());
        if let Some(loaded) = &mut self.loaded {
            loaded.who = who;
            loaded.with_colleague = colleague_requests(loaded.shown());
        }
        cx.notify();
    }

    fn who(&self, loaded: &Loaded, cx: &Context<Self>) -> Div {
        let choices = loaded.overview.who_choices(StudentTable::Overview);
        let (who, labels): (Vec<Who>, Vec<String>) = choices.into_iter().unzip();
        let chosen = who.iter().position(|who| *who == loaded.who);
        let labels: Vec<SharedString> = labels.into_iter().map(Into::into).collect();
        let page = cx.entity();
        let select = Select::new(
            "wie",
            labels,
            chosen.unwrap_or_default(),
            move |place, _, cx| page.update(cx, |page, cx| page.choose(who[place], cx)),
        );
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(muted("Bij een collega: verzoeken van"))
            .child(select)
    }
}

impl Loaded {
    fn shown(&self) -> Vec<&domain::StudentRow> {
        let filters = Filters {
            who: self.who,
            ..Filters::default()
        };
        self.overview.shown(&filters, "")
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
        let cards = self.loaded.as_ref().map(|loaded| {
            let (nothing_to_me, nothing_with_colleague) = if loaded.were_fetched {
                (
                    "Er wachten geen evaluatieverzoeken op jouw beoordeling.",
                    "Er liggen geen evaluatieverzoeken van deze studenten bij een collega.",
                )
            } else {
                (
                    "De evaluatieverzoeken die op jouw beoordeling wachten, verschijnen hier na \
                     \"Verversen\".",
                    "De evaluatieverzoeken die bij een collega liggen, verschijnen hier na \
                     \"Verversen\".",
                )
            };
            let to_me = lines(&loaded.to_me, cx);
            let with_colleague = lines(&loaded.with_colleague, cx);
            // Each list in a parent of its own: the lines are numbered.
            let to_me = list_card("Te beoordelen door mij", to_me, nothing_to_me);
            let with_colleague = list_card(
                "Te beoordelen door collega",
                with_colleague,
                nothing_with_colleague,
            );
            [
                div().id("to-me").child(to_me).into_any_element(),
                self.who(loaded, cx).into_any_element(),
                div()
                    .id("with-colleague")
                    .child(with_colleague)
                    .into_any_element(),
            ]
        });
        div()
            .id("evaluations")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .children(self.problem.clone().map(problem_line))
            .children(cards.into_iter().flatten())
    }
}
