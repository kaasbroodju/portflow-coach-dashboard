//! The section "Vooruit werken" in the settings (spec 090).

use std::sync::Arc;

use domain::ShownNames;
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, SharedString, Window, div, px};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use ollama_agent::{Ahead, AheadPlan, AheadResult, AheadWorker, Indexer};
use ui::{Emphasis, button, theme};

use crate::ai_parts::progress_bar;
use crate::index_settings::indexing_text;
use crate::parts::{counted, muted, problem_line};
use crate::theme_settings::ThemeParts;

pub struct AheadSettings {
    worker: Arc<AheadWorker>,
    names: Arc<dyn ShownNames>,
    indexer: Arc<Indexer>,
    plan: Option<Result<AheadPlan, SharedString>>,
    was_running: bool,
}

fn time(at: Timestamp) -> String {
    let at = TimeZone::system().to_datetime(at);
    at.strftime("%-d-%-m-%Y om %H:%M").to_string()
}

impl AheadSettings {
    pub fn new(parts: &ThemeParts, indexer: Arc<Indexer>) -> Self {
        Self {
            worker: parts.ahead.clone(),
            names: parts.store.clone(),
            indexer,
            plan: None,
            was_running: false,
        }
    }

    /// What there is to do.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        let worker = self.worker.clone();
        let loading = cx.background_spawn(async move {
            worker.plan().map_err(|error| {
                SharedString::from(format!(
                    "Wat er te doen is, kan niet worden gelezen: {error}"
                ))
            })
        });
        cx.spawn(async move |this, cx| {
            let plan = loading.await;
            let _ = this.update(cx, |this, cx| {
                this.plan = Some(plan);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn changed(&mut self, cx: &mut Context<Self>) {
        let is_running = self.worker.state().is_running;
        if std::mem::replace(&mut self.was_running, is_running) && !is_running {
            self.open(cx);
        }
        cx.notify();
    }

    /// Below the title of the folded section.
    pub fn summary(&self) -> SharedString {
        let state = self.worker.state();
        match state.ended {
            _ if state.is_running => format!("{}…", state.step).into(),
            Some(at) if state.was_stopped => format!("Gestopt op {}", time(at)).into(),
            Some(at) => format!("Klaar op {}", time(at)).into(),
            None => "Laat de AI het zware werk alvast doen, bijvoorbeeld 's nachts".into(),
        }
    }

    fn running(&self, state: &Ahead, cx: &Context<Self>) -> Div {
        let stop = button("Stoppen", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, _| this.worker.stop()));
        let indexing = self.indexer.state();
        let (step, done, total) = if indexing.is_running && state.total == 0 {
            (indexing_text(&indexing), indexing.done, indexing.total)
        } else {
            (state.step.clone(), state.done, state.total)
        };
        let percent = u8::try_from(done * 100 / total.max(1)).unwrap_or(100);
        let note = "De laptop gaat zolang niet vanzelf in slaapstand; het scherm mag uit. De klep \
                    dichtdoen of het dashboard sluiten stopt het werk wel.";
        div()
            .debug_selector(|| "vooruit werken bezig".into())
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(div().flex_1().min_w_0().child(step))
                    .child(stop),
            )
            .child(progress_bar(percent))
            .child(muted(note))
    }

    fn plan(&self, plan: AheadPlan, cx: &Context<Self>) -> Div {
        let overviews = counted(plan.overviews, "AI-overzicht", "AI-overzichten");
        let mut todo = vec!["de zoekindex bijwerken".to_string()];
        if plan.overviews > 0 {
            todo.push(format!("{overviews} maken (enkele minuten per stuk)"));
        }
        if plan.themes > 0 && plan.requests > 0 {
            let requests = counted(plan.requests, "verzoek", "verzoeken");
            let themes = counted(plan.themes, "thema", "thema's");
            todo.push(format!("{requests} toetsen aan {themes}"));
        }
        let last = todo.pop().unwrap_or_default();
        let todo = if todo.is_empty() {
            last
        } else {
            format!("{} en {last}", todo.join(", "))
        };
        let start = button("Vooruit werken", Emphasis::Primary)
            .debug_selector(|| "nu vooruit werken".into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.was_running = this.worker.start();
                this.changed(cx);
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(format!("Te doen: {todo}."))
            .child(div().flex().child(start))
    }
}

/// The title of a request can have the name of the student.
fn results(state: &Ahead, at: Timestamp, names: &dyn ShownNames) -> Div {
    let end = if state.was_stopped {
        format!("Gestopt op {}. Wat al klaar was, blijft bewaard.", time(at))
    } else {
        format!("Klaar op {}.", time(at))
    };
    let lines = state.results.iter().map(|result| {
        let AheadResult {
            what,
            is_ok,
            detail,
        } = result;
        let (mark, colour) = if *is_ok {
            ("✓", theme::dot_green())
        } else {
            ("–", theme::accent())
        };
        let detail = (!detail.is_empty()).then(|| muted(detail.clone()));
        let what = names.shown(what);
        let selector = what.clone();
        div()
            .debug_selector(|| selector)
            .flex()
            .gap(px(8.))
            .child(div().flex_none().w(px(12.)).text_color(colour).child(mark))
            .child(div().flex_1().min_w_0().child(what).children(detail))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(end))
        .children(lines)
}

impl Render for AheadSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let about = "Voor verzoeken die op jou wachten, zodat alles klaarstaat als jij gaat \
                     beoordelen. Een verzoek dat al een AI-overzicht heeft, slaat het over. \
                     Alleen met het model op deze laptop.";
        let state = self.worker.state();
        let shown = div().flex().flex_col().gap(px(14.)).child(muted(about));
        let shown = if state.is_running {
            shown.child(self.running(&state, cx))
        } else {
            match &self.plan {
                None => shown,
                Some(Ok(plan)) => shown.child(self.plan(*plan, cx)),
                Some(Err(problem)) => shown.child(problem_line(problem.clone())),
            }
        };
        shown.children(state.ended.map(|at| results(&state, at, &*self.names)))
    }
}
