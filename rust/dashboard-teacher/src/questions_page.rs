//! Questions about the own data, answered by the model on this computer: the conversations at the
//! left, and the questions with their answers at the right (spec 088, F1-F7, F11).

mod cards;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use domain::{
    AskingStore, AskingTalk, LEF, QuestionState, Shown, ShownNames, StoreError, ThemeStore,
    estimate, show,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, FontWeight, ScrollHandle, SharedString,
    Stateful, Window, div, px,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use local_repository::Database;
use ollama_agent::{Agent, Asker, Asking, MANY_TEXTS, Readiness};
use ui::{
    Emphasis, LINE, Sent, TextField, button, rich_text_with_evidence, shown_with_line, theme,
};

use crate::ai_parts::{fold, progress_bar};
use crate::evaluation_parts::{SIDE, today};
use crate::index_settings::{IndexParts, indexing_text};
use crate::parts::{
    Loading, READING_WIDTH, card, confirmation, muted, problem_line, subheading, text_link,
};
use crate::reading_panel::Read;
use cards::{proposal_card, question_card};

const TALKS: f32 = 264.;
const GAP: f32 = 24.;
/// Letters of a question.
const LONGEST: usize = 2000;
/// Of an answer that is being written.
const SHOWN: usize = 1500;
const EXAMPLES: [&str; 4] = [
    "Welke reflecties die ik heb nagekeken zijn gebaseerd op Korthagen, en welke feedback gaf ik?",
    "Welke feedback gaf ik dit semester over testen?",
    "Welke evaluaties wachten nog op mijn beoordeling?",
    "Stel een thema voor op basis van mijn feedback bij OC.",
];

#[derive(Clone)]
pub struct QuestionParts {
    pub asker: Arc<Asker>,
    /// Knows whether Ollama runs.
    pub agent: Arc<Agent>,
    /// For the window: it can hide the names of students.
    pub store: Arc<Database>,
    pub index: IndexParts,
}

/// What a click on the page opens.
pub enum FromQuestions {
    Evaluation(i64),
    Student(i64),
    Read(Read),
    Setup,
    /// Where the themes are.
    Themes,
    /// Where the search index is made.
    Index,
}

#[derive(Default)]
struct Loaded {
    talks: Vec<AskingTalk>,
    /// None when the conversation is gone.
    talk: Option<i64>,
    questions: Vec<Shown>,
}

/// Where the page goes to when it is drawn.
#[derive(Clone, Copy)]
enum Jump {
    LastQuestion,
    /// The question and the place of the card.
    Card(i64, usize),
}

pub struct QuestionsPage {
    parts: QuestionParts,
    loaded: Loaded,
    /// None for a new conversation.
    talk: Option<i64>,
    /// The user wants to delete it.
    deleting: bool,
    field: Entity<TextField>,
    /// What is wrong with the question.
    problem: Option<SharedString>,
    /// None while Ollama is asked.
    ready: Option<Readiness>,
    /// What was saved of the running question when the page was loaded.
    seen: Option<(i64, usize)>,
    loading: Loading,
    opens_last: bool,
    jump: Option<Jump>,
    /// The folded parts that the user opened: the question, and the number of the card.
    opened: HashSet<(i64, String)>,
    scroll: ScrollHandle,
}

impl EventEmitter<FromQuestions> for QuestionsPage {}

fn load(store: &Database, talk: Option<i64>) -> Result<Loaded, StoreError> {
    let zone = TimeZone::system();
    let talks = store.asking_talks()?;
    let talk = talk.filter(|talk| talks.iter().any(|known| known.id == *talk));
    let questions = match talk {
        Some(talk) => store.questions(talk)?,
        None => Vec::new(),
    };
    let questions = questions.into_iter();
    let questions = questions.map(|question| show(store, &zone, question));
    Ok(Loaded {
        questions: questions.collect::<Result<_, _>>()?,
        talks,
        talk,
    })
}

impl QuestionsPage {
    pub fn new(parts: QuestionParts, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            let field = TextField::new("Stel een vraag over je studenten…", cx);
            field.rows(2).sends()
        });
        cx.subscribe(&field, |this, _, _: &Sent, cx| this.ask(cx))
            .detach();
        Self {
            parts,
            loaded: Loaded::default(),
            talk: None,
            deleting: false,
            field,
            problem: None,
            ready: None,
            seen: None,
            loading: Loading::default(),
            opens_last: false,
            jump: None,
            opened: HashSet::new(),
            scroll: ScrollHandle::new(),
        }
    }

    /// It does not wait for Ollama (F1).
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.deleting = false;
        self.reload(cx);
        let agent = self.parts.agent.clone();
        let checking = cx.background_spawn(async move { agent.check() });
        cx.spawn(async move |this, cx| {
            let ready = checking.await;
            let _ = this.update(cx, |this, cx| {
                this.ready = Some(ready);
                cx.notify();
            });
        })
        .detach();
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        if !self.loading.start() {
            return;
        }
        let state = self.parts.asker.state();
        self.seen = state.map(|state| (state.question, state.saved));
        let (store, talk) = (self.parts.store.clone(), self.talk);
        let loading = cx.background_spawn(async move { load(&store, talk) });
        cx.spawn(async move |this, cx| {
            let loaded = loading.await;
            let _ = this.update(cx, |this, cx| {
                // Otherwise the user opened another conversation in the meantime.
                if this.talk == talk {
                    match loaded {
                        Ok(loaded) => {
                            this.talk = loaded.talk;
                            this.loaded = loaded;
                            if std::mem::take(&mut this.opens_last) {
                                this.jump = Some(Jump::LastQuestion);
                            }
                        }
                        Err(error) => {
                            let problem =
                                format!("De gesprekken konden niet worden gelezen: {error}");
                            this.problem = Some(problem.into());
                        }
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

    /// The model did something, maybe for another page.
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        let state = self.parts.asker.state();
        if state.is_some_and(|state| self.seen != Some((state.question, state.saved))) {
            self.reload(cx);
        }
        cx.notify();
    }

    fn open_talk(&mut self, talk: Option<i64>, cx: &mut Context<Self>) {
        self.talk = talk;
        self.deleting = false;
        self.problem = None;
        self.opens_last = true;
        self.loaded.questions.clear();
        self.field.update(cx, |field, cx| {
            field.set_placeholder(
                if talk.is_some() {
                    "Vraag verder…"
                } else {
                    "Stel een vraag over je studenten…"
                },
                cx,
            );
        });
        self.reload(cx);
        cx.notify();
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        let question = self.field.read(cx).text().trim().to_string();
        self.ask_this(&question, cx);
    }

    fn ask_this(&mut self, question: &str, cx: &mut Context<Self>) {
        let question = self.parts.store.real(question);
        let asked = if question.is_empty() {
            Err("Typ eerst een vraag.".into())
        } else if question.chars().count() > LONGEST {
            Err(format!("Deze vraag is te lang (hooguit {LONGEST} tekens)."))
        } else {
            match self.parts.asker.start(&question, self.talk) {
                Ok(Some(talk)) => Ok(talk),
                Ok(None) => {
                    Err("Er loopt nog een vraag. Wacht tot die klaar is, of stop hem eerst.".into())
                }
                Err(error) => Err(format!("De vraag kon niet worden bewaard: {error}")),
            }
        };
        match asked {
            Ok(talk) => {
                self.field.update(cx, TextField::clear);
                self.open_talk(Some(talk), cx);
            }
            Err(problem) => {
                self.problem = Some(problem.into());
                cx.notify();
            }
        }
    }

    fn delete(&mut self, cx: &mut Context<Self>) {
        let Some(talk) = self.talk else {
            return;
        };
        let running = self.parts.asker.state();
        if running.is_some_and(|state| state.is_running && state.talk == talk) {
            self.parts.asker.stop();
        }
        match self.parts.store.delete_talk(talk) {
            Ok(()) => self.open_talk(None, cx),
            Err(error) => {
                let problem = format!("Het gesprek kon niet worden verwijderd: {error}");
                self.problem = Some(problem.into());
                cx.notify();
            }
        }
    }

    fn fold(&mut self, question: i64, part: &str, cx: &mut Context<Self>) {
        let part = (question, part.to_string());
        if !self.opened.remove(&part) {
            self.opened.insert(part);
        }
        cx.notify();
    }

    fn talks(&self, cx: &Context<Self>) -> Stateful<Div> {
        let zone = TimeZone::system();
        let today = today();
        let is_today = |talk: &&AskingTalk| talk.when(today, &zone).contains(':');
        let (now, earlier): (Vec<_>, Vec<_>) = self.loaded.talks.iter().partition(is_today);
        let groups = [("Vandaag", now), ("Eerder", earlier)];
        let groups = groups.into_iter().filter(|(_, talks)| !talks.is_empty());
        let groups = groups.map(|(name, talks)| {
            let talks = talks.into_iter();
            let talks = talks.map(|talk| self.talk_line(talk, talk.when(today, &zone), cx));
            let name = muted(name)
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD);
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(name.mb(px(4.)))
                .children(talks)
        });
        div()
            .id("talks")
            .w(px(TALKS))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .pt(px(SIDE))
            .pb(px(20.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(
                button("+ Nieuw gesprek", Emphasis::Plain)
                    .flex_none()
                    .on_click(cx.listener(|this, _, _, cx| this.open_talk(None, cx))),
            )
            .children(groups)
    }

    fn talk_line(&self, talk: &AskingTalk, when: String, cx: &Context<Self>) -> Stateful<Div> {
        let id = talk.id;
        let is_open = self.talk == Some(id);
        let (selector, delete) = (
            format!("gesprek {}", talk.title),
            format!("verwijder {}", talk.title),
        );
        let remove = div()
            .id("delete")
            .debug_selector(|| delete)
            .px(px(6.))
            .rounded(px(6.))
            .text_color(theme::text_muted())
            .hover(|style| style.bg(theme::border()))
            .child("×")
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                if this.talk != Some(id) {
                    this.open_talk(Some(id), cx);
                }
                this.deleting = true;
                cx.notify();
            }));
        let title = div()
            .flex_1()
            .min_w_0()
            .text_size(px(14.))
            .when(is_open, |title| title.font_weight(FontWeight::SEMIBOLD))
            .child(talk.title.clone())
            .child(
                muted(when)
                    .text_size(px(12.))
                    .font_weight(FontWeight::NORMAL),
            );
        div()
            .id(("talk", usize::try_from(id).unwrap_or_default()))
            .debug_selector(|| selector)
            .group(LINE)
            .flex_none()
            .px(px(10.))
            .py(px(8.))
            .flex()
            .items_start()
            .gap(px(4.))
            .rounded(px(8.))
            .cursor_pointer()
            .when(is_open, |line| line.bg(theme::card()))
            .hover(|style| style.bg(theme::card()))
            .child(title)
            .child(shown_with_line(div().child(remove)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.talk != Some(id) {
                    this.open_talk(Some(id), cx);
                }
            }))
    }

    fn start(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let title = div()
            .text_size(px(22.))
            .font_weight(FontWeight::SEMIBOLD)
            .child("Wat wil je terugvinden?");
        let about = "Je kunt vragen stellen over evaluaties, feedback, notities en \
                     bewijsstukken. Er wordt alleen gelezen.";
        let examples = EXAMPLES.map(|example| {
            card()
                .id(example)
                .debug_selector(|| example.into())
                .px(px(16.))
                .py(px(12.))
                .cursor_pointer()
                .hover(|style| style.bg(theme::chosen()))
                .child(example)
                .on_click(cx.listener(move |this, _, _, cx| this.ask_this(example, cx)))
                .into_any_element()
        });
        let head = [title.into_any_element(), muted(about).into_any_element()];
        head.into_iter().chain(examples).collect()
    }

    fn deletes(&self, cx: &Context<Self>) -> Option<Div> {
        let talk = self
            .loaded
            .talks
            .iter()
            .find(|talk| Some(talk.id) == self.talk);
        let talk = talk.filter(|_| self.deleting)?;
        let cancel =
            button("Annuleren", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
                this.deleting = false;
                cx.notify();
            }));
        let delete = button("Verwijderen", Emphasis::Caution)
            .on_click(cx.listener(|this, _, _, cx| this.delete(cx)));
        Some(confirmation(
            format!("Gesprek \"{}\" verwijderen?", talk.title),
            "Dit kan niet ongedaan worden gemaakt. De evaluaties, feedback en notities zelf \
             blijven staan."
                .into(),
            cancel,
            delete,
        ))
    }

    /// Everything of a question, as parts below each other so that the page can go to one of them.
    /// `places` gets the place of each card.
    fn question(
        &self,
        shown: &Shown,
        live: Option<&Asking>,
        places: &mut HashMap<(i64, usize), usize>,
        parts: &mut Vec<AnyElement>,
        cx: &Context<Self>,
    ) {
        let question = &shown.question;
        let id = question.id;
        let said = div()
            .max_w(gpui::relative(0.8))
            .px(px(16.))
            .py(px(12.))
            .rounded(px(12.))
            .bg(theme::chosen())
            .child(question.question.clone());
        let said = div().w_full().flex().justify_end().child(said);
        parts.push(said.debug_selector(|| "vraag".into()).into_any_element());
        let steps = question.steps.iter().map(step);
        if !question.steps.is_empty() {
            let steps = div().flex().flex_col().gap(px(4.)).children(steps);
            parts.push(steps.into_any_element());
        }
        match live {
            Some(Asking {
                confirm: Some(texts),
                best_first,
                pace,
                ..
            }) => parts.push(warning(*texts, *best_first, *pace, cx).into_any_element()),
            Some(live) => parts.push(self.busy(live, cx).into_any_element()),
            None if question.state == QuestionState::Failed => {
                let problem = question.problem.clone();
                parts.push(problem_line(problem.into()).into_any_element());
            }
            None if !question.problem.is_empty() => {
                let ended = muted(question.problem.clone());
                let ended = ended.debug_selector(|| "gestopt".into());
                parts.push(ended.into_any_element());
            }
            None => {}
        }
        if !shown.answer.is_empty() {
            let page = cx.entity().downgrade();
            let goes_to = move |place: i64, _: &mut Window, cx: &mut App| {
                let _ = page.update(cx, |this, cx| this.go_to_card(id, place, cx));
            };
            let name = SharedString::from(format!("antwoord {id}"));
            let answer = rich_text_with_evidence(name, &shown.answer, Rc::new(goes_to));
            let answer = answer
                .text_size(px(15.))
                .debug_selector(|| "antwoord".into());
            parts.push(answer.into_any_element());
        }

        let is_open = |part: &str| self.opened.contains(&(id, part.to_string()));
        let mut add = |cards: &[domain::Card], parts: &mut Vec<AnyElement>| {
            for shown in cards {
                places.insert((id, shown.place), parts.len());
                let card = question_card(id, shown, is_open(&shown.number), cx);
                parts.push(card.into_any_element());
            }
        };
        let count = |title: String, count: usize, more: &str| {
            let about = muted(format!("· {count}{more}")).text_size(px(16.));
            let line = div().flex().flex_wrap().gap(px(5.)).pt(px(8.));
            line.child(subheading(title))
                .child(about)
                .into_any_element()
        };
        if !shown.sure.is_empty() {
            let title = format!("Past bij \"{}\"", question.criterion().unwrap_or_default());
            let more = if live.is_some() { " tot nu toe" } else { "" };
            parts.push(count(title, shown.sure.len(), more));
            add(&shown.sure, parts);
        }
        if !shown.named.is_empty() {
            if !shown.sure.is_empty() {
                parts.push(count("Ook genoemd".into(), shown.named.len(), ""));
            }
            add(&shown.named, parts);
        }
        if !shown.unsure.is_empty() {
            let unsure = is_open(UNSURE);
            let title = format!("Mogelijk · {}, kijk zelf even", shown.unsure.len());
            let head = fold(title, unsure)
                .id(SharedString::from(format!("mogelijk {id}")))
                .debug_selector(|| "mogelijk".into())
                .pt(px(8.))
                .on_click(cx.listener(move |this, _, _, cx| this.fold(id, UNSURE, cx)));
            parts.push(head.into_any_element());
            if unsure {
                add(&shown.unsure, parts);
            }
        }
        for (place, proposal) in question.proposals.iter().enumerate() {
            let card = proposal_card(id, place, proposal, live.is_some(), cx);
            parts.push(card.into_any_element());
        }
        let scope = question.scope();
        if !scope.is_empty() {
            let scope = muted(scope.join(" ")).text_size(px(13.));
            let scope = scope.debug_selector(|| "bereik".into());
            parts.push(scope.into_any_element());
        }
    }

    /// The user wants what the AI proposes (spec 089, F5).
    fn accept(&mut self, question: i64, place: usize, cx: &mut Context<Self>) {
        let store = &self.parts.store;
        let accepted = store.accept_proposal(question, place, &LEF, Timestamp::now());
        self.problem = accepted
            .err()
            .map(|error| format!("Het voorstel is niet bewaard: {error}").into());
        self.reload(cx);
    }

    fn go_to_card(&mut self, question: i64, place: i64, cx: &mut Context<Self>) {
        let Ok(place) = usize::try_from(place) else {
            return;
        };
        let mut questions = self.loaded.questions.iter();
        let shown = questions.find(|shown| shown.question.id == question);
        if shown.is_some_and(|shown| shown.unsure.iter().any(|card| card.place == place)) {
            self.opened.insert((question, UNSURE.into()));
        }
        self.jump = Some(Jump::Card(question, place));
        cx.notify();
    }

    fn busy(&self, live: &Asking, cx: &Context<Self>) -> Div {
        let (read, total) = (live.read, live.total);
        let busy = if total > 0 {
            format!("{}: {read} van {total}", live.busy)
        } else {
            format!("{}…", live.busy)
        };
        let stop = button("Stoppen", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, _| this.parts.asker.stop()));
        let head = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(div().flex_1().min_w_0().child(busy))
            .child(stop);
        let text = self.parts.store.shown(&live.text);
        let skipped = text.chars().count().saturating_sub(SHOWN);
        let text: String = text.chars().skip(skipped).collect();
        card()
            .debug_selector(|| "bezig".into())
            .px(px(16.))
            .py(px(12.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(head)
            .when(total > 0, |shown| {
                let percent = u8::try_from(read * 100 / total).unwrap_or(100);
                let left = estimate(total.saturating_sub(read) as f64 * live.pace);
                let left =
                    format!("Nog {left}. Je kunt naar een andere pagina gaan; dit loopt door.");
                shown
                    .child(progress_bar(percent))
                    .child(muted(left).text_size(px(13.)))
            })
            .when(!text.trim().is_empty(), |shown| shown.child(muted(text)))
    }

    /// F1: says what is missing, while the conversations can be read.
    fn model_line(&self, cx: &Context<Self>) -> Div {
        let (text, is_ready) = match &self.ready {
            None => ("Lokaal model. Er gaat niets van je laptop af.".into(), true),
            Some(Readiness {
                problem: Some(problem),
                ..
            }) => {
                let text = format!("{problem} Eerdere gesprekken kun je gewoon lezen.");
                (text, false)
            }
            Some(ready) if !ready.has_model() => {
                let text = format!("Het model {} staat nog niet op deze laptop.", ready.model);
                (text, false)
            }
            Some(ready) => {
                let text = format!(
                    "Lokaal model · {}. Er gaat niets van je laptop af. Een AI kan iets missen; \
                     citaten en feedback komen letterlijk uit het dashboard.",
                    ready.model
                );
                (text, true)
            }
        };
        let setup = (!is_ready).then(|| {
            text_link("AI-overzicht instellen")
                .underline()
                .on_click(cx.listener(|_, _, _, cx| cx.emit(FromQuestions::Setup)))
        });
        div()
            .flex()
            .flex_wrap()
            .gap_x(px(8.))
            .child(muted(text).max_w_full().text_size(px(13.)))
            .children(setup)
    }

    /// F16: whether it can search on meaning, with the place to change that.
    fn index_line(&self, cx: &Context<Self>) -> Option<Div> {
        let is_ready = self.ready.as_ref().is_some_and(|ready| ready.has_model());
        if !is_ready {
            return None;
        }
        let state = self.parts.index.indexer.state();
        let text = if state.is_running {
            indexing_text(&state)
        } else {
            match self.parts.index.updated() {
                Some(at) => format!("Zoeken op betekenis: bijgewerkt op {at}."),
                None => {
                    "Zoeken op betekenis staat nog niet klaar; zoeken op woorden werkt wel.".into()
                }
            }
        };
        let link = text_link("Instellen")
            .underline()
            .on_click(cx.listener(|_, _, _, cx| cx.emit(FromQuestions::Index)));
        let line = div().flex().gap(px(8.));
        Some(
            line.child(muted(text).text_size(px(13.)))
                .child(link.text_size(px(13.))),
        )
    }

    fn composer(&self, is_busy: bool, cx: &Context<Self>) -> Div {
        // Asking while another question runs says what to do.
        let emphasis = if is_busy {
            Emphasis::Plain
        } else {
            Emphasis::Primary
        };
        let send = button("Vraag", emphasis).on_click(cx.listener(|this, _, _, cx| this.ask(cx)));
        let field = div()
            .debug_selector(|| "vraagveld".into())
            .flex_1()
            .min_w_0()
            .child(self.field.clone());
        div()
            .flex_none()
            .pt(px(12.))
            .pb(px(20.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(self.problem.clone().map(problem_line))
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(10.))
                    .child(field)
                    .child(send),
            )
            .child(self.model_line(cx))
            .children(self.index_line(cx))
    }
}

/// The name of the fold-out with the doubtful ones.
const UNSURE: &str = "mogelijk";

/// "✓ Evaluaties gezocht: **RE, beoordeeld door jou** · 48 gevonden"
fn step(step: &domain::SearchStep) -> Div {
    let text = step.text();
    let selector = format!("{}: {} · {}", text.what, text.how, text.count);
    let mark = if step.has_failed { "–" } else { "✓" };
    let colon = if text.how.is_empty() { "" } else { ":" };
    let how = div()
        .text_color(theme::text())
        .font_weight(FontWeight::SEMIBOLD);
    div()
        .debug_selector(|| selector)
        .flex()
        .gap(px(10.))
        .text_size(px(14.))
        .text_color(theme::text_muted())
        .child(div().text_color(theme::dot_green()).child(mark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .gap_x(px(5.))
                .child(format!("{}{colon}", text.what))
                .when(!text.how.is_empty(), |line| line.child(how.child(text.how)))
                .when(!text.count.is_empty(), |line| {
                    line.child(format!("· {}", text.count))
                }),
        )
}

/// F7: before many texts are read.
fn warning(texts: usize, best_first: bool, pace: f64, cx: &Context<QuestionsPage>) -> Div {
    let time = |texts: usize| estimate(texts as f64 * pace);
    let about = format!(
        "Het model leest {texts} zelfevaluaties één voor één. Dat duurt op deze laptop naar \
         schatting {}. Je kunt intussen doorwerken; resultaten verschijnen meteen.",
        time(texts)
    );
    let choose = |only_best| {
        cx.listener(
            move |this: &mut QuestionsPage, _: &gpui::ClickEvent, _, _| {
                this.parts.asker.choose(only_best);
            },
        )
    };
    let all = button(format!("Alle {texts} lezen"), Emphasis::Primary);
    let which = if best_first {
        "beste kandidaten"
    } else {
        "nieuwste"
    };
    let best = format!("Alleen de {MANY_TEXTS} {which} ({})", time(MANY_TEXTS));
    let best = button(best, Emphasis::Plain).debug_selector(|| "minder lezen".into());
    let cancel = button("Annuleren", Emphasis::Plain);
    let buttons = div()
        .flex()
        .flex_wrap()
        .gap(px(8.))
        .child(all.on_click(choose(false)))
        .child(best.on_click(choose(true)))
        .child(cancel.on_click(cx.listener(|this, _, _, _| this.parts.asker.stop())));
    card()
        .debug_selector(|| "waarschuwing".into())
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(subheading("Dit kost echt tijd."))
        .child(div().text_size(px(14.)).child(about))
        .child(buttons)
}

impl Render for QuestionsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let running = self.parts.asker.state().filter(|state| state.is_running);
        let mut places = HashMap::new();
        let mut last = None;
        let mut parts: Vec<AnyElement> = Vec::new();
        parts.extend(self.deletes(cx).map(IntoElement::into_any_element));
        if self.talk.is_none() {
            parts.extend(self.start(cx));
        }
        for shown in &self.loaded.questions {
            last = Some(parts.len());
            let live = running.as_ref();
            let live = live.filter(|live| live.question == shown.question.id);
            self.question(shown, live, &mut places, &mut parts, cx);
        }
        let goal = match self.jump.take() {
            Some(Jump::LastQuestion) => last,
            Some(Jump::Card(question, place)) => places.get(&(question, place)).copied(),
            None => None,
        };
        if let Some(goal) = goal {
            self.scroll.scroll_to_top_of_item(goal);
        }
        let chat = div()
            .id("chat")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .pt(px(SIDE))
            .pb(px(12.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(
                parts
                    .into_iter()
                    .map(|part| div().flex_none().w_full().child(part)),
            );
        let chat = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(chat)
            .child(self.composer(running.is_some(), cx));
        div().size_full().px(px(SIDE)).child(
            div()
                .h_full()
                .w_full()
                .max_w(px(READING_WIDTH))
                .flex()
                .gap(px(GAP))
                .child(self.talks(cx))
                .child(chat),
        )
    }
}
