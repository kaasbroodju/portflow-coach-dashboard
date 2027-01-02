//! The section "AI-overzicht" in the settings: Ollama and its models, and how much of the laptop
//! they may use (spec 040, F11 and F27-F33; specs 042 and 050).

use domain::{
    LaptopLimits, MaterialSize, StoreError, TESTED_MODELS, model_label, use_agent, uses_agent,
};
use gpui::prelude::*;
use gpui::{Context, Div, Entity, EventEmitter, FontWeight, SharedString, Window, div, px};
use ollama_agent::{Readiness, has_model};
use ui::{Emphasis, Select, TextField, button, checkbox, theme};

use crate::ai_parts::{AiLog, AiParts, OpenAiSetup, check_line, download_progress, fold};
use crate::parts::{line_button, muted, problem_line};

const AGENT: &str = "Agent gebruiken";
const UNLOAD: &str = "Model na het overzicht uit het geheugen halen";
/// In minutes.
const WAITS: [u64; 7] = [5, 10, 15, 20, 30, 45, 60];

fn about_material(size: MaterialSize) -> &'static str {
    match size {
        MaterialSize::Little => {
            "Het minste geheugen; bij een groot verzoek gaan veel bewijsstukken mee met alleen \
             hun naam."
        }
        MaterialSize::Normal => "Ongeveer de helft van het materiaal van Veel.",
        MaterialSize::Much => "Het meeste materiaal; enkele GB extra geheugen bovenop het model.",
    }
}

/// The models in Ollama with the default one, also when that is not in Ollama yet.
pub fn default_model_select(
    ready: &Readiness,
    on_choose: impl Fn(String, &mut gpui::App) + 'static,
) -> Select {
    let mut names = Vec::new();
    let mut labels: Vec<SharedString> = Vec::new();
    let missing = [ready.model.as_str(), domain::RECOMMENDED_MODEL];
    for name in missing {
        if !has_model(&ready.models, name) && !names.iter().any(|known| known == name) {
            names.push(name.to_string());
            labels.push(format!("{} (nog niet gedownload)", model_label(name)).into());
        }
    }
    for model in &ready.models {
        let size = format!("{:.1}", model.size_gb).replace('.', ",");
        names.push(model.name.clone());
        labels.push(format!("{} · {size} GB", model_label(&model.name)).into());
    }
    let is_chosen =
        |name: &String| *name == ready.model || *name == format!("{}:latest", ready.model);
    let place = names.iter().position(is_chosen).unwrap_or_default();
    Select::new("standaardmodel", labels, place, move |place, _, cx| {
        on_choose(names[place].clone(), cx);
    })
}

pub struct AiSettings {
    parts: AiParts,
    uses_agent: bool,
    /// None while Ollama is asked.
    ready: Option<Readiness>,
    limits: LaptopLimits,
    /// None until the user opens or closes it: then it is open while something is downloaded.
    shows_downloads: Option<bool>,
    shows_laptop: bool,
    other_model: Entity<TextField>,
    was_downloading: bool,
    log: Entity<AiLog>,
    problem: Option<SharedString>,
}

/// The page "Agent" came into the menu, or left it.
pub struct AgentSwitched;

impl EventEmitter<OpenAiSetup> for AiSettings {}
impl EventEmitter<AgentSwitched> for AiSettings {}

impl AiSettings {
    pub fn new(parts: AiParts, cx: &mut Context<Self>) -> Self {
        Self {
            uses_agent: uses_agent(&*parts.store),
            ready: None,
            limits: parts.agent.limits(),
            shows_downloads: None,
            shows_laptop: false,
            other_model: cx.new(|cx| TextField::new("bijvoorbeeld gemma4:e4b", cx)),
            was_downloading: false,
            log: cx.new(|_| AiLog::new(parts.clone())),
            problem: None,
            parts,
        }
    }

    /// When the settings open: the page does not wait for it.
    pub fn check(&mut self, cx: &mut Context<Self>) {
        self.limits = self.parts.agent.limits();
        let agent = self.parts.agent.clone();
        let checking = cx.background_spawn(async move { agent.check() });
        cx.spawn(async move |this, cx| {
            let ready = checking.await;
            let _ = this.update(cx, |this, cx| {
                let version = ready.version.clone();
                this.log.update(cx, |log, cx| log.checked(version, cx));
                this.ready = Some(ready);
                cx.notify();
            });
        })
        .detach();
    }

    /// Below the title of the folded section (spec 053, F4).
    pub fn summary(&self) -> SharedString {
        match &self.ready {
            None => "Ollama controleren…".into(),
            Some(ready) if ready.version.is_none() => {
                "Ollama is niet gevonden op deze laptop".into()
            }
            Some(ready) => {
                let model = model_label(&ready.model);
                format!("Ollama draait · standaardmodel {model}").into()
            }
        }
    }

    /// The agent did something, maybe with a download.
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        let is_downloading = self.parts.agent.downloading().is_running;
        if std::mem::replace(&mut self.was_downloading, is_downloading) && !is_downloading {
            self.check(cx);
        }
        cx.notify();
    }

    fn saved(&mut self, result: Result<(), StoreError>, cx: &mut Context<Self>) {
        self.problem = result
            .is_err()
            .then(|| "De keuze kon niet worden bewaard.".into());
        self.log.update(cx, AiLog::reload);
        cx.notify();
    }

    fn choose_model(&mut self, model: &str, cx: &mut Context<Self>) {
        let result = self.parts.agent.choose_model(model);
        if let (Ok(()), Some(ready)) = (&result, &mut self.ready) {
            ready.model = model.into();
        }
        self.saved(result, cx);
    }

    fn save_limits(&mut self, limits: LaptopLimits, cx: &mut Context<Self>) {
        let result = self.parts.agent.save_limits(&limits);
        self.limits = self.parts.agent.limits();
        self.saved(result, cx);
    }

    fn download(&mut self, model: &str, cx: &mut Context<Self>) {
        self.was_downloading = self.parts.agent.download(model);
        self.shows_downloads = Some(true);
        self.log.update(cx, AiLog::reload);
        self.changed(cx);
    }

    /// Spec 088, F1. It can always be turned off, and only be turned on when it will work.
    fn agent(&self, cx: &Context<Self>) -> Div {
        let is_on = self.uses_agent;
        let can_start = self.ready.as_ref().is_some_and(Readiness::has_model);
        let choice = checkbox(AGENT, is_on).map(|choice| {
            if !is_on && !can_start {
                return choice.opacity(0.5);
            }
            choice.on_click(cx.listener(move |this, _, _, cx| {
                let result = use_agent(&*this.parts.store, !is_on);
                this.uses_agent = uses_agent(&*this.parts.store);
                this.saved(result, cx);
                cx.emit(AgentSwitched);
            }))
        });
        let hint = if is_on || can_start {
            "Zet de pagina Agent in het menu. Uitgezet blijven je gesprekken bewaard."
        } else {
            "Zet de pagina Agent in het menu. Dit kan zodra Ollama draait en het model is \
             geïnstalleerd."
        };
        div().child(choice).child(muted(hint).pl(px(28.)))
    }

    fn status(ready: &Readiness) -> Div {
        let model = &ready.model;
        let (is_ok, text) = match &ready.version {
            None => (false, "Ollama is niet gevonden op deze laptop.".into()),
            Some(version) if ready.has_model() => (
                true,
                format!("Ollama {version} draait, model {model} is geïnstalleerd."),
            ),
            Some(version) => (
                false,
                format!(
                    "Ollama {version} draait, maar het model {model} is nog niet geïnstalleerd."
                ),
            ),
        };
        check_line(is_ok, text).debug_selector(|| {
            let name = match (&ready.version, is_ok) {
                (None, _) => "Ollama niet gevonden",
                (_, true) => "Ollama klaar",
                (_, false) => "model ontbreekt",
            };
            name.into()
        })
    }

    fn downloads(&self, ready: &Readiness, cx: &Context<Self>) -> Div {
        let download = self.parts.agent.downloading();
        let is_busy = download.is_running;
        let is_open = self.shows_downloads.unwrap_or(is_busy);
        let head =
            fold("Modellen downloaden", is_open).on_click(cx.listener(move |this, _, _, cx| {
                this.shows_downloads = Some(!is_open);
                cx.notify();
            }));
        let shown = div().flex().flex_col().gap(px(10.)).child(head);
        if !is_open {
            return shown;
        }
        let models = TESTED_MODELS.iter().map(|model| {
            let name = model.name;
            let about = div()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                .child(muted(model.note));
            let column = |text: &'static str| div().w(px(110.)).flex_none().child(text);
            let action = if has_model(&ready.models, name) {
                div().child("✓ geïnstalleerd")
            } else {
                let start = line_button("Downloaden", name).map(|start| {
                    if is_busy {
                        return start.opacity(0.5);
                    }
                    start.on_click(cx.listener(move |this, _, _, cx| this.download(name, cx)))
                });
                div().flex().child(start)
            };
            div()
                .id(name)
                .py(px(8.))
                .flex()
                .items_center()
                .gap(px(12.))
                .border_t_1()
                .border_color(theme::border())
                .text_size(px(14.))
                .child(about)
                .child(column(model.size))
                .child(column(model.memory))
                .child(action.w(px(120.)).flex_none())
        });
        let other = button("Ander model downloaden", Emphasis::Plain).map(|start| {
            if is_busy {
                return start.opacity(0.5);
            }
            start.on_click(cx.listener(|this, _, _, cx| {
                let name = this.other_model.read(cx).text().to_string();
                this.download(&name, cx);
            }))
        });
        let hint = "De namen staan op ollama.com. Een model downloaden duurt bij een gewone \
                    verbinding 5 tot 15 minuten; je kunt intussen verder in het dashboard.";
        shown
            .children(models)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(div().w(px(300.)).child(self.other_model.clone()))
                    .child(other),
            )
            .children(download_progress(&download))
            .child(muted(hint))
    }

    /// Spec 040, F29-F33.
    fn laptop(&self, cx: &mut Context<Self>) -> Div {
        let is_open = self.shows_laptop;
        let head = fold("De laptop ontlasten", is_open).on_click(cx.listener(|this, _, _, cx| {
            this.shows_laptop = !this.shows_laptop;
            cx.notify();
        }));
        let shown = div().flex().flex_col().gap(px(8.)).child(head);
        if !is_open {
            return shown;
        }
        let limits = self.limits;
        let choice = |id: &'static str,
                      labels: Vec<SharedString>,
                      place: usize,
                      change: Box<dyn Fn(usize) -> LaptopLimits>,
                      cx: &Context<Self>| {
            let section = cx.entity();
            let select = Select::new(id, labels, place, move |place, _, cx| {
                let limits = change(place);
                section.update(cx, |section, cx| section.save_limits(limits, cx));
            });
            div().flex().child(select)
        };
        let cores = self.parts.agent.cores();
        let labels = (1..=cores).map(|count| format!("{count} van {cores}").into());
        let threads = choice(
            "kernen",
            labels.collect(),
            limits.threads - 1,
            Box::new(move |place| LaptopLimits {
                threads: place + 1,
                ..limits
            }),
            cx,
        );
        let sizes = MaterialSize::ALL;
        let place = sizes.iter().position(|size| *size == limits.material);
        let material = choice(
            "materiaal",
            sizes.map(|size| size.text().into()).into(),
            place.unwrap_or_default(),
            Box::new(move |place| LaptopLimits {
                material: sizes[place],
                ..limits
            }),
            cx,
        );
        let mut waits = WAITS.to_vec();
        if !waits.contains(&limits.wait_minutes) {
            waits.push(limits.wait_minutes);
            waits.sort_unstable();
        }
        let labels = waits
            .iter()
            .map(|minutes| format!("{minutes} minuten").into());
        let place = waits.iter().position(|wait| *wait == limits.wait_minutes);
        let wait = choice(
            "wachten",
            labels.collect(),
            place.unwrap_or_default(),
            Box::new(move |place| LaptopLimits {
                wait_minutes: waits[place],
                ..limits
            }),
            cx,
        );
        let unload =
            checkbox(UNLOAD, limits.unloads).on_click(cx.listener(move |this, _, _, cx| {
                let limits = LaptopLimits {
                    unloads: !limits.unloads,
                    ..limits
                };
                this.save_limits(limits, cx);
            }));
        let title = |text: &'static str| {
            let title = div().pt(px(8.)).font_weight(FontWeight::SEMIBOLD);
            title.child(text)
        };
        shown
            .child(muted(
                "Een lokaal model kan de laptop flink bezighouden. Hier begrens je hoeveel het \
                 mag gebruiken; dit geldt voor alle lokale modellen, vanaf het volgende \
                 overzicht.",
            ))
            .child(title("Processorkernen voor het model"))
            .child(threads)
            .child(muted(
                "Minder kernen: de laptop blijft beter bruikbaar, het overzicht duurt langer. Op \
                 een Mac rekent het model vooral op de grafische chip; daar maakt dit weinig uit.",
            ))
            .child(title("Hoeveel materiaal per overzicht"))
            .child(material)
            .child(muted(about_material(limits.material)))
            .child(muted(
                "Het model zelf moet altijd in het geheugen passen (ongeveer de grootte van het \
                 bestand); deze keuze bepaalt alleen het geheugen dat er bovenop komt.",
            ))
            .child(title(
                "Maximaal wachten op een teken van leven van het model",
            ))
            .child(wait)
            .child(muted(
                "Een groot verzoek op een laptop zonder grafische chip zwijgt vooral aan het \
                 begin lang, terwijl het model het materiaal leest. Zolang het model woorden \
                 schrijft, loopt het overzicht door.",
            ))
            .child(unload.pt(px(8.)))
            .child(
                muted(
                    "Het geheugen is meteen weer vrij, maar een vervolgvraag laadt het model \
                     opnieuw (dat kan een minuut duren).",
                )
                .pl(px(28.)),
            )
    }
}

impl Render for AiSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .children(self.problem.clone().map(problem_line))
            .child(self.agent(cx));
        let Some(ready) = &self.ready else {
            let checking = "Ollama controleren…";
            return shown.child(muted(checking).debug_selector(|| checking.into()));
        };
        let setup = button("AI-overzicht instellen", Emphasis::Plain)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenAiSetup)));
        let shown = shown.child(Self::status(ready)).when(
            ready.version.is_some() && !ready.models.is_empty(),
            |shown| {
                let section = cx.entity();
                let select = default_model_select(ready, move |model, cx| {
                    section.update(cx, |section, cx| section.choose_model(&model, cx));
                });
                let hint = "Op de pagina van een evaluatie staat dit model vooraan; je kunt daar \
                            per overzicht ook een ander model kiezen.";
                shown
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child("Standaardmodel")
                            .child(select),
                    )
                    .child(muted(hint))
            },
        );
        let shown = if ready.version.is_some() {
            let downloads = self.downloads(ready, cx);
            shown.child(downloads).child(self.laptop(cx))
        } else {
            shown
        };
        shown
            .child(div().flex().child(setup))
            .child(self.log.clone())
    }
}
