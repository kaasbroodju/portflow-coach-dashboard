//! The section "Zoeken op betekenis" in the settings: the model for the search index, and making
//! that index (spec 088, F16).

use std::sync::Arc;

use domain::{INDEX_MODEL, INDEX_MODELS, IndexCounts, StoreError, index_model, index_updated};
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, SharedString, Window, div, px};
use jiff::tz::TimeZone;
use local_repository::Database;
use ollama_agent::{Agent, Indexer, Indexing, InstalledModel, Readiness, has_model};
use ui::{Emphasis, Select, button};

use crate::ai_parts::{download_progress, progress_bar};
use crate::parts::{muted, problem_line, radio_line};

const ONLY_NEW: &str = "Alleen nieuwe en gewijzigde teksten";
const EVERYTHING: &str = "Helemaal opnieuw";

#[derive(Clone)]
pub struct IndexParts {
    pub indexer: Arc<Indexer>,
    pub agent: Arc<Agent>,
    pub store: Arc<Database>,
}

impl IndexParts {
    /// "Bijgewerkt op 2-1-2027 om 14:05", or None when nothing is ready.
    pub fn updated(&self) -> Option<String> {
        let counts = self.indexer.counts().ok()?;
        let at = index_updated(&*self.store).filter(|_| counts.ready > 0)?;
        let at = TimeZone::system().to_datetime(at);
        Some(at.strftime("%-d-%-m-%Y om %H:%M").to_string())
    }
}

/// "Teksten indexeren: 8 van 120"
pub fn indexing_text(state: &Indexing) -> String {
    match state.total {
        0 => format!("{}…", state.step),
        total => format!("{}: {} van {total}", state.step, state.done),
    }
}

pub struct IndexSettings {
    parts: IndexParts,
    /// None while Ollama is asked.
    ready: Option<Readiness>,
    counts: IndexCounts,
    again: bool,
    was_busy: bool,
    problem: Option<SharedString>,
}

impl IndexSettings {
    pub fn new(parts: IndexParts) -> Self {
        Self {
            parts,
            ready: None,
            counts: IndexCounts::default(),
            again: false,
            was_busy: false,
            problem: None,
        }
    }

    /// When the settings open: the page does not wait for it.
    pub fn check(&mut self, cx: &mut Context<Self>) {
        let parts = self.parts.clone();
        let checking = cx.background_spawn(async move {
            let counts = parts.indexer.counts().unwrap_or_default();
            (parts.agent.check(), counts)
        });
        cx.spawn(async move |this, cx| {
            let (ready, counts) = checking.await;
            let _ = this.update(cx, |this, cx| {
                this.ready = Some(ready);
                this.counts = counts;
                cx.notify();
            });
        })
        .detach();
    }

    /// The indexer or the download did something.
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        let is_busy =
            self.parts.indexer.state().is_running || self.parts.agent.downloading().is_running;
        if std::mem::replace(&mut self.was_busy, is_busy) && !is_busy {
            self.check(cx);
        }
        cx.notify();
    }

    fn installed(&self) -> &[InstalledModel] {
        self.ready.as_ref().map_or(&[], |ready| &ready.index_models)
    }

    /// Below the title of the folded section.
    pub fn summary(&self) -> SharedString {
        let state = self.parts.indexer.state();
        if state.is_running {
            return indexing_text(&state).into();
        }
        match self.parts.updated() {
            Some(at) => format!("Bijgewerkt op {at}").into(),
            None => "Nog niet klaargezet".into(),
        }
    }

    fn choose(&mut self, model: &str, cx: &mut Context<Self>) {
        let saved: Result<(), StoreError> = self.parts.indexer.choose_model(model);
        self.problem = saved
            .is_err()
            .then(|| "De keuze kon niet worden bewaard.".into());
        self.check(cx);
        cx.notify();
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        self.was_busy = self.parts.indexer.start(self.again);
        self.again = false;
        self.changed(cx);
    }

    fn download(&mut self, model: &str, cx: &mut Context<Self>) {
        self.was_busy = self.parts.agent.download(model);
        self.changed(cx);
    }

    fn running(&self, state: &Indexing, cx: &Context<Self>) -> Div {
        let stop = button("Stoppen", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, _| this.parts.indexer.stop()));
        let text = div().flex_1().min_w_0().child(indexing_text(state));
        div()
            .debug_selector(|| "indexeren bezig".into())
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(text)
                    .child(stop),
            )
            .when(state.total > 0, |shown| {
                let percent = u8::try_from(state.done * 100 / state.total).unwrap_or(100);
                shown.child(progress_bar(percent))
            })
    }

    fn models(&self, model: &str, cx: &Context<Self>) -> Div {
        let mut names: Vec<String> = INDEX_MODELS.map(|known| known.name.into()).into();
        for installed in self.installed() {
            let name = &installed.name;
            let name = name.strip_suffix(":latest").unwrap_or(name);
            if !names.iter().any(|known| known == name) {
                names.push(name.into());
            }
        }
        if !names.iter().any(|known| known == model) {
            names.push(model.into());
        }
        let labels = names.iter().map(|name| -> SharedString {
            let is_missing = !has_model(self.installed(), name);
            match (name == INDEX_MODEL, is_missing) {
                (true, true) => format!("{name} (aangeraden, nog niet gedownload)"),
                (true, false) => format!("{name} (aangeraden)"),
                (false, true) => format!("{name} (nog niet gedownload)"),
                (false, false) => name.clone(),
            }
            .into()
        });
        let labels: Vec<SharedString> = labels.collect();
        let place = names.iter().position(|name| name == model);
        let section = cx.entity();
        let select = Select::new(
            "embeddingmodel",
            labels,
            place.unwrap_or_default(),
            move |place, _, cx| {
                section.update(cx, |section, cx| section.choose(&names[place], cx));
            },
        );
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child("Embeddingmodel")
            .child(select)
    }

    fn missing(&self, model: &str, cx: &Context<Self>) -> Div {
        let size = INDEX_MODELS.iter().find(|known| known.name == model);
        let size = size.map_or(String::new(), |known| format!(" ({})", known.size));
        let text = format!("Het model {model}{size} staat nog niet op deze laptop.");
        let download = self.parts.agent.downloading();
        let name = model.to_string();
        let start = button("Embeddingmodel downloaden", Emphasis::Primary).map(|start| {
            if download.is_running {
                return start.opacity(0.5);
            }
            start.on_click(cx.listener(move |this, _, _, cx| this.download(&name, cx)))
        });
        let shown = div().flex().flex_col().gap(px(10.)).child(text);
        shown
            .child(div().flex().child(start))
            .children(download_progress(&download))
    }

    fn making(&self, cx: &Context<Self>) -> Div {
        let IndexCounts { ready, total } = self.counts;
        let state = match self.parts.updated() {
            Some(at) => {
                format!("{ready} van {total} teksten staan klaar; laatst bijgewerkt op {at}.")
            }
            None if ready > 0 => format!("{ready} van {total} teksten staan klaar."),
            None => "Er staat nog niets klaar.".into(),
        };
        let choice = |label, again| {
            radio_line(label, self.again == again).on_click(cx.listener(move |this, _, _, cx| {
                this.again = again;
                cx.notify();
            }))
        };
        let note = muted("· leest ook alle bewijsstukken opnieuw; dat duurt veel langer");
        let all = choice(EVERYTHING, true).child(note.font_weight(FontWeight::NORMAL));
        let start = button("Nu indexeren", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.start(cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(state)
            .child(choice(ONLY_NEW, false))
            .child(all)
            .child(div().pt(px(6.)).flex().child(start))
    }
}

impl Render for IndexSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let about = "Hiermee vindt de Agent ook teksten die iets anders verwoorden dan jij. Het \
                     gebeurt op deze laptop, en alleen als jij het start.";
        let state = self.parts.indexer.state();
        let problem = self
            .problem
            .clone()
            .or_else(|| state.problem.clone().map(Into::into));
        let shown = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(muted(about))
            .children(problem.map(problem_line));
        if state.is_running {
            return shown.child(self.running(&state, cx));
        }
        let Some(ready) = &self.ready else {
            return shown.child(muted("Ollama controleren…"));
        };
        if let Some(problem) = &ready.problem {
            return shown.child(problem_line(problem.clone().into()));
        }
        let model = index_model(&*self.parts.store);
        let is_missing = !has_model(self.installed(), &model);
        let other = "Kies je een ander model, dan zet de volgende keer indexeren alle teksten \
                     opnieuw om.";
        shown
            .child(self.models(&model, cx))
            .child(muted(other))
            .child(if is_missing {
                self.missing(&model, cx)
            } else {
                self.making(cx)
            })
    }
}
