//! Answers a question in the background, one at a time (spec 088, F2-F4 and F7). What was found is
//! saved while it runs, so stopping or closing the dashboard keeps it.

#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use domain::{
    AiMessage, AiStore, AskedQuestion, AskingStore, EvidenceContents, Fit, FoundResult,
    LaptopLimits, LogLine, LogTopic, QuestionEnd, QuestionState, SearchStep, SearchStore, Skill,
    StoreError, ThemeProposal, busy_text, default_model, index_model, ollama_url,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde_json::Value;

use super::{Answer, Helper, JudgeQuestion, Judgment, MANY_TEXTS, Match, Tools, answer};
use crate::collecting::evidence_text;
use crate::{FunctionChat, LanguageModels, OllamaError, Stop, Work, has_model};

/// JSON: the seconds per text that were measured, for each model.
const PACE: &str = "ai_ask_seconds_per_text";
/// Before anything was measured.
const DEFAULT_PACE: f64 = 50.;
/// Fewer texts say too little about the pace.
const MEASURED: usize = 3;
const THINKING: &str = "Het model denkt na";

/// The question that runs, or the last one.
#[derive(Clone, Debug, PartialEq)]
pub struct Asking {
    pub talk: i64,
    pub question: i64,
    pub is_running: bool,
    /// What the dashboard does now.
    pub busy: &'static str,
    /// The answer so far.
    pub text: String,
    pub read: usize,
    /// The texts to read one by one. 0 when it does something else.
    pub total: usize,
    /// The seconds for one text.
    pub pace: f64,
    /// So many texts to read: it waits for the choice of the user (F7).
    pub confirm: Option<usize>,
    /// Whether the texts that fit best are read first. Otherwise those are the newest.
    pub best_first: bool,
    /// Goes up with everything that is saved.
    pub saved: usize,
}

struct Job {
    shown: Asking,
    stop: Stop,
    /// How many texts the user wants to read.
    limit: usize,
}

type FoundLines = dyn Fn(&[String]) -> Result<Vec<String>, StoreError> + Send + Sync;

/// What it works with. Everything here has the real names: they stay on this computer.
pub struct AskerParts {
    pub store: Arc<dyn AskingStore + Send + Sync>,
    pub log: Arc<dyn AiStore>,
    pub search: Arc<dyn SearchStore>,
    /// A line about each of these results, for the next question.
    pub found_lines: Box<FoundLines>,
    pub contents: Arc<dyn EvidenceContents>,
    pub models: Arc<dyn LanguageModels>,
    pub skills: &'static [Skill],
    pub cores: usize,
    /// Does work in the background.
    pub spawn: Box<dyn Fn(Work) + Send + Sync>,
    /// Tells the window that there is something new.
    pub on_change: Box<dyn Fn() + Send + Sync>,
}

pub struct Asker {
    parts: AskerParts,
    job: Mutex<Option<Job>>,
    chosen: Condvar,
}

impl Asker {
    /// A question that was running when the dashboard closed is stopped.
    pub fn new(parts: AskerParts) -> Result<Self, StoreError> {
        parts.store.close_unfinished()?;
        Ok(Self {
            parts,
            job: Mutex::default(),
            chosen: Condvar::new(),
        })
    }

    pub fn state(&self) -> Option<Asking> {
        self.job().as_ref().map(|job| job.shown.clone())
    }

    pub fn is_running(&self) -> bool {
        self.job().as_ref().is_some_and(|job| job.shown.is_running)
    }

    fn job(&self) -> MutexGuard<'_, Option<Job>> {
        self.job.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn update(&self, change: impl FnOnce(&mut Asking)) {
        if let Some(job) = &mut *self.job() {
            change(&mut job.shown);
        }
        (self.parts.on_change)();
    }

    fn paces(&self) -> BTreeMap<String, f64> {
        let saved = self.parts.store.setting(PACE).unwrap_or_default();
        let saved: Value = serde_json::from_str(&saved).unwrap_or_default();
        let saved = saved.as_object().into_iter().flatten();
        let paces = saved.filter_map(|(model, pace)| Some((model.clone(), pace.as_f64()?)));
        paces.collect()
    }

    /// The conversation of the question, or None when another one still runs.
    pub fn start(
        self: &Arc<Self>,
        question: &str,
        talk: Option<i64>,
    ) -> Result<Option<i64>, StoreError> {
        let model = default_model(&*self.parts.store);
        let stop = Stop::default();
        let (talk, id) = {
            let mut job = self.job();
            if job.as_ref().is_some_and(|job| job.shown.is_running) {
                return Ok(None);
            }
            let store = &self.parts.store;
            let (talk, id) = store.add_question(talk, question, &model, Timestamp::now())?;
            *job = Some(Job {
                shown: Asking {
                    talk,
                    question: id,
                    is_running: true,
                    busy: THINKING,
                    text: String::new(),
                    read: 0,
                    total: 0,
                    pace: self.paces().get(&model).copied().unwrap_or(DEFAULT_PACE),
                    confirm: None,
                    best_first: false,
                    saved: 0,
                },
                stop: stop.clone(),
                limit: 0,
            });
            (talk, id)
        };
        (self.parts.on_change)();
        let (asker, question) = (self.clone(), question.to_string());
        (self.parts.spawn)(Box::new(move || {
            let run = Run {
                asker: &asker,
                question: id,
                url: ollama_url(&*asker.parts.store),
                limits: LaptopLimits::stored(&*asker.parts.store, asker.parts.cores),
                model,
                stop,
                steps: RefCell::default(),
                found: RefCell::default(),
                proposals: RefCell::default(),
                reading_since: Cell::new(Instant::now()),
            };
            run.answer(talk, &question);
        }));
        Ok(Some(talk))
    }

    pub fn stop(&self) {
        if let Some(job) = self.job().as_mut().filter(|job| job.shown.is_running) {
            job.stop.stop();
            job.shown.busy = "Stoppen";
            job.shown.confirm = None;
        }
        self.chosen.notify_all();
        (self.parts.on_change)();
    }

    /// Reads everything, or only the best candidates (F7).
    pub fn choose(&self, only_best: bool) {
        if let Some(job) = &mut *self.job()
            && let Some(all) = job.shown.confirm.take()
        {
            job.limit = if only_best { MANY_TEXTS } else { all };
        }
        self.chosen.notify_all();
        (self.parts.on_change)();
    }
}

/// One question on its way to an answer.
struct Run<'a> {
    asker: &'a Asker,
    question: i64,
    url: String,
    model: String,
    limits: LaptopLimits,
    stop: Stop,
    steps: RefCell<Vec<SearchStep>>,
    found: RefCell<Vec<FoundResult>>,
    proposals: RefCell<Vec<ThemeProposal>>,
    reading_since: Cell<Instant>,
}

impl Run<'_> {
    fn answer(&self, talk: i64, question: &str) {
        let started = Instant::now();
        let made = catch_unwind(AssertUnwindSafe(|| self.search(talk, question)));
        let made = made.unwrap_or_else(|_| {
            Err(OllamaError {
                message: "Er ging iets mis bij het beantwoorden van de vraag.".into(),
                detail: "onverwachte fout in het dashboard".into(),
            })
        });
        let seconds = started.elapsed().as_secs();
        let state = self.asker.state();
        let (read, total, pace) =
            state.map_or((0, 0, 0.), |state| (state.read, state.total, state.pace));
        if made.is_err() && total > 0 {
            // "Gestopt na 20 van 48": the step itself never ended.
            self.steps.borrow_mut().push(SearchStep {
                function: "beoordeel_teksten".into(),
                total: Some(total),
                read: Some(read),
                ..SearchStep::default()
            });
        }
        if read >= MEASURED {
            self.save_pace(pace);
        }
        self.log(made.as_ref().err(), seconds);
        let (state, answer, problem) = match made {
            Ok(answer) => (QuestionState::Done, answer.text, String::new()),
            Err(_) if self.stop.is_stopped() => {
                (QuestionState::Stopped, String::new(), "Gestopt.".into())
            }
            Err(error) => (QuestionState::Failed, String::new(), error.message),
        };
        self.save();
        let end = QuestionEnd {
            state,
            answer,
            problem,
            seconds,
        };
        if let Err(error) = self.asker.parts.store.end_question(self.question, &end) {
            eprintln!("The answer could not be saved: {error}");
        }
        self.asker.update(|shown| {
            shown.is_running = false;
            shown.confirm = None;
            shown.saved += 1;
        });
    }

    fn search(&self, talk: i64, question: &str) -> Result<Answer, OllamaError> {
        let parts = &self.asker.parts;
        let models = parts.models.models(&self.url)?;
        let model = &self.model;
        if !has_model(&models, model) {
            let problem = format!(
                "Het model {model} staat niet in Ollama. Open Instellingen › AI-overzicht."
            );
            return Err(OllamaError::new(problem));
        }
        let today = TimeZone::system().to_datetime(Timestamp::now()).date();
        let mut tools = Tools::new(&*parts.search, self, parts.skills, today)?;

        let questions = parts.store.questions(talk).map_err(unreadable)?;
        let mut messages = Vec::new();
        let mut numbers: Vec<String> = Vec::new();
        for earlier in AskedQuestion::earlier(&questions, self.question) {
            let answer = match &*earlier.answer {
                "" => "(Deze vraag is gestopt.)",
                answer => answer,
            };
            let said = [(false, &*earlier.question), (true, answer)];
            messages.extend(said.map(|(is_ai, text)| AiMessage {
                is_ai,
                text: text.into(),
            }));
            for found in &earlier.found {
                if !numbers.contains(&found.number) {
                    numbers.push(found.number.clone());
                }
            }
        }
        let lines = (parts.found_lines)(&numbers).map_err(unreadable)?;
        tools.remember(numbers);
        let asked = if lines.is_empty() {
            question.into()
        } else {
            let found = lines.join("\n");
            format!("{question}\n\n(Eerder in dit gesprek gevonden:\n{found})")
        };
        let tokens = self.limits.material.tokens();
        let answer = answer(&asked, &mut tools, &messages, tokens)?;
        if self.stop.is_stopped() {
            return Err(OllamaError::stopped());
        }
        if answer.text.is_empty() {
            return Err(OllamaError::new(
                "Het model gaf geen antwoord. Probeer het opnieuw.",
            ));
        }
        *self.proposals.borrow_mut() = tools.proposals().to_vec();
        let mut found = self.found.borrow_mut();
        for number in &answer.numbers {
            if found.iter().all(|known| known.number != *number) {
                found.push(FoundResult {
                    number: number.clone(),
                    fit: None,
                });
            }
        }
        drop(found);
        Ok(answer)
    }

    /// What was found stays, also when the dashboard closes.
    fn save(&self) {
        let (steps, found) = (self.steps.borrow(), self.found.borrow());
        let proposals = self.proposals.borrow();
        let store = &self.asker.parts.store;
        if let Err(error) = store.save_progress(self.question, &steps, &found, &proposals) {
            eprintln!("The results could not be saved: {error}");
        }
    }

    fn save_pace(&self, pace: f64) {
        let mut paces = self.asker.paces();
        paces.insert(self.model.clone(), (pace * 10.).round() / 10.);
        let paces = Value::from_iter(paces).to_string();
        // It is only for the next estimate.
        let _ = self.asker.parts.store.set_setting(PACE, &paces);
    }

    /// Only counts: not the question and no names (spec 042).
    fn log(&self, problem: Option<&OllamaError>, seconds: u64) {
        let count = self.steps.borrow().len();
        let about = format!("Vraag aan {}: {count} keer gezocht", self.model);
        let (how, detail) = match problem {
            None => ("klaar".into(), String::new()),
            Some(_) if self.stop.is_stopped() => {
                ("gestopt door de gebruiker".into(), String::new())
            }
            Some(error) => (format!("mislukt: {}", error.message), error.detail.clone()),
        };
        let _ = self.asker.parts.log.log(&LogLine {
            topic: LogTopic::Asking,
            is_ok: problem.is_none(),
            text: format!("{about}; {how} na {seconds} s"),
            detail,
            repeats: false,
        });
    }

    fn chat(&self, messages: &[Value], functions: &[Value], format: Option<Value>) -> FunctionChat {
        FunctionChat {
            model: self.model.clone(),
            messages: messages.to_vec(),
            functions: functions.to_vec(),
            format,
            tokens: self.limits.material.tokens(),
            limits: self.limits,
        }
    }
}

impl Helper for Run<'_> {
    fn next(&self, messages: &[Value], functions: &[Value]) -> Result<Value, OllamaError> {
        if self.stop.is_stopped() {
            return Err(OllamaError::stopped());
        }
        let models = &self.asker.parts.models;
        if models.is_busy() {
            self.asker.update(|shown| {
                shown.busy = "Wachten tot het model klaar is met iets anders";
            });
        }
        let chat = self.chat(messages, functions, None);
        models.chat_with_functions(&self.url, &chat, &self.stop, &mut |text| {
            self.asker.update(|shown| {
                shown.text = text.into();
                if !self.stop.is_stopped() {
                    shown.busy = if text.is_empty() {
                        THINKING
                    } else {
                        "Het antwoord schrijven"
                    };
                }
            });
        })
    }

    fn judge(&self, criterion: &str, text: &str) -> Result<Judgment, OllamaError> {
        let asked = JudgeQuestion::new(criterion, text);
        let messages = [
            serde_json::json!({"role": "system", "content": asked.instruction}),
            serde_json::json!({"role": "user", "content": asked.question}),
        ];
        let chat = self.chat(&messages, &[], Some(asked.format));
        let models = &self.asker.parts.models;
        let message = models.chat_with_functions(&self.url, &chat, &self.stop, &mut |_| {})?;
        JudgeQuestion::read(message["content"].as_str().unwrap_or_default())
    }

    fn evidence_text(&self, student: i64, evidence: i64) -> Option<String> {
        evidence_text(&*self.asker.parts.contents, student, evidence)
    }

    fn how_many(&self, texts: usize, best_first: bool) -> Result<usize, OllamaError> {
        if !self.stop.is_stopped() {
            self.asker.update(|shown| {
                shown.confirm = Some(texts);
                shown.best_first = best_first;
            });
        }
        let waits = |job: &mut Option<Job>| {
            let job = job.as_ref();
            job.is_some_and(|job| job.shown.confirm.is_some() && !job.stop.is_stopped())
        };
        let job = self.asker.chosen.wait_while(self.asker.job(), waits);
        let job = job.unwrap_or_else(PoisonError::into_inner);
        if self.stop.is_stopped() {
            return Err(OllamaError::stopped());
        }
        Ok(job.as_ref().map_or(texts, |job| job.limit))
    }

    fn query_vector(&self, query: &str) -> Option<(String, Vec<f32>)> {
        let parts = &self.asker.parts;
        let model = index_model(&*parts.store);
        // Without an index or its model the words still count.
        if !parts.search.has_vectors(&model).ok()? {
            return None;
        }
        let (threads, query) = (self.limits.threads, [query.to_string()]);
        let vectors = parts
            .models
            .embed(&self.url, &model, &query, threads, &self.stop);
        Some((model, vectors.ok()?.pop()?))
    }

    fn is_stopped(&self) -> bool {
        self.stop.is_stopped()
    }

    fn looks_up(&self, function: &str) {
        self.asker.update(|shown| {
            shown.busy = busy_text(function);
            shown.text.clear();
            shown.total = 0;
        });
    }

    fn looked_up(&self, step: SearchStep) {
        // A stop ends the reading without an error; then the counts are still needed.
        let is_stopped = self.stop.is_stopped();
        if !is_stopped {
            self.steps.borrow_mut().push(step);
            self.save();
        }
        self.asker.update(|shown| {
            if !is_stopped {
                shown.busy = THINKING;
                shown.total = 0;
            }
            shown.saved += 1;
        });
    }

    fn has_read(&self, read: usize, total: usize, matches: &[Match]) {
        if read == 0 {
            self.reading_since.set(Instant::now());
        } else {
            let matches = matches.iter().map(|found| FoundResult {
                number: found.number.clone(),
                fit: Some(Fit {
                    is_sure: found.is_sure,
                    quote: found.quote.clone(),
                    criterion: found.criterion.clone(),
                }),
            });
            *self.found.borrow_mut() = matches.collect();
            self.save();
        }
        self.asker.update(|shown| {
            (shown.read, shown.total) = (read, total);
            if read > 0 {
                shown.pace = self.reading_since.get().elapsed().as_secs_f64() / read as f64;
                shown.saved += 1;
            }
        });
    }
}

fn unreadable(error: StoreError) -> OllamaError {
    OllamaError {
        message: "Dit gesprek kan niet worden gelezen.".into(),
        detail: error.to_string(),
    }
}
