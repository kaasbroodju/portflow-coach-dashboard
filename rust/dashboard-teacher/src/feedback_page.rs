//! The feedback requests to the user: the open ones, and the completed ones of the last month
//! (spec 080, F3, F4, F9).

use std::sync::Arc;

use domain::{FeedbackLine, FeedbackStore, LEF, RECENT_DAYS, StoreError, uses_feedback_requests};
use gpui::prelude::*;
use gpui::{
    Context, Div, EventEmitter, FontWeight, ScrollHandle, SharedString, Stateful, Window, div, px,
};
use jiff::tz::TimeZone;
use ui::theme;

use crate::evaluation_parts::{line_moment, line_title, list_card, list_line, skill_code, today};
use crate::parts::{Loading, avatar, card, heading, muted, problem_line};

/// Opens the page of this request.
pub struct OpenFeedback(pub i64);

#[derive(Default)]
struct Loaded {
    is_on: bool,
    open: Vec<FeedbackLine>,
    completed: Vec<FeedbackLine>,
    were_fetched: bool,
}

pub struct FeedbackListPage {
    store: Arc<dyn FeedbackStore + Send + Sync>,
    loaded: Loaded,
    shows_completed: bool,
    loading: Loading,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
}

impl EventEmitter<OpenFeedback> for FeedbackListPage {}

fn load(store: &(dyn FeedbackStore + Send + Sync)) -> Result<Loaded, StoreError> {
    let requests = store.feedback_requests()?;
    let zone = TimeZone::system();
    Ok(Loaded {
        is_on: uses_feedback_requests(store),
        open: requests.lines(false, &LEF, &zone),
        completed: requests.lines(true, &LEF, &zone),
        were_fetched: requests.were_fetched,
    })
}

impl FeedbackListPage {
    pub fn new(store: Arc<dyn FeedbackStore + Send + Sync>, cx: &mut Context<Self>) -> Self {
        let mut page = Self {
            loaded: Loaded {
                is_on: uses_feedback_requests(&*store),
                ..Loaded::default()
            },
            store,
            shows_completed: false,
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
        let loading = cx.background_spawn(async move { load(&*store) });
        cx.spawn(async move |this, cx| {
            let loaded = loading.await;
            let _ = this.update(cx, |this, cx| {
                match loaded {
                    Ok(loaded) => {
                        this.loaded = loaded;
                        this.problem = None;
                    }
                    Err(error) => {
                        let problem =
                            format!("De feedbackverzoeken konden niet worden gelezen: {error}");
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

    /// Whether the menu has this page (F1).
    pub fn is_on(&self) -> bool {
        self.loaded.is_on
    }

    /// The number in the menu.
    pub fn count(&self) -> usize {
        self.loaded.open.len()
    }

    /// Folded at first (F9).
    fn completed(&self, cx: &Context<Self>) -> Div {
        let lines = &self.loaded.completed;
        let arrow = if self.shows_completed { "▾" } else { "▸" };
        let about = format!("· laatste {RECENT_DAYS} dagen · {}", lines.len());
        let head = div()
            .id("completed")
            .debug_selector(|| "Afgerond".into())
            .px(px(24.))
            .py(px(14.))
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .hover(|style| style.bg(theme::page()))
            .child(arrow)
            .child(heading("Afgerond"))
            .child(muted(about))
            .on_click(cx.listener(|this, _, _, cx| {
                this.shows_completed = !this.shows_completed;
                cx.notify();
            }));
        let nothing = lines.is_empty().then(|| {
            let nothing = format!(
                "Geen afgeronde feedbackverzoeken die in de laatste {RECENT_DAYS} dagen zijn \
                 gesteld."
            );
            muted(nothing).px(px(24.)).pb(px(20.))
        });
        let below = self.shows_completed.then(|| {
            div()
                .id("completed-lines")
                .children(self.lines(lines, true, cx))
                .children(nothing)
        });
        card().flex_none().child(head).children(below)
    }

    fn lines(
        &self,
        lines: &[FeedbackLine],
        is_completed: bool,
        cx: &Context<Self>,
    ) -> Vec<Stateful<Div>> {
        let lines = lines.iter().enumerate();
        let lines = lines.map(|(place, line)| {
            let id = line.id;
            shown_line(place, line, is_completed)
                .cursor_pointer()
                .hover(|style| style.bg(theme::page()))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenFeedback(id))))
        });
        lines.collect()
    }
}

fn shown_line(place: usize, line: &FeedbackLine, is_completed: bool) -> Stateful<Div> {
    let skills = line.skills.iter().enumerate();
    let skills = skills.map(|(place, skill)| skill_code(place, skill));
    let skills = div()
        .w(px(100.))
        .flex_none()
        .flex()
        .flex_wrap()
        .gap(px(4.))
        .when(line.skills.is_empty(), |skills| skills.child(muted("–")))
        .children(skills);
    let with = line.with();
    let selector = with.clone();
    let with = div()
        .debug_selector(|| selector)
        .flex_basis(px(180.))
        .flex_grow(1.)
        .min_w_0()
        .text_size(px(13.))
        .text_color(theme::text_muted())
        .child(with);
    let when = line_moment(line.when(is_completed, today()), line.days());
    // The date that the student wishes stands out.
    let when = if line.due.is_some() && !is_completed {
        when.font_weight(FontWeight::SEMIBOLD)
    } else {
        when.text_color(theme::text_muted())
    };
    let name = format!("{} · {}", line.name, line.on.text());
    list_line(place, format!("feedbackverzoek {}", line.name))
        .child(avatar(domain::initials(&line.student_name)))
        .child(line_title(line.student_name.clone(), None, name))
        .child(skills)
        .child(with)
        .child(when)
}

impl Render for FeedbackListPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let nothing = if self.loaded.were_fetched {
            "Er staan geen feedbackverzoeken voor je open."
        } else {
            "De feedbackverzoeken aan jou verschijnen hier na \"Verversen\"."
        };
        let open = list_card("Open", self.lines(&self.loaded.open, false, cx), nothing);
        div()
            .id("feedback")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .children(self.problem.clone().map(problem_line))
            .child(div().id("open").flex_none().child(open))
            .child(self.completed(cx))
    }
}
