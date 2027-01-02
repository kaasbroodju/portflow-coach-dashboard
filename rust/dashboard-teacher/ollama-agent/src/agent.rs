//! Makes the overviews and the answers in the background, one per request, and writes down what
//! it did (spec 040, F4, F9, F21, F28, F37 and F38; spec 042).

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use domain::{
    AiPhase, AiStore, AiWork, EvidenceContents, LaptopLimits, LogLine, LogTopic, NameReplacements,
    Period, SavedOverview, Skill, StoreError, Turn, additions, checked_answer, default_model,
    instruction, is_index_model, is_model_name, ollama_url, replace_names, save_default_model,
    save_ollama_url, trial_question,
};
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde_json::{Value, json};

use crate::collecting::Collecting;
use crate::ollama::texts_per_skill;
use crate::{
    Chat, InstalledModel, LanguageModels, OllamaError, PullProgress, Stop, has_model,
    is_on_this_computer,
};

/// The last trial question that worked.
const TRIAL: &str = "ai_trial";
const TRIAL_TOKENS: usize = 4096;
/// Longer than this for a check means that Ollama is busy.
const SLOW_SECONDS: f64 = 1.;

const NOT_USABLE: &str = "Het model gaf geen bruikbaar overzicht. Probeer het opnieuw.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AiState {
    Working {
        work: AiWork,
        model: String,
        /// None for an overview.
        question: Option<String>,
        is_stopping: bool,
    },
    /// Without an answer.
    Ended { problem: String, is_question: bool },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Download {
    pub model: String,
    pub is_running: bool,
    pub progress: PullProgress,
    pub problem: Option<String>,
}

/// Whether an overview can be asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Readiness {
    pub url: String,
    /// The default one.
    pub model: String,
    pub version: Option<String>,
    /// The ones that can write.
    pub models: Vec<InstalledModel>,
    /// The ones that only make vectors, for the search index.
    pub index_models: Vec<InstalledModel>,
    pub problem: Option<String>,
}

impl Readiness {
    pub fn has_model(&self) -> bool {
        has_model(&self.models, &self.model)
    }
}

/// What the agent works with.
pub struct Parts {
    pub store: Arc<dyn AiStore>,
    pub contents: Arc<dyn EvidenceContents>,
    pub models: Arc<dyn LanguageModels>,
    pub skills: &'static [Skill],
    pub cores: usize,
    /// Does work in the background.
    pub spawn: Box<dyn Fn(Work) + Send + Sync>,
    /// Tells the window that there is something new.
    pub on_change: Box<dyn Fn() + Send + Sync>,
}

pub type Work = Box<dyn FnOnce() + Send>;

pub struct Agent {
    parts: Parts,
    states: Mutex<BTreeMap<i64, (AiState, Stop)>>,
    download: Mutex<Download>,
}

/// For the line in the log.
struct Report {
    what: String,
    phase: &'static str,
    asked: Option<Instant>,
}

impl Agent {
    pub fn new(parts: Parts) -> Self {
        Self {
            parts,
            states: Mutex::default(),
            download: Mutex::default(),
        }
    }

    pub fn cores(&self) -> usize {
        self.parts.cores
    }

    fn changed(&self) {
        (self.parts.on_change)();
    }

    pub fn limits(&self) -> LaptopLimits {
        LaptopLimits::stored(&*self.parts.store, self.parts.cores)
    }

    pub fn state(&self, request: i64) -> Option<AiState> {
        let states = self.states();
        states.get(&request).map(|(state, _)| state.clone())
    }

    pub fn downloading(&self) -> Download {
        lock(&self.download).clone()
    }

    fn states(&self) -> MutexGuard<'_, BTreeMap<i64, (AiState, Stop)>> {
        lock(&self.states)
    }

    /// The log may not stop the work.
    fn log(&self, topic: LogTopic, result: Result<String, (String, String)>) {
        self.write(topic, result, false);
    }

    fn write(&self, topic: LogTopic, result: Result<String, (String, String)>, repeats: bool) {
        let is_ok = result.is_ok();
        let (text, detail) = result.map_or_else(|problem| problem, |text| (text, String::new()));
        let _ = self.parts.store.log(&LogLine {
            topic,
            is_ok,
            text,
            detail,
            repeats,
        });
    }

    /// Asks Ollama for its version and its models.
    pub fn check(&self) -> Readiness {
        let started = Instant::now();
        let (url, model) = (
            ollama_url(&*self.parts.store),
            default_model(&*self.parts.store),
        );
        let mut asked = "versie";
        let answers = self.parts.models.version(&url).and_then(|version| {
            asked = "modellen";
            Ok((version, self.parts.models.models(&url)?))
        });
        let mut ready = Readiness {
            url,
            model,
            version: None,
            models: Vec::new(),
            index_models: Vec::new(),
            problem: None,
        };
        let (url, model) = (&ready.url, &ready.model);
        let result = match answers {
            Ok((version, models)) => {
                let seconds = started.elapsed().as_secs_f64();
                let slow = if seconds >= SLOW_SECONDS {
                    format!(" (traag: {seconds:.1} s)").replace('.', ",")
                } else {
                    String::new()
                };
                let count = models.len();
                let unit = if count == 1 { "model" } else { "modellen" };
                let about = format!("Ollama {version} draait op {url}{slow}; {count} {unit}");
                let result = if has_model(&models, model) {
                    Ok(format!("{about}; standaardmodel {model} staat erin"))
                } else {
                    let text = format!("{about}; standaardmodel {model} staat er niet in");
                    Err((text, String::new()))
                };
                ready.version = Some(version);
                (ready.index_models, ready.models) = models
                    .into_iter()
                    .partition(|model| is_index_model(&model.name));
                result
            }
            Err(error) => {
                let text = format!("Vraag naar de {asked} op {url}: {}", error.message);
                ready.problem = Some(error.message);
                Err((text, error.detail))
            }
        };
        self.write(LogTopic::Ollama, result, true);
        ready
    }

    pub fn choose_model(&self, model: &str) -> Result<(), StoreError> {
        save_default_model(&*self.parts.store, model)?;
        self.log(
            LogTopic::Settings,
            Ok(format!("Standaardmodel is nu {model}")),
        );
        Ok(())
    }

    /// The error is for the user.
    pub fn choose_url(&self, url: &str) -> Result<(), String> {
        let url = url.trim().trim_end_matches('/');
        if !is_on_this_computer(url) {
            let problem = "Adres van Ollama niet opgeslagen: het moet op deze laptop zijn";
            self.log(LogTopic::Settings, Err((problem.into(), String::new())));
            return Err(
                "Het adres van Ollama moet op deze laptop zijn, bijvoorbeeld \
                        http://127.0.0.1:11434."
                    .into(),
            );
        }
        save_ollama_url(&*self.parts.store, url).map_err(|error| error.to_string())?;
        let saved = format!("Adres van Ollama is nu {url}");
        self.log(LogTopic::Settings, Ok(saved));
        Ok(())
    }

    pub fn save_limits(&self, limits: &LaptopLimits) -> Result<(), StoreError> {
        limits.save(&*self.parts.store)?;
        let after = if limits.unloads {
            "uit het geheugen"
        } else {
            "nog 5 minuten geladen"
        };
        let saved = format!(
            "Laptop: {} van {} kernen, materiaal {}, model na het overzicht {after}, wachten op \
             het model hoogstens {} min",
            limits.threads,
            self.parts.cores,
            limits.material.text().to_lowercase(),
            limits.wait_minutes
        );
        self.log(LogTopic::Settings, Ok(saved));
        Ok(())
    }

    /// One at a time. False when it did not start; what is wrong with the name is in `downloading`.
    pub fn download(self: &Arc<Self>, model: &str) -> bool {
        let model = model.trim();
        {
            let mut download = lock(&self.download);
            if download.is_running {
                return false;
            }
            let is_name = is_model_name(model);
            *download = Download {
                model: model.into(),
                is_running: is_name,
                progress: PullProgress {
                    status: "Starten…".into(),
                    ..PullProgress::default()
                },
                problem: (!is_name).then(|| {
                    let name: String = model.chars().take(100).collect();
                    format!("\"{name}\" is geen geldige modelnaam (bijvoorbeeld gemma4:e4b).")
                }),
            };
            if !is_name {
                drop(download);
                let problem = "Geen geldige modelnaam; niet gedownload";
                self.log(LogTopic::Download, Err((problem.into(), String::new())));
                self.changed();
                return false;
            }
        }
        let url = ollama_url(&*self.parts.store);
        let text = format!("Downloaden van {model} gestart via {url}");
        self.log(LogTopic::Download, Ok(text));
        self.changed();
        let (agent, model) = (self.clone(), model.to_string());
        (self.parts.spawn)(Box::new(move || {
            let started = Instant::now();
            let result = agent.parts.models.pull(&url, &model, &mut |progress| {
                lock(&agent.download).progress = progress;
                agent.changed();
            });
            let seconds = started.elapsed().as_secs();
            let problem = result.as_ref().err().map(|error| error.message.clone());
            // The line in the log first: after the end nothing changes any more.
            agent.log(
                LogTopic::Download,
                match result {
                    Ok(()) => Ok(format!("{model} gedownload in {seconds} s")),
                    Err(error) => {
                        let why = error.message;
                        let text = format!("Downloaden van {model} mislukt na {seconds} s: {why}");
                        Err((text, error.detail))
                    }
                },
            );
            {
                let mut download = lock(&agent.download);
                download.is_running = false;
                download.problem = problem;
            }
            agent.changed();
        }));
        true
    }

    /// The seconds of the last trial question to this model.
    pub fn trial(&self, model: &str) -> Option<u64> {
        let saved: Value = serde_json::from_str(&self.parts.store.setting(TRIAL)?).ok()?;
        (saved["model"] == model).then(|| saved["seconds"].as_u64())?
    }

    /// Asks the default model something small, and waits for the answer. The error is for the
    /// user.
    pub fn try_model(&self) -> Result<u64, String> {
        let (url, model) = (
            ollama_url(&*self.parts.store),
            default_model(&*self.parts.store),
        );
        let planning = self.parts.skills.iter().filter(|skill| skill.code == "PL");
        let planning: Vec<Skill> = planning.copied().collect();
        let chat = Chat {
            model: model.clone(),
            instruction: instruction(&*self.parts.store),
            question: trial_question(),
            images: Vec::new(),
            conversation: Vec::new(),
            codes: planning.iter().map(|skill| skill.code).collect(),
            tokens: TRIAL_TOKENS,
            limits: self.limits(),
        };
        let started = Instant::now();
        let answer = self
            .parts
            .models
            .chat(&url, &chat, &Stop::default(), &mut |_| {});
        let answer = answer
            .and_then(|answer| texts_per_skill(&answer))
            .and_then(|found| {
                let is_empty = checked_answer(&planning, &found).is_empty();
                if is_empty {
                    Err(OllamaError::new(NOT_USABLE))
                } else {
                    Ok(())
                }
            });
        let seconds = started.elapsed().as_secs();
        match answer {
            Ok(()) => {
                let text = format!("Proefvraag aan {model}: geldig antwoord in {seconds} s");
                self.log(LogTopic::Trial, Ok(text));
                let saved = json!({"model": model, "seconds": seconds}).to_string();
                let saved = self.parts.store.set_setting(TRIAL, &saved);
                saved.map(|()| seconds).map_err(|error| error.to_string())
            }
            Err(error) => {
                let why = error.message;
                let text = format!("Proefvraag aan {model} op {url}: {why}");
                self.log(LogTopic::Trial, Err((text, error.detail)));
                Err(why)
            }
        }
    }

    pub fn stop(&self, request: i64) {
        if let Some((AiState::Working { is_stopping, .. }, stop)) = self.states().get_mut(&request)
        {
            *is_stopping = true;
            stop.stop();
        }
        self.changed();
    }

    /// False when it was busy already. None is the default model.
    pub fn start(self: &Arc<Self>, request: i64, model: Option<&str>) -> bool {
        let model = model.map_or_else(|| default_model(&*self.parts.store), Into::into);
        let stop = Stop::default();
        if !self.begin(request, &model, None, collecting(), &stop) {
            return false;
        }
        let agent = self.clone();
        (self.parts.spawn)(Box::new(move || {
            let _ = agent.run_overview(request, &model, &stop);
        }));
        true
    }

    /// With the default model, and waits for it. None when it was busy already with this request.
    pub(crate) fn overview_now(&self, request: i64, stop: &Stop) -> Option<Result<(), String>> {
        let model = default_model(&*self.parts.store);
        self.begin(request, &model, None, collecting(), stop)
            .then(|| self.run_overview(request, &model, stop))
    }

    /// The error is for the user.
    fn run_overview(&self, request: i64, model: &str, stop: &Stop) -> Result<(), String> {
        let url = ollama_url(&*self.parts.store);
        let mut report = Report {
            what: format!("overzicht met {model} op {url}"),
            phase: "de controle van het model",
            asked: None,
        };
        let made = catch_unwind(AssertUnwindSafe(|| {
            self.make_overview(request, model, stop, &mut report)
        }));
        let made = made.unwrap_or_else(|_| Err(unexpected("het maken van het overzicht")));
        let result = made
            .as_ref()
            .map_err(|error| error.message.clone())
            .copied();
        self.end(request, LogTopic::Overview, &report, stop, made);
        result
    }

    /// A question about the last overview, for the model that made it.
    pub fn ask(self: &Arc<Self>, request: i64, question: &str) -> bool {
        let question = question.trim().to_string();
        if question.is_empty() {
            return false;
        }
        let now = AiPhase::Reading {
            since: Instant::now(),
        };
        let stop = Stop::default();
        if !self.begin(request, "", Some(question.clone()), now, &stop) {
            return false;
        }
        let agent = self.clone();
        (self.parts.spawn)(Box::new(move || {
            let mut report = Report {
                what: "vervolgvraag".into(),
                phase: "voorbereiden",
                asked: None,
            };
            let answered = catch_unwind(AssertUnwindSafe(|| {
                agent.answer(request, &question, &stop, &mut report)
            }));
            let answered =
                answered.unwrap_or_else(|_| Err(unexpected("het beantwoorden van de vraag")));
            agent.end(request, LogTopic::Question, &report, &stop, answered);
        }));
        true
    }

    /// False when something runs already for this request.
    fn begin(
        &self,
        request: i64,
        model: &str,
        question: Option<String>,
        phase: AiPhase,
        stop: &Stop,
    ) -> bool {
        let state = AiState::Working {
            work: AiWork {
                started: Instant::now(),
                skills: 0,
                wait_minutes: self.limits().wait_minutes,
                note: None,
                phase,
                names: NameReplacements::new(),
            },
            model: model.into(),
            question,
            is_stopping: false,
        };
        {
            let mut states = self.states();
            if let Some((AiState::Working { .. }, _)) = states.get(&request) {
                return false;
            }
            states.insert(request, (state, stop.clone()));
        }
        self.changed();
        true
    }

    fn update(&self, request: i64, change: impl FnOnce(&mut AiWork)) {
        if let Some((AiState::Working { work, .. }, _)) = self.states().get_mut(&request) {
            change(work);
        }
        self.changed();
    }

    fn end(
        &self,
        request: i64,
        topic: LogTopic,
        report: &Report,
        stop: &Stop,
        result: Result<(), OllamaError>,
    ) {
        let Report { what, phase, asked } = report;
        let took = asked.map_or(String::new(), |asked| {
            format!(" na {} s", asked.elapsed().as_secs())
        });
        let about = format!("Verzoek {request}: {what}");
        let problem = result.as_ref().err().map(|error| error.message.clone());
        // The line in the log first: after the end nothing changes any more.
        self.log(
            topic,
            match result {
                Ok(()) => Ok(format!("{about}; klaar{took}")),
                Err(_) if stop.is_stopped() => {
                    let text = format!("{about}; gestopt door de gebruiker{took}");
                    Err((text, String::new()))
                }
                Err(error) => {
                    let text = format!("{about}; mislukt bij {phase}{took}: {}", error.message);
                    Err((text, error.detail))
                }
            },
        );
        {
            let mut states = self.states();
            let ended = states.remove(&request);
            if let (Some(problem), Some((_, stop))) = (problem, ended) {
                let is_question = matches!(topic, LogTopic::Question);
                let state = AiState::Ended {
                    problem,
                    is_question,
                };
                states.insert(request, (state, stop));
            }
        }
        self.changed();
    }

    fn make_overview(
        &self,
        request: i64,
        model: &str,
        stop: &Stop,
        report: &mut Report,
    ) -> Result<(), OllamaError> {
        let store = &*self.parts.store;
        let url = ollama_url(store);
        // The settings of the moment that it starts.
        let limits = self.limits();
        let instruction = instruction(store);
        if !has_model(&self.parts.models.models(&url)?, model) {
            return Err(OllamaError::new(format!(
                "Het model {model} staat niet in Ollama. Open AI-overzicht instellen."
            )));
        }
        report.phase = "het verzamelen van het materiaal";
        let found = store.ai_request(request).map_err(not_stored)?;
        let found = found.ok_or_else(no_skills)?;
        let period = Period::saved(store);
        let period = period.unwrap_or_else(|| Period::running_semester(now().date()));
        let reading = found.reading(self.parts.skills, period, &TimeZone::system());
        let reading = reading.filter(|reading| !reading.skills.is_empty());
        let reading = reading.ok_or_else(no_skills)?;
        let names = found.people.for_ai(&reading.student);
        let asked: Vec<Skill> = reading.skills.iter().map(|skill| skill.skill).collect();
        self.update(request, |work| {
            work.skills = asked.len();
            work.names = names.clone();
        });
        let collecting = Collecting {
            contents: &*self.parts.contents,
            student: found.student,
            reads_images: self.parts.models.reads_images(&url, model),
        };
        let additions = additions(store, &asked);
        let material = collecting.material(reading, additions, |done, total| {
            if stop.is_stopped() {
                return Err(OllamaError::stopped());
            }
            let step = format!("Bewijsstukken lezen ({done} van {total})");
            self.update(request, |work| {
                work.phase = AiPhase::Collecting { step, done, total };
            });
            Ok(())
        })?;
        if stop.is_stopped() {
            return Err(OllamaError::stopped());
        }

        let mut question = material.question(&names, &instruction, limits.material.tokens());
        // Only numbers.
        let cut = match question.counts.cut {
            0 => String::new(),
            cut => format!(", {cut} alleen met naam"),
        };
        report.what += &format!(
            " ({} {}, {} bewijsstukken, {} afbeeldingen, {} tekens{cut}; {})",
            asked.len(),
            if asked.len() == 1 {
                "vaardigheid"
            } else {
                "vaardigheden"
            },
            material.contents.len(),
            question.images,
            question.text.chars().count(),
            limits.about()
        );
        report.phase = "het schrijven van het overzicht";
        let started = Instant::now();
        report.asked = Some(started);
        let mut chat = Chat {
            model: model.into(),
            instruction,
            question: String::new(),
            images: Vec::new(),
            conversation: Vec::new(),
            codes: asked.iter().map(|skill| skill.code).collect(),
            tokens: limits.material.tokens(),
            limits,
        };
        let mut note = None;
        let answer = loop {
            chat.question.clone_from(&question.text);
            let images = material.images.iter().take(question.images);
            chat.images = images.map(|image| image.data.clone()).collect();
            match self.converse(request, &url, &chat, stop, note) {
                Ok(answer) => break answer,
                Err(error) => {
                    let Some((asked, room)) = error.too_large().filter(|_| !stop.is_stopped())
                    else {
                        return Err(error);
                    };
                    if note.is_some() {
                        let message = limits.too_large_message();
                        return Err(OllamaError {
                            message,
                            detail: error.message,
                        });
                    }
                    // Once more, with as much less as it was too large.
                    note = Some("Te veel materiaal; opnieuw met minder…");
                    let text = format!(
                        "Verzoek {request}: te veel materiaal voor het model ({asked} van {room} \
                         tokens); opnieuw met minder"
                    );
                    self.log(LogTopic::Overview, Err((text, error.detail)));
                    let tokens = limits.material.tokens() as f64 * room as f64 / asked as f64;
                    question =
                        material.question(&names, &chat.instruction, (tokens * 0.9) as usize);
                }
            }
        };
        report.phase = "het controleren van het antwoord";
        let skills = checked_answer(&asked, &texts_per_skill(&answer)?);
        if skills.is_empty() {
            return Err(OllamaError::new(NOT_USABLE));
        }
        report.phase = "het bewaren";
        let overview = SavedOverview {
            model: model.into(),
            service: "lokaal".into(),
            created_at: Timestamp::now().to_string(),
            seconds: i64::try_from(started.elapsed().as_secs()).ok(),
            skills,
            counts: question.counts,
            prompt: Some(question.text),
            turns: Vec::new(),
            names,
        };
        store.save_overview(request, &overview).map_err(not_stored)
    }

    fn answer(
        &self,
        request: i64,
        question: &str,
        stop: &Stop,
        report: &mut Report,
    ) -> Result<(), OllamaError> {
        let store = &*self.parts.store;
        let overview = store.overview(request).map_err(not_stored)?;
        let is_whole =
            |overview: &SavedOverview| overview.service == "lokaal" && overview.prompt.is_some();
        let Some(overview) = overview.filter(is_whole) else {
            return Err(OllamaError::new(
                "Vraag eerst opnieuw een overzicht; hierbij kan het lokale model geen \
                 vervolgvragen beantwoorden.",
            ));
        };
        let mut names = overview.names.clone();
        if names.is_empty()
            && let Some(found) = store.ai_request(request).map_err(not_stored)?
        {
            names = found.people.for_ai(&found.texts.student_name);
        }
        let (url, limits) = (ollama_url(store), self.limits());
        let sent = replace_names(question, &names);
        let chat = Chat {
            model: overview.model.clone(),
            instruction: instruction(store),
            conversation: overview.conversation(&sent),
            question: overview.prompt.unwrap_or_default(),
            images: Vec::new(),
            codes: Vec::new(),
            tokens: limits.material.tokens(),
            limits,
        };
        report.what = format!(
            "vervolgvraag aan {} op {url} ({})",
            chat.model,
            limits.about()
        );
        report.phase = "het antwoord";
        let started = Instant::now();
        report.asked = Some(started);
        self.update(request, |work| work.names = names);
        let answer = self.converse(request, &url, &chat, stop, None)?;
        if answer.is_empty() {
            return Err(OllamaError::new(
                "Het model gaf geen antwoord. Probeer het opnieuw.",
            ));
        }
        let turn = Turn {
            question: question.into(),
            sent,
            answer,
            date: now().strftime("%-d-%-m-%Y %H:%M").to_string(),
            seconds: i64::try_from(started.elapsed().as_secs()).ok(),
        };
        store.add_turn(request, &turn).map_err(not_stored)
    }

    fn converse(
        &self,
        request: i64,
        url: &str,
        chat: &Chat,
        stop: &Stop,
        note: Option<&'static str>,
    ) -> Result<String, OllamaError> {
        self.update(request, |work| {
            work.note = note;
            work.phase = AiPhase::Reading {
                since: Instant::now(),
            };
        });
        self.parts.models.chat(url, chat, stop, &mut |text| {
            self.update(request, |work| {
                work.phase = AiPhase::Writing {
                    text: text.into(),
                    last_word: Instant::now(),
                };
            });
        })
    }
}

fn collecting() -> AiPhase {
    AiPhase::Collecting {
        step: "Materiaal verzamelen…".into(),
        done: 0,
        total: 0,
    }
}

/// On the clock of this computer.
fn now() -> DateTime {
    TimeZone::system().to_datetime(Timestamp::now())
}

/// After an error in a thread the value is still whole.
fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn no_skills() -> OllamaError {
    OllamaError::new("Van dit verzoek zijn geen vaardigheden bekend; klik eerst op Verversen.")
}

fn unexpected(when: &str) -> OllamaError {
    OllamaError {
        message: format!("Er ging iets mis bij {when}."),
        detail: "onverwachte fout in het dashboard".into(),
    }
}

fn not_stored(error: StoreError) -> OllamaError {
    OllamaError::new(error.to_string())
}
