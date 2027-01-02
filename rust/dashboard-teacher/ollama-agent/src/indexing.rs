//! Brings the search index up to date, only when the user asks for it (spec 088, F12, F13 and
//! F16): reads the evidence in Portflow, cuts every text in pieces, and has a model make a vector
//! of each new piece.

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use domain::{
    AiStore, EvidenceContents, IndexCounts, IndexSource, IndexStore, LaptopLimits, LogLine,
    LogTopic, Period, ReadEvidence, Skill, StoreError, index_model, ollama_url, save_index_model,
    save_index_updated,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::collecting::read_evidence;
use crate::{LanguageModels, OllamaError, Stop, Work, has_model};

/// So many texts go to the model at once. They are saved together.
const BATCH: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Indexing {
    pub is_running: bool,
    pub step: &'static str,
    pub done: usize,
    /// 0 when it is not known.
    pub total: usize,
    /// Of the last time.
    pub problem: Option<String>,
}

type FetchEvidence = dyn Fn(i64) -> Result<(), String> + Send + Sync;

pub struct IndexerParts {
    pub store: Arc<dyn IndexStore + Send + Sync>,
    pub log: Arc<dyn AiStore>,
    /// Fetches the list of evidence of a student.
    pub fetch_evidence: Box<FetchEvidence>,
    /// Whether Portflow accepts the connection.
    pub is_connected: Box<dyn Fn() -> bool + Send + Sync>,
    pub contents: Arc<dyn EvidenceContents>,
    pub models: Arc<dyn LanguageModels>,
    pub skills: &'static [Skill],
    pub cores: usize,
    /// Does work in the background.
    pub spawn: Box<dyn Fn(Work) + Send + Sync>,
    /// Tells the window that there is something new.
    pub on_change: Box<dyn Fn() + Send + Sync>,
}

pub struct Indexer {
    parts: IndexerParts,
    state: Mutex<(Indexing, Stop)>,
}

fn unusable(error: StoreError) -> OllamaError {
    OllamaError {
        message: "De zoekindex kan niet worden bijgewerkt.".into(),
        detail: error.to_string(),
    }
}

impl Indexer {
    pub fn new(parts: IndexerParts) -> Self {
        Self {
            parts,
            state: Mutex::default(),
        }
    }

    pub fn state(&self) -> Indexing {
        self.lock().0.clone()
    }

    pub fn counts(&self) -> Result<IndexCounts, StoreError> {
        let store = &self.parts.store;
        store.index_counts(&index_model(&**store))
    }

    /// The next time every text goes to this model.
    pub fn choose_model(&self, model: &str) -> Result<(), StoreError> {
        save_index_model(&*self.parts.store, model)?;
        self.log(
            LogTopic::Settings,
            Ok(format!("Embeddingmodel is nu {model}")),
        );
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, (Indexing, Stop)> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn log(&self, topic: LogTopic, result: Result<String, (String, String)>) {
        let is_ok = result.is_ok();
        let (text, detail) = result.map_or_else(|problem| problem, |text| (text, String::new()));
        let _ = self.parts.log.log(&LogLine {
            topic,
            is_ok,
            text,
            detail,
            repeats: false,
        });
    }

    /// Only what is new or changed, or with `again` everything, which also reads the evidence
    /// again. False when it runs already.
    pub fn start(self: &Arc<Self>, again: bool) -> bool {
        let stop = Stop::default();
        if !self.begin(&stop) {
            return false;
        }
        let indexer = self.clone();
        (self.parts.spawn)(Box::new(move || {
            let _ = indexer.run(again, &stop);
        }));
        true
    }

    /// Only what is new or changed, and waits for it. None when it runs already.
    pub(crate) fn index_now(&self, stop: &Stop) -> Option<Result<(), String>> {
        self.begin(stop).then(|| self.run(false, stop))
    }

    fn begin(&self, stop: &Stop) -> bool {
        {
            let mut state = self.lock();
            if state.0.is_running {
                return false;
            }
            let running = Indexing {
                is_running: true,
                step: "Starten",
                ..Indexing::default()
            };
            *state = (running, stop.clone());
        }
        (self.parts.on_change)();
        true
    }

    pub fn stop(&self) {
        {
            let (state, stop) = &mut *self.lock();
            if state.is_running {
                stop.stop();
                state.step = "Stoppen";
            }
        }
        (self.parts.on_change)();
    }

    /// The error is for the user.
    fn run(&self, again: bool, stop: &Stop) -> Result<(), String> {
        let started = Instant::now();
        let round = Round {
            indexer: self,
            stop,
        };
        let made = catch_unwind(AssertUnwindSafe(|| round.index(again)));
        let made = made.unwrap_or_else(|_| {
            Err(OllamaError {
                message: "Er ging iets mis bij het indexeren.".into(),
                detail: "onverwachte fout in het dashboard".into(),
            })
        });
        let seconds = started.elapsed().as_secs();
        let model = index_model(&*self.parts.store);
        let about = format!("Indexeren met {model}");
        let result = match made {
            Ok((count, note)) => {
                let text = format!("{about}: {count} teksten omgezet in {seconds} s");
                self.log(LogTopic::Index, Ok(text));
                note.map_or(Ok(()), |note| Err(note.to_string()))
            }
            Err(_) if stop.is_stopped() => {
                self.log(
                    LogTopic::Index,
                    Ok(format!("{about}: gestopt na {seconds} s")),
                );
                Err(
                    "Gestopt. Wat al klaar was, blijft bewaard; de volgende keer gaat het verder."
                        .into(),
                )
            }
            Err(error) => {
                let text = format!("{about}: mislukt na {seconds} s: {}", error.message);
                self.log(LogTopic::Index, Err((text, error.detail)));
                Err(error.message)
            }
        };
        self.lock().0 = Indexing {
            problem: result.as_ref().err().cloned(),
            ..Indexing::default()
        };
        (self.parts.on_change)();
        result
    }
}

const NOT_CONNECTED: &str =
    "Niet verbonden met Portflow: nieuwe en gewijzigde bewijsstukken zijn niet gelezen.";

struct Round<'a> {
    indexer: &'a Indexer,
    stop: &'a Stop,
}

impl Round<'_> {
    fn step(&self, step: &'static str, done: usize, total: usize) -> Result<(), OllamaError> {
        {
            let state = &mut self.indexer.lock().0;
            if self.stop.is_stopped() {
                return Err(OllamaError::stopped());
            }
            (state.step, state.done, state.total) = (step, done, total);
        }
        (self.indexer.parts.on_change)();
        Ok(())
    }

    /// How many texts got a vector, and what could not be done.
    fn index(&self, again: bool) -> Result<(usize, Option<&'static str>), OllamaError> {
        let parts = &self.indexer.parts;
        let store = &*parts.store;
        let (url, model) = (ollama_url(store), index_model(store));
        let missing = match parts.models.models(&url) {
            Ok(models) if has_model(&models, &model) => None,
            Ok(_) => Some(OllamaError::new(format!(
                "Het embeddingmodel {model} staat niet in Ollama. Download het eerst."
            ))),
            Err(error) => Some(error),
        };
        if let Some(missing) = missing {
            // The words can be searched without a model.
            self.save_pieces(&store.index_source().map_err(unusable)?)?;
            return Err(missing);
        }
        let is_connected = (parts.is_connected)();
        if again && !is_connected {
            return Err(OllamaError::new(
                "Verbind eerst met Portflow; helemaal opnieuw leest ook de bewijsstukken opnieuw.",
            ));
        }
        let is_read = is_connected && self.read_evidence(again)?;
        self.save_pieces(&store.index_source().map_err(unusable)?)?;
        if again {
            store.forget_vectors().map_err(unusable)?;
        }
        let count = self.make_vectors(&url, &model)?;
        save_index_updated(store, Timestamp::now()).map_err(unusable)?;
        Ok((count, (!is_read).then_some(NOT_CONNECTED)))
    }

    /// False when Portflow refused the connection; what was read before stays.
    fn read_evidence(&self, again: bool) -> Result<bool, OllamaError> {
        let parts = &self.indexer.parts;
        let store = &*parts.store;
        let source = store.index_source().map_err(unusable)?;
        let students = source.to_fetch(parts.skills, again);
        for (done, student) in students.iter().enumerate() {
            self.step("Bewijsstukken ophalen", done, students.len())?;
            // One student without evidence does not stop the others.
            if (parts.fetch_evidence)(*student).is_err() && !(parts.is_connected)() {
                return Ok(false);
            }
        }
        let source = store.index_source().map_err(unusable)?;
        let wanted = source.to_read(parts.skills, Period::saved(store), &TimeZone::system());
        let read = store.read_evidence().map_err(unusable)?;
        let known: HashMap<(i64, i64), &str> = read
            .iter()
            .map(|read| ((read.student, read.evidence), &*read.version))
            .collect();
        let is_new = |(student, evidence, version): &&(i64, i64, String)| {
            again || known.get(&(*student, *evidence)) != Some(&&**version)
        };
        let todo: Vec<_> = wanted.iter().filter(is_new).collect();
        for (done, (student, evidence, version)) in todo.iter().enumerate() {
            self.step("Bewijsstukken lezen", done, todo.len())?;
            match read_evidence(&*parts.contents, *student, *evidence) {
                Ok(text) => store
                    .save_read_evidence(&ReadEvidence {
                        student: *student,
                        evidence: *evidence,
                        version: version.clone(),
                        text: text.unwrap_or_default(),
                    })
                    .map_err(unusable)?,
                Err(_) if !(parts.is_connected)() => return Ok(false),
                // The next time it tries again.
                Err(_) => {}
            }
        }
        let wanted: HashSet<(i64, i64)> = wanted
            .iter()
            .map(|(student, evidence, _)| (*student, *evidence))
            .collect();
        let gone = known.keys().filter(|key| !wanted.contains(key));
        let gone: Vec<(i64, i64)> = gone.copied().collect();
        store.forget_read_evidence(&gone).map_err(unusable)?;
        Ok(true)
    }

    fn save_pieces(&self, source: &IndexSource) -> Result<(), OllamaError> {
        self.step("Teksten bijwerken", 0, 0)?;
        let store = &self.indexer.parts.store;
        let read = store.read_evidence().map_err(unusable)?;
        let pieces = source.pieces(self.indexer.parts.skills, &read);
        store.save_pieces(&pieces).map_err(unusable)
    }

    fn make_vectors(&self, url: &str, model: &str) -> Result<usize, OllamaError> {
        let parts = &self.indexer.parts;
        let todo = parts.store.without_vector(model).map_err(unusable)?;
        let threads = LaptopLimits::stored(&*parts.store, parts.cores).threads;
        for (place, batch) in todo.chunks(BATCH).enumerate() {
            self.step("Teksten indexeren", place * BATCH, todo.len())?;
            let (ids, texts): (Vec<i64>, Vec<String>) = batch.iter().cloned().unzip();
            let vectors = parts.models.embed(url, model, &texts, threads, self.stop)?;
            let vectors: Vec<(i64, Vec<f32>)> = ids.into_iter().zip(vectors).collect();
            let saved = parts.store.save_vectors(model, &vectors);
            saved.map_err(unusable)?;
        }
        Ok(todo.len())
    }
}
