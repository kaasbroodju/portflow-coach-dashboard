//! "Statistieken": what students asked of the user, and what the user gave (spec 084).

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use domain::{
    AnswerCounts, AssessmentHistory, Deviation, EvaluationStore, LEF, Period, Sankey, sankey,
    show_all_assessments, shows_all_assessments,
};
use gpui::prelude::*;
use gpui::{
    Bounds, Context, Div, EventEmitter, MouseMoveEvent, PathBuilder, Pixels, Point, ScrollHandle,
    SharedString, Stateful, Window, canvas, div, point, px,
};
use ui::theme;

use crate::evaluation_parts::skill_code;
use crate::overview_page::chart_width;
use crate::parts::{Loading, READING_WIDTH, muted, page_content, problem_line};
use crate::student_table::{
    SettingsPlace, card_with_icon, chart_card, current_period, period_icon, period_text,
};

const CHART: &str = "Van aanvraag tot niveau";

pub struct ChangePeriod(pub SettingsPlace);

/// What the page shows of the history.
struct Shown {
    counts: AnswerCounts,
    sankey: Option<Sankey>,
    /// The requests that cannot be shown.
    unknown: usize,
}

pub struct MyAssessmentsPage {
    store: Arc<dyn EvaluationStore>,
    history: AssessmentHistory,
    shown: Option<Shown>,
    shows_all: bool,
    period: Period,
    is_period_saved: bool,
    /// The flow under the mouse, and where the mouse is in the chart.
    hovered: Option<(usize, Point<Pixels>)>,
    loading: Loading,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
}

impl EventEmitter<ChangePeriod> for MyAssessmentsPage {}

impl MyAssessmentsPage {
    pub fn new(store: Arc<dyn EvaluationStore>) -> Self {
        Self {
            history: AssessmentHistory::default(),
            shown: None,
            shows_all: false,
            period: current_period(&*store),
            is_period_saved: false,
            hovered: None,
            loading: Loading::default(),
            problem: None,
            scroll: ScrollHandle::new(),
            store,
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if !self.loading.start() {
            return;
        }
        let store = self.store.clone();
        let loading = cx.background_spawn(async move {
            store
                .assessment_history()
                .map_err(|error| error.to_string())
        });
        cx.spawn(async move |this, cx| {
            let loaded = loading.await;
            let _ = this.update(cx, |this, cx| {
                match loaded {
                    Ok(history) => {
                        this.history = history;
                        this.problem = None;
                        this.arrange(cx);
                    }
                    Err(error) => {
                        let problem =
                            format!("De beoordelingen konden niet worden gelezen: {error}");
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

    fn arrange(&mut self, cx: &mut Context<Self>) {
        self.shows_all = shows_all_assessments(&*self.store);
        self.period = current_period(&*self.store);
        self.is_period_saved = Period::saved(&*self.store).is_some();
        self.hovered = None;
        let period = (!self.shows_all).then_some(self.period);
        let user = self.store.setting("portflow_user_name");
        let (answers, unknown) = self.history.answers(&LEF, user.as_deref(), period);
        self.shown = Some(Shown {
            counts: AnswerCounts::new(&LEF, &answers),
            sankey: sankey(&LEF, &answers),
            unknown,
        });
        cx.notify();
    }

    fn show_all(&mut self, everything: bool, cx: &mut Context<Self>) {
        let result = show_all_assessments(&*self.store, everything);
        self.problem = result
            .err()
            .map(|_| "De keuze kon niet worden bewaard.".into());
        self.arrange(cx);
    }

    /// The choice between this semester and everything (spec 084, F5).
    fn bar(&self, cx: &Context<Self>) -> Div {
        let choice = |label: &'static str, everything: bool| {
            let is_chosen = self.shows_all == everything;
            div()
                .id(label)
                .debug_selector(|| label.into())
                .px(px(14.))
                .py(px(6.))
                .rounded(px(6.))
                .cursor_pointer()
                .when(is_chosen, |choice| {
                    choice
                        .bg(theme::primary())
                        .text_color(theme::sidebar_text_strong())
                })
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| this.show_all(everything, cx)))
        };
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .child(
                div()
                    .flex()
                    .p(px(3.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme::border())
                    .bg(theme::card())
                    .text_size(px(14.))
                    .child(choice("Huidig", false))
                    .child(choice("Alles", true)),
            )
    }

    /// What the page is about, with the way to change the period.
    fn period_card(&self, title: &'static str, cx: &Context<Self>) -> Div {
        if self.shows_all {
            return chart_card(title).child(muted("Alle opgehaalde verzoeken"));
        }
        let change = period_icon(title)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(ChangePeriod(SettingsPlace::Period))));
        card_with_icon(title, Some(change)).child(period_text(self.period, self.is_period_saved))
    }

    fn chart(&self, sankey: &Sankey, width: f32, cx: &Context<Self>) -> Stateful<Div> {
        let scale = width / sankey.width;
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let hovered = self.hovered.map(|(place, _)| place);
        let flows = canvas(
            {
                let bounds = bounds.clone();
                move |place, _, _| bounds.set(place)
            },
            {
                let ribbons = sankey.ribbons.clone();
                move |bounds, (), window, _| {
                    let at = |x: f32, y: f32| bounds.origin + point(px(x * scale), px(y * scale));
                    for (place, ribbon) in ribbons.iter().enumerate() {
                        let ((x0, y0), (x1, y1)) = (ribbon.from, ribbon.to);
                        let (middle, height) = ((x0 + x1) / 2., ribbon.height);
                        let mut path = PathBuilder::fill();
                        path.move_to(at(x0, y0));
                        path.cubic_bezier_to(at(x1, y1), at(middle, y0), at(middle, y1));
                        path.line_to(at(x1, y1 + height));
                        let (from, to) = (at(middle, y1 + height), at(middle, y0 + height));
                        path.cubic_bezier_to(at(x0, y0 + height), from, to);
                        path.close();
                        let mut colour = theme::category(ribbon.category);
                        colour.a = if hovered == Some(place) { 0.8 } else { 0.4 };
                        if let Ok(path) = path.build() {
                            window.paint_path(path, colour);
                        }
                    }
                }
            },
        )
        .size_full();
        let nodes = sankey.nodes.iter().map(|node| {
            let colour = node.category.map_or(theme::text_muted(), theme::category);
            let text = format!("{} · {}", node.label, node.count);
            let selector = format!("blok {text}");
            let block = div()
                .absolute()
                .left(px(node.x * scale))
                .top(px(node.y * scale))
                .w(px(sankey.node * scale))
                .h(px(node.height * scale))
                .bg(colour);
            let label = div()
                .debug_selector(|| selector)
                .absolute()
                .left(px((node.x + sankey.node) * scale + 6.))
                .top(px((node.y + node.height / 2.) * scale - 9.))
                .line_height(px(18.))
                .whitespace_nowrap()
                .child(text);
            [block, label]
        });
        let tip = self.hovered.and_then(|(place, mouse)| {
            let text = sankey.ribbons.get(place)?.text.clone();
            let selector = text.clone();
            let tip = div()
                .debug_selector(|| selector)
                .absolute()
                .left((mouse.x + px(12.)).min(px(width - 260.)))
                .top(mouse.y + px(14.))
                .px(px(10.))
                .py(px(5.))
                .rounded(px(6.))
                .bg(theme::sidebar())
                .text_color(theme::sidebar_text_strong())
                .whitespace_nowrap()
                .child(text);
            Some(tip)
        });
        div()
            .id("sankey")
            .debug_selector(|| "diagram".into())
            .relative()
            .w(px(width))
            .h(px(sankey.height * scale))
            .text_size(px(12.))
            .child(flows)
            .children(nodes.flatten())
            .children(tip)
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                let mouse = event.position - bounds.get().origin;
                let (x, y) = (f32::from(mouse.x) / scale, f32::from(mouse.y) / scale);
                let sankey = this.shown.as_ref().and_then(|shown| shown.sankey.as_ref());
                let mut ribbons = sankey.iter().flat_map(|sankey| &sankey.ribbons);
                let place = ribbons.position(|ribbon| ribbon.contains(x, y));
                let before = this.hovered;
                this.hovered = place.map(|place| (place, mouse));
                if this.hovered != before {
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(|this, is_over: &bool, _, cx| {
                if !is_over && this.hovered.take().is_some() {
                    cx.notify();
                }
            }))
    }
}

/// Where the user gave another level than was asked, a line per difference (spec 084, F10).
fn deviations(counts: &AnswerCounts) -> Div {
    let text = counts.text();
    let selector = text.clone();
    let lines = counts.deviations.iter().enumerate();
    let lines = lines.map(|(place, found)| {
        let Deviation {
            asked,
            given,
            count,
            skills,
        } = found;
        let skills = skills.iter().enumerate().map(|(place, (skill, count))| {
            let selector = format!("{} {asked} → {given}: {count}", skill.code);
            let times = (*count > 1).then(|| muted(format!("{count}×")).text_size(px(12.)));
            div()
                .debug_selector(|| selector)
                .flex()
                .items_center()
                .gap(px(4.))
                .child(skill_code(place, skill))
                .children(times)
        });
        div()
            .id(("afwijking", place))
            .flex()
            .items_center()
            .gap(px(14.))
            .py(px(9.))
            .border_t_1()
            .border_color(theme::border())
            .child(
                div()
                    .w(px(190.))
                    .flex_none()
                    .child(format!("gevraagd {asked}, gegeven {given}")),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .children(skills),
            )
            .child(muted(format!("{count} keer")).flex_none())
    });
    let nothing = (counts.deviations.is_empty() && counts.compared() > 0)
        .then(|| muted("Je gaf steeds het niveau dat de student vroeg."));
    chart_card("Anders dan gevraagd")
        .child(muted(text).debug_selector(|| selector))
        .child(div().text_size(px(14.)).children(lines))
        .children(nothing)
}

impl Render for MyAssessmentsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = chart_width(window, cx).min(READING_WIDTH - 72.);
        let content = self.shown.as_ref().map(|shown| {
            let Some(sankey) = &shown.sankey else {
                if shown.counts.given + shown.counts.denied > 0 {
                    let nothing = "Er is nog geen verzoek waarin de student een niveau vroeg en \
                                   jij een niveau gaf.";
                    let chart = self.period_card(CHART, cx).child(muted(nothing));
                    return vec![deviations(&shown.counts), chart];
                }
                let when = if self.shows_all {
                    "geen"
                } else {
                    "in deze semesterperiode geen"
                };
                return vec![self.period_card("Nog niets te tonen", cx).child(muted(format!(
                    "Er zijn {when} toegekende niveaus of weigeringen van jou bekend. Klik op \
                     Verversen om ze op te halen."
                )))];
            };
            let chart = self
                .period_card(CHART, cx)
                .child(muted("Alleen waar de student een niveau vroeg en jij een niveau gaf. Zelfassessments tellen \
                     niet mee."))
                .child(self.chart(sankey, width, cx));
            vec![deviations(&shown.counts), chart]
        });
        let unknown = self.shown.as_ref().map_or(0, |shown| shown.unknown);
        let unknown = (unknown > 0).then(|| {
            let (requests, are) = if unknown == 1 {
                ("verzoek", "staat")
            } else {
                ("verzoeken", "staan")
            };
            muted(format!(
                "{unknown} {requests} aan jou {are} er niet bij: de student staat niet in het \
                 dashboard, of de vaardigheden zijn niet opgehaald."
            ))
            .debug_selector(|| format!("{unknown} niet te tonen"))
        });
        div()
            .id("my-assessments")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .child(
                page_content(None)
                    .children(self.problem.clone().map(problem_line))
                    .child(self.bar(cx))
                    .children(content.into_iter().flatten())
                    .children(unknown),
            )
    }
}
