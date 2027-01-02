//! The AI overview on the page of an evaluation: asking for it, reading it, and asking on about it
//! (specs 040, 064, 067, 070 and 075).

use std::time::{Duration, Instant};

use domain::{
    AiProgress, AiRequest, LEF, SavedOverview, SavedText, SentCounts, Skill, StoreError, TextBlock,
    duration, markdown, model_label, restore_names,
};
use gpui::prelude::*;
use gpui::{Context, Div, Entity, EventEmitter, FontWeight, SharedString, Task, Window, div, px};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use ollama_agent::{AiState, MOST_IMAGES, Readiness, has_model};
use ui::{Emphasis, Select, TextField, button, rich_text, theme};

use crate::ai_parts::{AiParts, OpenAiSetup, check_line, fold, progress_bar};
use crate::evaluation_parts::skill_code;
use crate::parts::{counted, heading, muted, problem_line, subheading};
use crate::student_table::current_period;

const LOCAL: &str = "Lokaal model (Ollama)";

/// With the names back in it, and the formatting read.
struct ShownOverview {
    about: String,
    service: &'static str,
    model: String,
    can_ask: bool,
    skills: Vec<ShownSkill>,
    turns: Vec<ShownTurn>,
    counts: SentCounts,
}

struct ShownSkill {
    code: String,
    name: String,
    /// Behind the name, from before spec 067.
    levels: Option<String>,
    /// Each with a label above it, or an empty one.
    texts: Vec<(&'static str, Vec<TextBlock>)>,
}

struct ShownTurn {
    date: String,
    question: Vec<TextBlock>,
    about: String,
    answer: Vec<TextBlock>,
}

impl ShownOverview {
    fn new(overview: SavedOverview) -> Self {
        let real = |text: &str| restore_names(text, &overview.names);
        let read = |text: &str| markdown(&real(text));
        let took = |seconds: Option<i64>| {
            let seconds = u64::try_from(seconds?).ok()?;
            Some(duration(seconds))
        };
        let skills = overview.skills.iter().map(|skill| {
            let (levels, texts) = match &skill.text {
                SavedText::Overview(text) => (None, vec![("", read(text))]),
                SavedText::Advice {
                    level,
                    reasoning,
                    missing,
                    difference,
                    own_level,
                } => {
                    let own = own_level.as_ref();
                    let own = own.map(|own| format!("jij: niveau {own} · "));
                    let levels = format!("{}advies: niveau {level}", own.unwrap_or_default());
                    let texts = [
                        ("", reasoning),
                        ("Vergeleken met jouw oordeel:", difference),
                        ("Nog te laten zien:", missing),
                    ];
                    let texts = texts.into_iter().filter(|(_, text)| !text.is_empty());
                    let texts = texts.map(|(label, text)| (label, read(text)));
                    (Some(levels), texts.collect())
                }
            };
            ShownSkill {
                code: skill.code.clone(),
                name: skill.name.clone(),
                levels,
                texts,
            }
        });
        let service = if overview.service == "lokaal" {
            LOCAL
        } else {
            "Claude (Anthropic, via internet)"
        };
        let turns = overview.turns.iter().map(|turn| {
            let took = took(turn.seconds).map(|took| format!(" · in {took}"));
            ShownTurn {
                date: turn.date.clone(),
                question: markdown(&turn.question),
                about: took.unwrap_or_default(),
                answer: read(&turn.answer),
            }
        });
        let made = overview.created_at.parse::<Timestamp>().map(|made| {
            let made = TimeZone::system().to_datetime(made);
            made.strftime("%-d-%-m-%Y %H:%M").to_string()
        });
        let made = made.unwrap_or_else(|_| overview.created_at.clone());
        let took = took(overview.seconds);
        let took = took.map(|took| format!(" · het model deed er {took} over"));
        let mut counts = overview.counts.clone();
        for name in &mut counts.names_only {
            *name = real(name);
        }
        Self {
            about: format!(
                "{service} · {} · {made}{}",
                overview.model,
                took.unwrap_or_default()
            ),
            service,
            can_ask: overview.service == "lokaal" && overview.prompt.is_some(),
            skills: skills.collect(),
            turns: turns.collect(),
            counts,
            model: overview.model,
        }
    }
}

type Loaded = Result<(Option<ShownOverview>, Option<SentCounts>), StoreError>;

pub struct AiCard {
    parts: AiParts,
    request: i64,
    is_loaded: bool,
    overview: Option<ShownOverview>,
    /// What goes along when the user asks now.
    counts: Option<SentCounts>,
    /// None while Ollama is asked.
    ready: Option<Readiness>,
    /// The model that the user chose here.
    model: Option<String>,
    shows_sent: bool,
    question: Entity<TextField>,
    /// The user asked something, and the answer has not been read yet.
    is_waiting: bool,
    /// While the AI is busy: the durations go on.
    ticking: Option<Task<()>>,
    problem: Option<SharedString>,
}

impl EventEmitter<OpenAiSetup> for AiCard {}

impl AiCard {
    pub fn new(parts: AiParts, request: i64, cx: &mut Context<Self>) -> Self {
        let hint = "Bijvoorbeeld: Welke feedback kreeg de student op de planning bij PL?";
        let mut card = Self {
            parts,
            request,
            is_loaded: false,
            overview: None,
            counts: None,
            ready: None,
            model: None,
            shows_sent: false,
            question: cx.new(|cx| TextField::new(hint, cx).rows(3)),
            is_waiting: false,
            ticking: None,
            problem: None,
        };
        card.reload(cx);
        card.changed(cx);
        card
    }

    /// When the tab opens: Ollama may have been started or stopped.
    pub fn check(&mut self, cx: &mut Context<Self>) {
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

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (store, request) = (self.parts.store.clone(), self.request);
        let loading = cx.background_spawn(async move {
            let overview = store.overview(request)?.map(ShownOverview::new);
            let period = current_period(&*store);
            let counts = store.ai_request(request)?.and_then(|found: AiRequest| {
                let reading = found.reading(&LEF, period, &TimeZone::system())?;
                Some(reading.counts())
            });
            Ok((overview, counts))
        });
        cx.spawn(async move |this, cx| {
            let loaded: Loaded = loading.await;
            let _ = this.update(cx, |this, cx| {
                match loaded {
                    Ok((overview, counts)) => {
                        this.problem = None;
                        this.overview = overview;
                        this.counts = counts;
                    }
                    Err(error) => {
                        let problem = format!("Het overzicht kon niet worden gelezen: {error}");
                        this.problem = Some(problem.into());
                    }
                }
                this.is_loaded = true;
                cx.notify();
            });
        })
        .detach();
    }

    fn state(&self) -> Option<AiState> {
        self.parts.agent.state(self.request)
    }

    /// The agent did something, maybe for this request.
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        let state = self.state();
        let is_working = matches!(state, Some(AiState::Working { .. }));
        if is_working && self.ticking.is_none() {
            self.is_waiting = true;
            self.ticking = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }));
        } else if !is_working && std::mem::take(&mut self.is_waiting) {
            self.ticking = None;
            // Without a problem the answer is stored, so the question is not needed any more.
            if state.is_none() {
                self.question.update(cx, TextField::clear);
            }
            self.reload(cx);
        }
        cx.notify();
    }

    /// The model of the last overview, or else the default one. None when Ollama has no models.
    fn chosen_model(&self, ready: &Readiness) -> Option<String> {
        let last = self.overview.as_ref().map(|overview| &overview.model);
        let wanted = [self.model.as_ref(), last, Some(&ready.model)];
        let mut wanted = wanted.into_iter().flatten();
        let there = wanted.find(|model| has_model(&ready.models, model));
        there
            .or(ready.models.first().map(|model| &model.name))
            .cloned()
    }

    fn start(&mut self, model: &str, cx: &mut Context<Self>) {
        self.is_waiting = self.parts.agent.start(self.request, Some(model));
        self.changed(cx);
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        let question = self.parts.names.real(self.question.read(cx).text());
        self.is_waiting = self.parts.agent.ask(self.request, &question);
        self.changed(cx);
    }

    /// Spec 040, F2 and F39.
    fn sent(&self, now: &SentCounts, cx: &Context<Self>) -> Div {
        let title = "Wat gaat er naar het model?";
        let head = fold(title, self.shows_sent).on_click(cx.listener(|this, _, _, cx| {
            this.shows_sent = !this.shows_sent;
            cx.notify();
        }));
        let shown = div().flex().flex_col().gap(px(8.)).child(head);
        if !self.shows_sent {
            return shown;
        }
        let skills = counted(now.skills, "vaardigheid", "vaardigheden");
        let evidence = counted(now.evidence, "bewijsstuk", "bewijsstukken");
        let files = match now.files {
            0 => String::new(),
            files => format!(", waarvan {files} met bestanden"),
        };
        let earlier = counted(now.earlier, "eerdere evaluatie", "eerdere evaluaties");
        let feedback = counted(now.feedback, "feedbackbericht", "feedbackberichten");
        let remarks = match now.remarks {
            0 => String::new(),
            remarks => format!(" en {}", counted(remarks, "opmerking", "opmerkingen")),
        };
        let lines = [
            format!(
                "De toelichting en de zelfevaluatie van {skills}, met het niveau dat de student \
                 vraagt."
            ),
            "De LEF-teksten van die vaardigheden: de algemene omschrijving en alle niveaus.".into(),
            format!(
                "{evidence} die de student met @ noemt{files}. Van elk bewijsstuk gaan de tekst \
                 en alle bestanden eronder mee: Word, PowerPoint, Excel en pdf als tekst, \
                 afbeeldingen als afbeelding (samen hoogstens {MOST_IMAGES}, als het model \
                 afbeeldingen kan lezen), andere bestanden zoals video alleen met hun naam."
            ),
            format!(
                "{earlier} van dezelfde vaardigheden in dit semester, elk met de zelfevaluatie, \
                 de bewijsstukken die de student toen noemde en de beoordeling. Bewijsstukken die \
                 al eerder werden genoemd, krijgen een markering."
            ),
            format!("{feedback}{remarks} bij die bewijsstukken."),
        ];
        let lines = lines.map(|line| {
            let line = div().flex_1().min_w_0().child(line);
            div().flex().gap(px(8.)).child("•").child(line)
        });
        let names = "Namen worden vervangen door \"Student\", \"Coach 1\", \"Medestudent 1\" \
                     enzovoort; in afbeeldingen kan dat niet. Alles blijft op deze laptop.";
        let last = self.overview.iter();
        let last = last
            .flat_map(|overview| left_out(&overview.counts))
            .map(muted);
        shown
            .text_size(px(14.))
            .children(lines)
            .child(muted(names))
            .children(last)
    }

    /// The choice of a model and the button, or why that cannot be.
    fn asking(&self, is_busy: bool, cx: &mut Context<Self>) -> Div {
        let shown = div().flex().flex_col().items_start().gap(px(8.));
        let Some(ready) = &self.ready else {
            return shown.child(muted("Ollama controleren…"));
        };
        let Some(model) = self.chosen_model(ready) else {
            let why = if ready.version.is_none() {
                "Ollama is niet gevonden op deze laptop".into()
            } else {
                format!("het model {} staat nog niet in Ollama", ready.model)
            };
            let text = format!("Er is nog geen AI ingesteld ({why}).");
            let setup = button("AI-overzicht instellen", Emphasis::Plain)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenAiSetup)));
            return shown
                .child(check_line(false, text).debug_selector(|| "geen AI".into()))
                .child(setup);
        };
        let mut names: Vec<String> = ready.models.iter().map(|one| one.name.clone()).collect();
        names.sort_by_key(|name| (*name != ready.model, name.clone()));
        let labels = names
            .iter()
            .map(|name| SharedString::from(model_label(name)));
        let labels: Vec<SharedString> = labels.collect();
        let place = names.iter().position(|name| *name == model);
        let card = cx.entity();
        let select = Select::new("AI", labels, place.unwrap_or_default(), {
            move |place, _, cx| {
                card.update(cx, |card, cx| {
                    card.model = Some(names[place].clone());
                    cx.notify();
                });
            }
        });
        let (label, emphasis) = if self.overview.is_some() {
            ("Opnieuw vragen", Emphasis::Plain)
        } else {
            ("Overzicht vragen", Emphasis::Primary)
        };
        let ask = button(label, emphasis).map(|ask| {
            if is_busy {
                return ask.opacity(0.5);
            }
            ask.on_click(cx.listener(move |this, _, _, cx| this.start(&model, cx)))
        });
        let has_turns = self
            .overview
            .as_ref()
            .is_some_and(|one| !one.turns.is_empty());
        shown
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.))
                    .child("Model")
                    .child(select)
                    .child(ask),
            )
            .when(has_turns, |shown| {
                shown.child(muted("Een nieuw overzicht wist het gesprek hieronder."))
            })
    }

    fn progress(&self, progress: &AiProgress, is_stopping: bool, cx: &Context<Self>) -> Div {
        let percent = progress.percent;
        let detail = if is_stopping {
            "Stoppen…"
        } else {
            &progress.detail
        };
        let stop = button("Stoppen", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
            this.parts.agent.stop(this.request);
            cx.notify();
        }));
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .debug_selector(|| progress.label.into())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(progress.label),
            )
            .child(muted(format!("· totaal {}", progress.total)))
            .child(div().flex_1())
            .child(stop);
        let preview = (!progress.preview.is_empty()).then(|| {
            div()
                .p(px(12.))
                .rounded(px(8.))
                .bg(theme::page())
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(muted("Wat het model nu schrijft:").text_size(px(12.)))
                .child(div().text_size(px(13.)).child(progress.preview.clone()))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(head)
            .child(progress_bar(percent))
            .child(muted(format!(
                "{detail} (ongeveer {percent}%; een schatting)"
            )))
            .children(preview)
    }

    fn questions(
        &self,
        overview: &ShownOverview,
        state: Option<&AiState>,
        cx: &Context<Self>,
    ) -> Div {
        let bubble = |author: &str, about: String| {
            let author = div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(author.to_string());
            div()
                .p(px(12.))
                .rounded(px(8.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().flex().gap(px(4.)).child(author).child(muted(about)))
        };
        let asked = |place: usize, date: &str, question: &[TextBlock]| {
            let about = if date.is_empty() {
                String::new()
            } else {
                format!("· {date}")
            };
            let shown = bubble("Jij", about).ml(px(40.)).bg(theme::chosen());
            shown.child(rich_text(("question", place), question))
        };
        let turns = overview.turns.iter().enumerate().flat_map(|(place, turn)| {
            let answer = bubble(overview.service, turn.about.clone()).bg(theme::page());
            [
                asked(place, &turn.date, &turn.question),
                answer.child(rich_text(("answer", place), &turn.answer)),
            ]
        });
        let shown = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(subheading("Vragen over dit overzicht"))
            .children(turns);
        let is_busy = match state {
            Some(AiState::Working {
                work,
                question: Some(question),
                is_stopping,
                ..
            }) => {
                let place = overview.turns.len();
                let progress = work.progress(Instant::now());
                return shown
                    .child(asked(place, "", &markdown(question)))
                    .child(self.progress(&progress, *is_stopping, cx));
            }
            Some(AiState::Working { .. }) => true,
            Some(AiState::Ended { .. }) | None => false,
        };
        let problem = match state {
            Some(AiState::Ended {
                problem,
                is_question: true,
            }) => Some(problem_line(problem.clone().into())),
            _ => None,
        };
        let shown = shown.children(problem);
        if !overview.can_ask {
            let first = "Vraag eerst opnieuw een overzicht om vervolgvragen te kunnen stellen.";
            return shown.child(muted(first));
        }
        let ask = button("Vraag stellen", Emphasis::Primary).map(|ask| {
            if is_busy {
                return ask.opacity(0.5);
            }
            ask.on_click(cx.listener(|this, _, _, cx| this.ask(cx)))
        });
        shown
            .child(muted(format!(
                "Stel een vervolgvraag aan {}",
                overview.model
            )))
            .child(self.question.clone())
            .child(div().flex().child(ask))
    }
}

/// What did not go along with the last overview.
fn left_out(counts: &SentCounts) -> Vec<String> {
    let mut lines = Vec::new();
    let names_only = counts.names_only.len() + counts.cut;
    if names_only > 0 {
        let names = match counts.names_only.join(", ") {
            names if names.is_empty() => names,
            names => format!(": {names}"),
        };
        let evidence = counted(names_only, "bewijsstuk", "bewijsstukken");
        let verb = if names_only == 1 { "ging" } else { "gingen" };
        lines.push(format!(
            "Bij het vorige overzicht {verb} {evidence} mee met alleen de naam{names}."
        ));
    }
    let mut parts = Vec::new();
    if counts.images_dropped > 0 {
        let images = counted(counts.images_dropped, "afbeelding", "afbeeldingen");
        parts.push(format!("{images} niet mee"));
    }
    if counts.shortened > 0 {
        let texts = counts.shortened;
        parts.push(format!(
            "{texts} eerdere evaluatie(s) of feedbackbericht(en) mee zonder tekst (de oudste)"
        ));
    }
    if !parts.is_empty() {
        lines.push(format!(
            "Om in het geheugen van het model te passen, gingen {}.",
            parts.join(", en ")
        ));
    }
    lines
}

fn skill_text(place: usize, shown: &ShownSkill) -> Div {
    let known = LEF.iter().find(|skill| skill.code == shown.code);
    let about = shown.levels.clone().or_else(|| {
        let assessor = known.map(|skill: &Skill| skill.category.assessor());
        assessor.map(|assessor| format!("· {assessor}"))
    });
    let name = div()
        .font_weight(FontWeight::SEMIBOLD)
        .child(shown.name.clone());
    let head = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .children(known.map(|skill| skill_code(place, skill)))
        .child(name)
        .children(about.map(muted));
    let texts = shown.texts.iter().enumerate().map(|(part, (label, text))| {
        let label = (!label.is_empty()).then(|| {
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(*label)
        });
        div()
            .children(label)
            .child(rich_text(("text", place * 10 + part), text))
    });
    let selector = format!("overzicht {}", shown.code);
    div()
        .debug_selector(|| selector)
        .pl(px(14.))
        .border_l_3()
        .border_color(known.map_or(theme::border(), |skill| theme::category(skill.category)))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(head)
        .children(texts)
}

impl Render for AiCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(heading("Overzicht (AI)"))
            .children(self.problem.clone().map(problem_line));
        if !self.is_loaded {
            return shown.child(muted("AI-overzicht laden…"));
        }
        let state = self.state();
        let about = self
            .overview
            .as_ref()
            .map(|overview| muted(overview.about.clone()));
        let note = "Dit overzicht is gemaakt door een AI-model. Het kan kloppen of niet kloppen; \
                    lees bij twijfel het werk van de student zelf.";
        let sent = self.counts.as_ref().map(|counts| self.sent(counts, cx));
        let shown = shown.children(about).child(muted(note)).children(sent);
        let shown = match &state {
            Some(AiState::Working {
                work,
                model,
                question: None,
                is_stopping,
            }) => {
                let busy = format!(
                    "Overzicht wordt gemaakt met {LOCAL} · {model}. Dit kan een paar minuten \
                     duren; je kunt intussen verder in het dashboard en het overzicht verschijnt \
                     hier vanzelf."
                );
                let progress = work.progress(Instant::now());
                shown
                    .child(muted(busy))
                    .child(self.progress(&progress, *is_stopping, cx))
            }
            Some(AiState::Ended {
                problem,
                is_question: false,
            }) => shown
                .child(problem_line(problem.clone().into()))
                .child(self.asking(false, cx)),
            Some(AiState::Working { .. }) => shown.child(self.asking(true, cx)),
            Some(AiState::Ended { .. }) | None => shown.child(self.asking(false, cx)),
        };
        let Some(overview) = &self.overview else {
            return shown;
        };
        let skills = overview.skills.iter().enumerate();
        shown
            .children(skills.map(|(place, skill)| skill_text(place, skill)))
            .child(div().h(px(1.)).bg(theme::border()))
            .child(self.questions(overview, state.as_ref(), cx))
    }
}
