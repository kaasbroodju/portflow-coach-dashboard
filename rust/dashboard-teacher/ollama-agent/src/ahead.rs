//! Does all the heavy work of the AI ahead, for instance at night (spec 090): first the search
//! index, then the overviews that are missing, then the themes. Never by itself.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use domain::{
    LogLine, LogTopic, StoreError, ThemeStore, WaitingRequest, default_model, ollama_url,
};
use jiff::Timestamp;

use crate::awake::Awake;
use crate::{Agent, Indexer, LanguageModels, Stop, ThemeChecker, Work, has_model};

/// What there is to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AheadPlan {
    /// The requests that wait for the user.
    pub requests: usize,
    /// Those without an overview.
    pub overviews: usize,
    /// The themes that are on.
    pub themes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AheadResult {
    pub what: String,
    pub is_ok: bool,
    /// For the user, or empty.
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ahead {
    pub is_running: bool,
    pub step: String,
    pub done: usize,
    /// 0 when it is not known.
    pub total: usize,
    pub results: Vec<AheadResult>,
    /// None when it did not run yet.
    pub ended: Option<Timestamp>,
    pub was_stopped: bool,
}

pub struct AheadParts {
    pub store: Arc<dyn ThemeStore + Send + Sync>,
    pub models: Arc<dyn LanguageModels>,
    pub indexer: Arc<Indexer>,
    pub agent: Arc<Agent>,
    pub checker: Arc<ThemeChecker>,
    pub keeps_awake: bool,
    /// Does work in the background.
    pub spawn: Box<dyn Fn(Work) + Send + Sync>,
    /// Tells the window that there is something new.
    pub on_change: Box<dyn Fn() + Send + Sync>,
}

pub struct AheadWorker {
    parts: AheadParts,
    state: Mutex<(Ahead, Stop)>,
}

const UNREADABLE: &str = "De gegevens van het dashboard kunnen niet worden gelezen.";

impl AheadWorker {
    pub fn new(parts: AheadParts) -> Self {
        Self {
            parts,
            state: Mutex::default(),
        }
    }

    pub fn state(&self) -> Ahead {
        self.lock().0.clone()
    }

    fn lock(&self) -> MutexGuard<'_, (Ahead, Stop)> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn plan(&self) -> Result<AheadPlan, StoreError> {
        let requests = self.parts.store.waiting_requests()?;
        let themes = self.parts.store.themes()?;
        let without = requests.iter().filter(|request| !request.has_overview);
        Ok(AheadPlan {
            requests: requests.len(),
            overviews: without.count(),
            themes: themes.iter().filter(|theme| theme.is_active).count(),
        })
    }

    /// False when it runs already.
    pub fn start(self: &Arc<Self>) -> bool {
        let stop = Stop::default();
        {
            let mut state = self.lock();
            if state.0.is_running {
                return false;
            }
            let running = Ahead {
                is_running: true,
                step: "Starten".into(),
                ..Ahead::default()
            };
            *state = (running, stop.clone());
        }
        (self.parts.on_change)();
        let worker = self.clone();
        (self.parts.spawn)(Box::new(move || worker.run(&stop)));
        true
    }

    /// Also stops what it is waiting for.
    pub fn stop(&self) {
        {
            let (state, stop) = &mut *self.lock();
            if state.is_running {
                stop.stop();
                state.step = "Stoppen".into();
            }
        }
        (self.parts.on_change)();
    }

    fn run(&self, stop: &Stop) {
        let awake = self.parts.keeps_awake.then(Awake::new);
        let worked = catch_unwind(AssertUnwindSafe(|| {
            self.index(stop);
            self.overviews(stop);
            self.themes(stop);
        }));
        drop(awake);
        if worked.is_err() {
            self.add(
                "Vooruit werken",
                Err("Er ging iets mis in het dashboard.".into()),
            );
        }
        let was_stopped = stop.is_stopped();
        let results = self.state().results;
        let worked = results.iter().filter(|result| result.is_ok).count();
        let end = if was_stopped { "Gestopt" } else { "Klaar" };
        let _ = self.parts.store.log(&LogLine {
            topic: LogTopic::Ahead,
            is_ok: worked == results.len(),
            text: format!("{end}: {worked} van {} gelukt", results.len()),
            detail: String::new(),
            repeats: false,
        });
        self.lock().0 = Ahead {
            results,
            ended: Some(Timestamp::now()),
            was_stopped,
            ..Ahead::default()
        };
        (self.parts.on_change)();
    }

    /// False when it was stopped.
    fn step(&self, stop: &Stop, step: String, done: usize, total: usize) -> bool {
        {
            let state = &mut self.lock().0;
            if stop.is_stopped() {
                return false;
            }
            (state.step, state.done, state.total) = (step, done, total);
        }
        (self.parts.on_change)();
        true
    }

    fn add(&self, what: impl Into<String>, result: Result<String, String>) {
        let is_ok = result.is_ok();
        self.lock().0.results.push(AheadResult {
            what: what.into(),
            is_ok,
            detail: result.unwrap_or_else(|problem| problem),
        });
    }

    fn index(&self, stop: &Stop) {
        if !self.step(stop, "Teksten indexeren".into(), 0, 0) {
            return;
        }
        let indexed = self.parts.indexer.index_now(stop);
        if stop.is_stopped() {
            return;
        }
        self.add(
            "Zoekindex bijwerken",
            match indexed {
                Some(indexed) => indexed.map(|()| String::new()),
                None => Err("De zoekindex werd al bijgewerkt.".into()),
            },
        );
    }

    fn waiting(&self, what: &str) -> Vec<WaitingRequest> {
        self.parts.store.waiting_requests().unwrap_or_else(|_| {
            self.add(what, Err(UNREADABLE.into()));
            Vec::new()
        })
    }

    /// A request that has an overview is left alone: the user asks for a new one.
    fn overviews(&self, stop: &Stop) {
        let mut todo = self.waiting("AI-overzichten");
        todo.retain(|request| !request.has_overview);
        if todo.is_empty() || stop.is_stopped() {
            return;
        }
        // Without the model every one of them would fail.
        let (store, models) = (&*self.parts.store, &self.parts.models);
        let model = default_model(store);
        let missing = match models.models(&ollama_url(store)) {
            Ok(installed) if has_model(&installed, &model) => None,
            Ok(_) => Some(format!("Het model {model} staat niet in Ollama.")),
            Err(error) => Some(error.message),
        };
        if let Some(missing) = missing {
            return self.add("AI-overzichten", Err(missing));
        }
        for (done, request) in todo.iter().enumerate() {
            let step = format!("AI-overzicht {} van {}", done + 1, todo.len());
            if !self.step(stop, step, done, todo.len()) {
                return;
            }
            let made = self.parts.agent.overview_now(request.id, stop);
            if stop.is_stopped() {
                return;
            }
            self.add(
                format!("AI-overzicht: {}", request.title),
                match made {
                    Some(made) => made.map(|()| String::new()),
                    None => Err("Hier liep al een overzicht.".into()),
                },
            );
        }
    }

    fn themes(&self, stop: &Stop) {
        let themes = self.parts.store.themes().unwrap_or_default();
        if !themes.iter().any(|theme| theme.is_active) || stop.is_stopped() {
            return;
        }
        let todo = self.waiting("Thema's");
        for (done, request) in todo.iter().enumerate() {
            let step = format!(
                "Thema's toetsen bij verzoek {} van {}",
                done + 1,
                todo.len()
            );
            if !self.step(stop, step, done, todo.len()) {
                return;
            }
            let checked = self.parts.checker.check_now(request.id, stop);
            if stop.is_stopped() {
                return;
            }
            let result = match checked {
                // There was nothing new to check.
                Some(Ok(0)) => continue,
                Some(Ok(count)) => Ok(format!("{count} keer getoetst")),
                Some(Err(problem)) => Err(problem),
                None => Err("Er werd al een ander verzoek getoetst.".into()),
            };
            self.add(format!("Thema's: {}", request.title), result);
        }
    }
}
