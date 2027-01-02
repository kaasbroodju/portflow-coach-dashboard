//! Translated from tests/test_ask_page.py, as far as it is about answering. Invented data, and a
//! fake model.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use domain::{
    AiRequest, AskingTalk, LEF, LoggedLine, RECOMMENDED_MODEL, SavedOverview, Settings, Turn,
};
use serde_json::json;

use super::super::tests::data::FakeStore as FakeSearch;
use super::*;
use crate::testing::FakeContents;
use crate::{Chat, InstalledModel, PullProgress};

#[derive(Default)]
struct FakeStore {
    settings: Mutex<HashMap<String, String>>,
    questions: Mutex<Vec<AskedQuestion>>,
    lines: Mutex<Vec<LogLine>>,
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Settings for FakeStore {
    fn setting(&self, key: &str) -> Option<String> {
        lock(&self.settings).get(key).cloned()
    }
    fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        lock(&self.settings).insert(key.into(), value.into());
        Ok(())
    }
}

impl AskingStore for FakeStore {
    fn asking_talks(&self) -> Result<Vec<AskingTalk>, StoreError> {
        unreachable!()
    }
    fn questions(&self, talk: i64) -> Result<Vec<AskedQuestion>, StoreError> {
        let questions = lock(&self.questions);
        let questions = questions.iter().filter(|question| question.talk == talk);
        Ok(questions.cloned().collect())
    }
    fn add_question(
        &self,
        talk: Option<i64>,
        question: &str,
        _: &str,
        _: Timestamp,
    ) -> Result<(i64, i64), StoreError> {
        let mut questions = lock(&self.questions);
        let id = questions.len() as i64 + 1;
        let talk = talk.unwrap_or(id);
        questions.push(AskedQuestion {
            id,
            talk,
            question: question.into(),
            state: QuestionState::Running,
            answer: String::new(),
            problem: String::new(),
            steps: Vec::new(),
            found: Vec::new(),
            proposals: Vec::new(),
        });
        Ok((talk, id))
    }
    fn save_progress(
        &self,
        question: i64,
        steps: &[SearchStep],
        found: &[FoundResult],
        _: &[ThemeProposal],
    ) -> Result<(), StoreError> {
        let mut questions = lock(&self.questions);
        let question = &mut questions[question as usize - 1];
        question.steps = steps.into();
        question.found = found.into();
        Ok(())
    }
    fn end_question(&self, question: i64, end: &QuestionEnd) -> Result<(), StoreError> {
        let mut questions = lock(&self.questions);
        let question = &mut questions[question as usize - 1];
        question.state = end.state;
        question.answer.clone_from(&end.answer);
        question.problem.clone_from(&end.problem);
        Ok(())
    }
    fn close_unfinished(&self) -> Result<(), StoreError> {
        Ok(())
    }
    fn delete_talk(&self, _: i64) -> Result<(), StoreError> {
        unreachable!()
    }
}

impl AiStore for FakeStore {
    fn ai_request(&self, _: i64) -> Result<Option<AiRequest>, StoreError> {
        unreachable!()
    }
    fn overview(&self, _: i64) -> Result<Option<SavedOverview>, StoreError> {
        unreachable!()
    }
    fn save_overview(&self, _: i64, _: &SavedOverview) -> Result<(), StoreError> {
        unreachable!()
    }
    fn add_turn(&self, _: i64, _: &Turn) -> Result<(), StoreError> {
        unreachable!()
    }
    fn log(&self, line: &LogLine) -> Result<(), StoreError> {
        lock(&self.lines).push(line.clone());
        Ok(())
    }
    fn log_lines(&self) -> Result<Vec<LoggedLine>, StoreError> {
        unreachable!()
    }
    fn clear_log(&self) -> Result<(), StoreError> {
        unreachable!()
    }
}

/// Gives these messages one by one. Every text with Korthagen fits.
#[derive(Default)]
struct FakeModels {
    is_missing: bool,
    answers: Mutex<Vec<Value>>,
    chats: Mutex<Vec<FunctionChat>>,
    judged: Mutex<usize>,
    /// Waits for a stop at this text.
    waits_at: Option<usize>,
    is_waiting: AtomicBool,
}

impl LanguageModels for FakeModels {
    fn version(&self, _: &str) -> Result<String, OllamaError> {
        unreachable!()
    }
    fn models(&self, _: &str) -> Result<Vec<InstalledModel>, OllamaError> {
        let model = InstalledModel {
            name: RECOMMENDED_MODEL.into(),
            size_gb: 7.2,
        };
        Ok(if self.is_missing { vec![] } else { vec![model] })
    }
    fn reads_images(&self, _: &str, _: &str) -> bool {
        unreachable!()
    }
    fn pull(&self, _: &str, _: &str, _: &mut dyn FnMut(PullProgress)) -> Result<(), OllamaError> {
        unreachable!()
    }
    fn chat(
        &self,
        _: &str,
        _: &Chat,
        _: &Stop,
        _: &mut dyn FnMut(&str),
    ) -> Result<String, OllamaError> {
        unreachable!()
    }
    fn chat_with_functions(
        &self,
        _: &str,
        chat: &FunctionChat,
        stop: &Stop,
        wrote: &mut dyn FnMut(&str),
    ) -> Result<Value, OllamaError> {
        if chat.format.is_some() {
            let read = {
                let mut judged = lock(&self.judged);
                *judged += 1;
                *judged
            };
            if self.waits_at == Some(read) {
                self.is_waiting.store(true, Ordering::Relaxed);
                while !stop.is_stopped() {
                    thread::sleep(Duration::from_millis(2));
                }
                return Err(OllamaError::stopped());
            }
            let text = chat.messages[1]["content"].as_str().unwrap();
            let (_, text) = text.split_once("Zelfevaluatie:\n").unwrap();
            let answer = if text.contains("Korthagen") {
                json!({"uitkomst": "ja", "citaat": "cirkel van Korthagen"})
            } else if text.contains("vijf fasen") {
                json!({"uitkomst": "ja", "citaat": "dit staat er niet"})
            } else {
                json!({"uitkomst": "nee", "citaat": ""})
            };
            return Ok(json!({"role": "assistant", "content": answer.to_string()}));
        }
        lock(&self.chats).push(chat.clone());
        let message = lock(&self.answers).remove(0);
        wrote(message["content"].as_str().unwrap());
        Ok(message)
    }
    fn embed(
        &self,
        _: &str,
        _: &str,
        texts: &[String],
        _: usize,
        _: &Stop,
    ) -> Result<Vec<Vec<f32>>, OllamaError> {
        Ok(vec![vec![1.]; texts.len()])
    }
    fn is_busy(&self) -> bool {
        false
    }
}

fn call(name: &str, values: Value) -> Value {
    let call = json!({"function": {"name": name, "arguments": values}});
    json!({"role": "assistant", "content": "", "tool_calls": [call]})
}

fn say(text: &str) -> Value {
    json!({"role": "assistant", "content": text})
}

fn judges(skill: &str) -> Value {
    let values = json!({"criterium": "gebaseerd op Korthagen", "vaardigheid": skill});
    call("beoordeel_teksten", values)
}

struct Case {
    asker: Arc<Asker>,
    store: Arc<FakeStore>,
    models: Arc<FakeModels>,
}

impl Case {
    fn with(models: FakeModels, more_texts: i64, answers: Vec<Value>) -> Self {
        let (store, models) = (Arc::new(FakeStore::default()), Arc::new(models));
        *lock(&models.answers) = answers;
        let mut search = FakeSearch::new();
        search.add_evaluations(more_texts);
        let asker = Asker::new(AskerParts {
            store: store.clone(),
            log: store.clone(),
            search: Arc::new(search),
            found_lines: Box::new(|numbers| {
                Ok(numbers
                    .iter()
                    .map(|number| format!("[{number}] x"))
                    .collect())
            }),
            contents: Arc::new(FakeContents::new()),
            models: models.clone(),
            skills: &LEF,
            cores: 8,
            spawn: Box::new(|work| {
                thread::spawn(work);
            }),
            on_change: Box::new(|| {}),
        });
        Self {
            asker: Arc::new(asker.unwrap()),
            store,
            models,
        }
    }

    fn new(answers: Vec<Value>) -> Self {
        Self::with(FakeModels::default(), 0, answers)
    }

    fn until(&self, found: impl Fn() -> bool) {
        let start = Instant::now();
        while !found() {
            assert!(start.elapsed() < Duration::from_secs(20), "it never came");
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn start(&self, question: &str, talk: Option<i64>) -> i64 {
        self.asker.start(question, talk).unwrap().unwrap()
    }

    fn last(&self) -> AskedQuestion {
        self.until(|| !self.asker.is_running());
        lock(&self.store.questions).last().cloned().unwrap()
    }

    fn until_asked(&self) {
        self.until(|| self.asker.state().unwrap().confirm.is_some());
    }
}

fn numbers(question: &AskedQuestion) -> Vec<(&str, Option<bool>)> {
    let found = question.found.iter();
    let found = found.map(|found| (&*found.number, found.fit.as_ref().map(|fit| fit.is_sure)));
    found.collect()
}

#[test]
fn a_question_with_its_steps_and_results() {
    let said = "Zie [E101-RE] en [S4]. En [E999-RE].";
    let case = Case::new(vec![
        judges("RE"),
        call("zoek_studenten", json!({"naam": "Daan"})),
        say(said),
    ]);
    case.start("Korthagen?", None);
    let question = case.last();
    assert_eq!(question.state, QuestionState::Done, "{}", question.problem);
    assert_eq!(question.answer, said);
    assert_eq!(question.steps.len(), 2);
    assert_eq!(question.steps[0].read, Some(5));
    assert_eq!(question.scope(), ["Alle 5 teksten zijn gelezen."]);
    let found = numbers(&question);
    assert!(found.contains(&("E101-RE", Some(true))));
    assert!(found.contains(&("E102-RE", Some(false))), "not literally");
    assert!(found.contains(&("S4", None)), "{found:?}");
    assert!(found.iter().all(|(number, _)| *number != "E999-RE"));

    let lines = lock(&case.store.lines);
    assert!(lines[0].text.contains("2 keer gezocht; klaar"), "{lines:?}");
    assert!(!lines[0].text.contains("Korthagen"));
}

#[test]
fn the_next_question_knows_what_was_found() {
    let case = Case::new(vec![judges("RE"), say("Twee."), say("Alleen [E101-RE].")]);
    let talk = case.start("Korthagen?", None);
    case.last();
    assert_eq!(case.start("Alleen november", Some(talk)), talk);
    let question = case.last();
    assert_eq!(numbers(&question), [("E101-RE", None)]);
    let chats = lock(&case.models.chats);
    let sent = &chats.last().unwrap().messages;
    let roles = sent.iter().map(|message| message["role"].as_str().unwrap());
    let roles: Vec<&str> = roles.collect();
    assert_eq!(roles, ["system", "user", "assistant", "user"]);
    let asked = sent[3]["content"].as_str().unwrap();
    assert!(asked.starts_with("Alleen november\n\n(Eerder in dit gesprek gevonden:\n["));
    assert!(asked.contains("[E101-RE] x"));
    assert_eq!(question.question, "Alleen november");
}

/// F7: with more than twenty texts.
#[test]
fn asks_first_with_many_texts() {
    let case = Case::with(
        FakeModels::default(),
        30,
        vec![judges("FO"), say("Klaar."), judges("FO"), say("Klaar.")],
    );
    case.start("FO?", None);
    case.until_asked();
    let state = case.asker.state().unwrap();
    assert_eq!(state.confirm, Some(30));
    assert!(
        (state.pace - 50.).abs() < f64::EPSILON,
        "nothing was measured yet"
    );
    assert_eq!(case.asker.start("Nog een", None).unwrap(), None);
    case.asker.choose(true);
    let question = case.last();
    assert_eq!(
        question.scope(),
        ["Gelezen zijn 20 van 30 teksten; de rest is niet bekeken."]
    );
    assert!(
        case.store
            .setting(PACE)
            .unwrap()
            .contains(RECOMMENDED_MODEL)
    );

    case.start("En nu alles", None);
    case.until_asked();
    case.asker.choose(false);
    assert_eq!(case.last().scope(), ["Alle 30 teksten zijn gelezen."]);
}

#[test]
fn can_be_cancelled_before_reading() {
    let case = Case::with(FakeModels::default(), 30, vec![judges("FO")]);
    case.start("FO?", None);
    case.until_asked();
    case.asker.stop();
    let question = case.last();
    assert_eq!(question.state, QuestionState::Stopped);
    assert_eq!(question.problem, "Gestopt.");
    assert_eq!(*lock(&case.models.judged), 0);
}

/// F4 and F6.
#[test]
fn stopping_keeps_what_was_found() {
    let models = FakeModels {
        waits_at: Some(5),
        ..FakeModels::default()
    };
    let case = Case::with(models, 0, vec![judges("RE")]);
    case.start("Korthagen?", None);
    case.until(|| case.models.is_waiting.load(Ordering::Relaxed));
    let state = case.asker.state().unwrap();
    assert_eq!((state.read, state.total), (4, 5));
    assert_eq!(state.busy, "Zelfevaluaties lezen");
    case.asker.stop();
    let question = case.last();
    assert_eq!(question.state, QuestionState::Stopped);
    assert_eq!(
        question.scope(),
        ["Gestopt na 4 van 5 teksten; de rest is niet bekeken."]
    );
    assert!(!question.found.is_empty());
    let lines = lock(&case.store.lines);
    assert!(lines[0].text.contains("gestopt door de gebruiker"));
}

#[test]
fn without_the_model_or_an_answer() {
    let models = FakeModels {
        is_missing: true,
        ..FakeModels::default()
    };
    let case = Case::with(models, 0, vec![]);
    case.start("Hoi", None);
    let question = case.last();
    assert_eq!(question.state, QuestionState::Failed);
    assert!(question.problem.contains("staat niet in Ollama"));

    // The fake has no message any more: a failure in the work itself.
    let case = Case::new(vec![]);
    case.start("Hoi", None);
    assert!(case.last().problem.contains("Er ging iets mis"));
    assert!(!case.asker.is_running(), "a new question can be asked");
}
