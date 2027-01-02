//! "AI-overzicht instellen": step by step to a model on this laptop, and the instruction to the
//! AI (spec 040, F11, F12, F18 and F19; spec 067, F13; spec 042).

use domain::{
    LEF, PREVIOUS_INSTRUCTION, RECOMMENDED_MODEL, StoreError, TESTED_MODELS, additions,
    instruction, reset_instruction, save_addition, save_instruction, standard_instruction,
};
use gpui::prelude::*;
use gpui::{
    ClipboardItem, Context, Div, Entity, EventEmitter, FontWeight, SharedString, Stateful, Task,
    Window, div, px,
};
use ollama_agent::{Readiness, memory_gb, system_name};
use ui::{Emphasis, TextField, button, fold_arrow, theme};

use crate::ai_parts::{AiLog, AiParts, check_line, download_progress, fold};
use crate::ai_settings::default_model_select;
use crate::evaluation_parts::skill_code;
use crate::parts::{card, heading, labelled, muted, problem_line, subheading};

const OLLAMA_DOWNLOAD: &str = "https://ollama.com/download";
/// What the recommended model needs.
const NEEDED_MEMORY_GB: f64 = 16.;
/// A trial question that took longer promises long waits.
const SLOW_SECONDS: u64 = 120;

const MAC: [&str; 3] = [
    "Ga naar ollama.com/download en kies Download for macOS.",
    "Open het gedownloade bestand en sleep Ollama naar de map Programma's. Mag dat niet op je \
     laptop, open Ollama dan gewoon vanuit Downloads.",
    "Start Ollama. Je ziet een lamaatje in de menubalk bovenaan. Als Ollama een venster opent, \
     mag je dat sluiten: het programma blijft op de achtergrond draaien.",
];
const WINDOWS: [&str; 3] = [
    "Ga naar ollama.com/download en kies Download for Windows.",
    "Open OllamaSetup.exe en klik op Install. Er zijn geen beheerdersrechten nodig.",
    "Ollama start vanzelf. Je ziet een lamaatje rechtsonder bij de klok (soms achter het pijltje \
     ^). Start je de laptop opnieuw, dan start Ollama ook weer.",
];

/// Goes to the list of evaluations.
pub struct OpenEvaluations;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Laptop,
    Ollama,
    Model,
    Trial,
}

impl Step {
    const ALL: [Self; 4] = [Self::Laptop, Self::Ollama, Self::Model, Self::Trial];

    fn title(self) -> &'static str {
        match self {
            Self::Laptop => "Je laptop",
            Self::Ollama => "Ollama installeren en starten",
            Self::Model => "Model downloaden",
            Self::Trial => "Proefvraag",
        }
    }
}

/// What the checks found.
struct Checked {
    ready: Readiness,
    /// None when it could not be read.
    memory: Option<f64>,
    /// The seconds of the trial question to the default model.
    trial: Option<u64>,
}

impl Checked {
    fn is_done(&self, step: Step) -> bool {
        match step {
            Step::Laptop => self.memory.is_some(),
            Step::Ollama => self.ready.version.is_some(),
            Step::Model => self.ready.has_model(),
            Step::Trial => self.ready.has_model() && self.trial.is_some(),
        }
    }

    /// None when everything is done. The laptop is as it is.
    fn current(&self) -> Option<Step> {
        let mut steps = Step::ALL.into_iter().skip(1);
        steps.find(|step| !self.is_done(*step))
    }
}

pub struct AiSetupPage {
    parts: AiParts,
    /// None while the first check runs.
    checked: Option<Checked>,
    /// What the user opened or closed. The rest follows the checks.
    folds: Vec<(Step, bool)>,
    trying: Option<Task<()>>,
    trial_problem: Option<SharedString>,
    was_downloading: bool,
    shows_address: bool,
    address: Entity<TextField>,
    address_problem: Option<SharedString>,
    instruction: Entity<TextField>,
    /// In the order of the skills.
    additions: Vec<Entity<TextField>>,
    previous: Option<String>,
    shows_previous: bool,
    is_own: bool,
    /// What saving the instruction gave.
    saved: Option<Result<&'static str, SharedString>>,
    log: Entity<AiLog>,
}

impl EventEmitter<OpenEvaluations> for AiSetupPage {}

impl AiSetupPage {
    pub fn new(parts: AiParts, cx: &mut Context<Self>) -> Self {
        Self {
            checked: None,
            folds: Vec::new(),
            trying: None,
            trial_problem: None,
            was_downloading: false,
            shows_address: false,
            address: cx.new(|cx| TextField::new("", cx)),
            address_problem: None,
            instruction: cx.new(|cx| TextField::new("", cx).rows(12)),
            additions: LEF
                .iter()
                .map(|_| cx.new(|cx| TextField::new("", cx).rows(2)))
                .collect(),
            previous: None,
            shows_previous: false,
            is_own: false,
            saved: None,
            log: cx.new(|_| AiLog::new(parts.clone())),
            parts,
        }
    }

    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.folds.clear();
        self.trial_problem = None;
        self.address_problem = None;
        self.saved = None;
        self.shows_address = false;
        let address = domain::ollama_url(&*self.parts.store);
        self.address
            .update(cx, |field, cx| field.set_text(address, cx));
        self.show_instruction(cx);
        self.check(cx);
    }

    fn show_instruction(&mut self, cx: &mut Context<Self>) {
        let store = &*self.parts.store;
        let text = instruction(store);
        self.is_own = text != standard_instruction().trim() && text != standard_instruction();
        let added = additions(store, &LEF);
        let previous = store.setting(PREVIOUS_INSTRUCTION);
        self.previous = previous.filter(|text| !text.trim().is_empty());
        self.instruction
            .update(cx, |field, cx| field.set_text(text, cx));
        for (skill, field) in LEF.iter().zip(&self.additions) {
            let text = added.iter().find(|(code, _)| *code == skill.code);
            let text = text.map(|(_, text)| text.clone()).unwrap_or_default();
            field.update(cx, |field, cx| field.set_text(text, cx));
        }
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        let agent = self.parts.agent.clone();
        let checking = cx.background_spawn(async move {
            let ready = agent.check();
            let trial = agent.trial(&ready.model);
            Checked {
                ready,
                memory: memory_gb(),
                trial,
            }
        });
        cx.spawn(async move |this, cx| {
            let checked = checking.await;
            let _ = this.update(cx, |this, cx| {
                let version = checked.ready.version.clone();
                this.log.update(cx, |log, cx| log.checked(version, cx));
                this.checked = Some(checked);
                cx.notify();
            });
        })
        .detach();
    }

    /// The agent did something, maybe with a download.
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        let is_downloading = self.parts.agent.downloading().is_running;
        if std::mem::replace(&mut self.was_downloading, is_downloading) && !is_downloading {
            self.check(cx);
        }
        cx.notify();
    }

    fn choose_model(&mut self, model: &str, cx: &mut Context<Self>) {
        self.trial_problem = self
            .parts
            .agent
            .choose_model(model)
            .is_err()
            .then(|| "De keuze kon niet worden bewaard.".into());
        self.check(cx);
    }

    fn try_model(&mut self, cx: &mut Context<Self>) {
        self.trial_problem = None;
        let agent = self.parts.agent.clone();
        let trying = cx.background_spawn(async move { agent.try_model() });
        self.trying = Some(cx.spawn(async move |this, cx| {
            let tried = trying.await;
            let _ = this.update(cx, |this, cx| {
                this.trying = None;
                this.trial_problem = tried.err().map(Into::into);
                // The answer stays in sight.
                this.folds.push((Step::Trial, true));
                this.check(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn save_address(&mut self, cx: &mut Context<Self>) {
        let address = self.address.read(cx).text().to_string();
        let saved = self.parts.agent.choose_url(&address);
        self.address_problem = saved.err().map(Into::into);
        self.check(cx);
        cx.notify();
    }

    fn save_texts(&mut self, cx: &mut Context<Self>) {
        let store = &*self.parts.store;
        let mut saved = save_instruction(store, self.instruction.read(cx).text());
        for (skill, field) in LEF.iter().zip(&self.additions) {
            saved = saved.and_then(|()| save_addition(store, skill, field.read(cx).text()));
        }
        self.texts_saved(saved, cx);
    }

    fn reset_texts(&mut self, cx: &mut Context<Self>) {
        let saved = reset_instruction(&*self.parts.store);
        self.texts_saved(saved, cx);
    }

    fn texts_saved(&mut self, saved: Result<(), StoreError>, cx: &mut Context<Self>) {
        self.saved = Some(match saved {
            Ok(()) => {
                self.show_instruction(cx);
                Ok("Opgeslagen.")
            }
            // What the user wrote stays in the fields.
            Err(_) => Err("De opdracht kon niet worden bewaard.".into()),
        });
        cx.notify();
    }

    fn is_open(&self, step: Step, checked: &Checked) -> bool {
        let own = self.folds.iter().rfind(|(known, _)| *known == step);
        own.map_or_else(
            || checked.current() == Some(step) || (step == Step::Laptop && !checked.is_done(step)),
            |(_, is_open)| *is_open,
        )
    }

    fn step(&self, step: Step, checked: &Checked, body: Div, cx: &Context<Self>) -> Stateful<Div> {
        let is_open = self.is_open(step, checked);
        let is_done = checked.is_done(step);
        let number = Step::ALL.iter().position(|known| *known == step);
        let number = number.unwrap_or_default() + 1;
        let state = if is_done {
            "klaar"
        } else if checked.current() == Some(step) {
            "nu doen"
        } else {
            "nog niet"
        };
        let mark = if is_done {
            "✓".into()
        } else {
            number.to_string()
        };
        let mark = div()
            .size(px(26.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .map(|shown| {
                if is_done {
                    shown.bg(theme::dot_green()).text_color(theme::card())
                } else {
                    shown.border_1().border_color(theme::dot_grey())
                }
            })
            .child(mark);
        let head = div()
            .id("head")
            .debug_selector(|| format!("stap {number} {state}"))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .child(mark)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(step.title()))
            .child(muted(state))
            .child(div().flex_1())
            .child(fold_arrow(is_open))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.folds.push((step, !is_open));
                cx.notify();
            }));
        div()
            .id(("step", number))
            .py(px(12.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .border_t_1()
            .border_color(theme::border())
            .child(head)
            .when(is_open, |shown| {
                shown.child(body.pl(px(36.)).flex().flex_col().gap(px(10.)))
            })
    }

    fn check_button(cx: &Context<Self>) -> Div {
        let check = button("Controleren", Emphasis::Plain);
        let check = check.on_click(cx.listener(|this, _, _, cx| this.check(cx)));
        div().flex().child(check)
    }

    fn laptop(checked: &Checked) -> Div {
        let system = system_name();
        let size = TESTED_MODELS[0].size;
        let memory = match checked.memory {
            Some(memory) if memory.round() >= NEEDED_MEMORY_GB => check_line(
                true,
                format!(
                    "{system}, {memory:.0} GB werkgeheugen. Genoeg voor het voorgestelde model."
                ),
            ),
            Some(memory) => check_line(
                false,
                format!(
                    "{system}, {memory:.0} GB werkgeheugen. Dat is weinig: het voorgestelde model \
                     ({size}) heeft {NEEDED_MEMORY_GB} GB nodig. Het kan traag zijn of niet \
                     starten; probeer het toch, of kies bij stap 3 een kleiner model (het \
                     overzicht wordt dan minder goed)."
                ),
            ),
            None => check_line(
                false,
                format!(
                    "Het werkgeheugen van deze laptop kon niet worden uitgelezen. Het \
                     voorgestelde model heeft {NEEDED_MEMORY_GB} GB nodig."
                ),
            ),
        };
        div().child(memory).child(muted(
            "Het model gebruikt tijdens het maken van een overzicht veel geheugen. Sluit zo nodig \
             andere zware programma's.",
        ))
    }

    fn ollama(checked: &Checked, cx: &Context<Self>) -> Div {
        let found = match &checked.ready.version {
            Some(version) => check_line(true, format!("Ollama {version} draait op deze laptop.")),
            None => {
                let why = checked.ready.problem.as_ref();
                let why = why.map(|why| format!(" ({})", why.trim_end_matches('.')));
                let why = why.unwrap_or_default();
                check_line(false, format!("Ollama is nog niet gevonden{why}."))
            }
        };
        let list = |title: &'static str, lines: [&'static str; 3]| {
            let lines = lines.into_iter().enumerate().map(|(place, line)| {
                let line = div().flex_1().min_w_0().child(line);
                let number = div().flex_none().child(format!("{}.", place + 1));
                div().flex().gap(px(8.)).child(number).child(line)
            });
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .children(lines)
        };
        let mut lists = [("Op een Mac", MAC), ("Op Windows", WINDOWS)];
        if system_name() == "Windows" {
            lists.reverse();
        }
        let site = button("Naar ollama.com/download", Emphasis::Plain)
            .on_click(|_, _, cx| cx.open_url(OLLAMA_DOWNLOAD));
        div()
            .child(found)
            .children(lists.map(|(title, lines)| list(title, lines)))
            .child(div().flex().child(site))
            .child(muted(
                "Draait Ollama al, maar zegt het dashboard van niet? Start Ollama opnieuw en klik \
                 op Controleren.",
            ))
            .child(Self::check_button(cx))
    }

    fn model(&self, checked: &Checked, cx: &Context<Self>) -> Div {
        let ready = &checked.ready;
        let model = &ready.model;
        let has_ollama = ready.version.is_some();
        let found = if ready.has_model() {
            check_line(true, format!("Het model {model} staat in Ollama."))
        } else if has_ollama {
            check_line(
                false,
                format!("Het model {model} staat nog niet in Ollama."),
            )
        } else {
            check_line(false, "Doe eerst stap 2.")
        };
        let size = TESTED_MODELS[0].size;
        let shown = div().child(found).child(format!(
            "Voorstel: {RECOMMENDED_MODEL} ({size}). Dat model schrijft goed Nederlands, kan \
             afbeeldingen lezen en verzon in een proef niets. Het downloaden duurt bij een gewone \
             verbinding 5 tot 15 minuten."
        ));
        if !has_ollama {
            return shown.child(Self::check_button(cx));
        }
        let page = cx.entity();
        let select = default_model_select(ready, move |model, cx| {
            page.update(cx, |page, cx| page.choose_model(&model, cx));
        });
        let download = (!ready.has_model()).then(|| {
            let download = self.parts.agent.downloading();
            let name = model.clone();
            let start = button("Model downloaden", Emphasis::Primary).map(|start| {
                if download.is_running {
                    return start.opacity(0.5);
                }
                start.on_click(cx.listener(move |this, _, _, cx| {
                    this.was_downloading = this.parts.agent.download(&name);
                    this.changed(cx);
                }))
            });
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(div().flex().child(start))
                .children(download_progress(&download))
                .child(muted(format!(
                    "Of typ in een Terminal (Mac) of Opdrachtprompt (Windows): ollama pull {model}"
                )))
        });
        shown
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child("Model")
                    .child(select),
            )
            .children(download)
            .child(Self::check_button(cx))
    }

    fn trial(&self, checked: &Checked, cx: &Context<Self>) -> Div {
        let model = &checked.ready.model;
        let earlier = checked.trial.filter(|_| self.trying.is_none());
        let earlier = earlier.map(|seconds| {
            let is_slow = seconds > SLOW_SECONDS;
            let slow = if is_slow {
                " Dat is langzaam; een echt overzicht duurt dan een aantal minuten."
            } else {
                ""
            };
            let text = format!("De proefvraag werkte: {seconds} seconden.{slow}");
            check_line(!is_slow, text).debug_selector(|| "proefvraag gelukt".into())
        });
        let shown = div()
            .children(earlier)
            .child(format!(
                "Het dashboard stuurt een kleine, verzonnen evaluatie naar {model} en kijkt of er \
                 een bruikbaar overzicht terugkomt. De eerste keer duurt het langer, omdat Ollama \
                 het model dan in het geheugen laadt."
            ))
            .children(self.trial_problem.clone().map(problem_line));
        if !checked.is_done(Step::Model) {
            return shown.child(check_line(false, "Doe eerst stap 3."));
        }
        if self.trying.is_some() {
            return shown.child(muted("Bezig… Dit kan een paar minuten duren."));
        }
        let label = if checked.trial.is_some() {
            "Opnieuw proberen"
        } else {
            "Proefvraag stellen"
        };
        let ask = button(label, Emphasis::Primary);
        let ask = ask.on_click(cx.listener(|this, _, _, cx| this.try_model(cx)));
        shown.child(div().flex().child(ask))
    }

    fn done(checked: &Checked, cx: &Context<Self>) -> Div {
        let shown = div()
            .py(px(12.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(10.))
            .border_t_1()
            .border_color(theme::border());
        if checked.current().is_some() {
            return shown.child(muted(
                "Als alle stappen klaar zijn, kun je bij een evaluatie een AI-overzicht vragen.",
            ));
        }
        let text = "Klaar. Op de pagina van een evaluatie (Evaluaties › Te beoordelen › een \
                    verzoek) open je het tabblad AI-overzicht en klik je op Overzicht vragen.";
        let there = button("Naar Evaluaties", Emphasis::Primary)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenEvaluations)));
        shown
            .child(check_line(true, text).debug_selector(|| "AI klaar".into()))
            .child(there)
    }

    fn address(&self, cx: &Context<Self>) -> Div {
        let head = fold("Geavanceerd: adres van Ollama", self.shows_address).on_click(cx.listener(
            |this, _, _, cx| {
                this.shows_address = !this.shows_address;
                cx.notify();
            },
        ));
        let save = button("Adres opslaan", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.save_address(cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(head)
            .when(self.shows_address, |shown| {
                shown
                    .children(self.address_problem.clone().map(problem_line))
                    .child(div().w(px(400.)).child(self.address.clone()))
                    .child(div().flex().child(save))
                    .child(muted(
                        "Alleen een adres op deze laptop zelf (127.0.0.1 of localhost).",
                    ))
            })
    }

    fn local(&self, cx: &Context<Self>) -> Div {
        let shown = section("Lokaal model (Ollama)").child(muted(
            "In vier stappen zet je een AI-model op deze laptop klaar. Het dashboard controleert \
             na elke stap of het gelukt is. Het model draait in het programma Ollama, op je eigen \
             laptop: er gaan geen gegevens van studenten naar internet.",
        ));
        let Some(checked) = &self.checked else {
            return shown.child(muted("Ollama controleren…"));
        };
        let steps = Step::ALL.map(|step| {
            let body = match step {
                Step::Laptop => Self::laptop(checked),
                Step::Ollama => Self::ollama(checked, cx),
                Step::Model => self.model(checked, cx),
                Step::Trial => self.trial(checked, cx),
            };
            self.step(step, checked, body, cx)
        });
        shown
            .children(steps)
            .child(Self::done(checked, cx))
            .child(self.address(cx))
    }

    /// Spec 067, F13.
    fn previous(&self, previous: &str, cx: &Context<Self>) -> Div {
        let head = fold("Je vorige opdracht", self.shows_previous).on_click(cx.listener(
            |this, _, _, cx| {
                this.shows_previous = !this.shows_previous;
                cx.notify();
            },
        ));
        let text = previous.to_string();
        let copy = button("Vorige opdracht kopiëren", Emphasis::Plain).on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        });
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(head)
            .when(self.shows_previous, |shown| {
                shown
                    .child(muted(
                        "Bij het bijwerken is je opdracht vervangen door de nieuwe standaardtekst, \
                         omdat de oude nog om een niveau vroeg. Wil je eigen aanvullingen houden, \
                         kopieer ze dan hieruit naar de algemene opdracht en kies Opslaan.",
                    ))
                    .child(
                        div()
                            .p(px(12.))
                            .rounded(px(8.))
                            .bg(theme::page())
                            .text_size(px(13.))
                            .child(previous.to_string()),
                    )
                    .child(div().flex().child(copy))
            })
    }

    fn texts(&self, cx: &Context<Self>) -> Div {
        let label = if self.is_own {
            "Algemene opdracht (aangepast)"
        } else {
            "Algemene opdracht"
        };
        let previous = self.previous.as_ref();
        let previous = previous.map(|previous| self.previous(previous, cx));
        let skills = LEF.iter().zip(&self.additions).enumerate();
        let skills = skills.map(|(place, (skill, field))| {
            let name = div()
                .w(px(230.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(skill_code(place, skill))
                .child(skill.name);
            div()
                .debug_selector(|| format!("aanvulling {}", skill.code))
                .flex()
                .items_center()
                .gap(px(10.))
                .child(name)
                .child(div().flex_1().min_w_0().child(field.clone()))
        });
        let note = self.saved.clone().map(|saved| match saved {
            Ok(text) => check_line(true, text).debug_selector(|| "opdracht opgeslagen".into()),
            Err(problem) => problem_line(problem),
        });
        let save = button("Opdracht opslaan", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.save_texts(cx)));
        let reset = button("Standaardtekst terugzetten", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.reset_texts(cx)));
        section("Opdracht aan de AI")
            .child(muted(
                "Deze opdracht gaat mee met elk overzicht, voor elke AI. Pas hem aan als je iets \
                 anders wilt; per vaardigheid kun je aangeven waar de AI extra op moet letten.",
            ))
            .child(labelled(label, self.instruction.clone()).flex_none())
            .children(previous)
            .child(subheading("Aanvulling per vaardigheid"))
            .child(muted(
                "Gaat alleen mee als die vaardigheid in het verzoek zit. Bijvoorbeeld: \"Let bij \
                 PL op of de student de planning met de opdrachtgever afstemt.\"",
            ))
            .children(skills)
            .children(note)
            .child(div().flex().gap(px(10.)).child(save).child(reset))
    }
}

fn section(title: &'static str) -> Div {
    card()
        .px(px(32.))
        .py(px(24.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(heading(title))
}

impl Render for AiSetupPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let intro = section("AI-overzicht instellen").child(muted(
            "Bij een evaluatie kan een AI een overzicht maken van wat erin zit: wat de student \
             deed, hoe de student redeneert, welke feedback er was en hoe dat samenhangt. \
             Hieronder stel je het model in dat je wilt gebruiken. Het model draait op je eigen \
             laptop: er gaat niets naar internet.",
        ));
        let shown = div()
            .max_w(px(860.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(intro)
            .child(self.local(cx))
            .child(self.texts(cx))
            .child(section("Logboek").child(self.log.clone()));
        let page: Stateful<Div> = div().id("ai-setup");
        page.size_full()
            .overflow_y_scroll()
            .px(px(32.))
            .py(px(24.))
            .child(shown)
    }
}
