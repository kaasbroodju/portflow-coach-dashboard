//! Translated from tests/test_ai_advice.py: `TestJobsAndPage`, `TestWizard`, `TestModelChoice`,
//! `TestRestoreNames` and `TestRetryWithLess`; and from tests/test_ai_log.py; as far as they are
//! not about the page. All names are invented.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use domain::{AiRequest, LEF, LoggedLine, MaterialSize, RECOMMENDED_MODEL, SavedText, Settings};

use super::*;
use crate::FunctionChat;
use crate::testing::{FakeContents, request};

const ANSWER: &str = r#"{"vaardigheden": [{"code": "BD", "tekst": "Student deelt."},
    {"code": "PL", "tekst": "Student plant."}, {"code": "KO", "tekst": "Niet gevraagd"}]}"#;
const TOO_LARGE: &str = "Ollama gaf een fout (400): request (20950 tokens) exceeds the available \
    context size (16384 tokens).";

#[derive(Default)]
struct FakeStore {
    settings: Mutex<HashMap<String, String>>,
    overviews: Mutex<HashMap<i64, SavedOverview>>,
    lines: Mutex<Vec<LogLine>>,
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

impl AiStore for FakeStore {
    fn ai_request(&self, id: i64) -> Result<Option<AiRequest>, StoreError> {
        Ok((id == 70).then(request))
    }
    fn overview(&self, request: i64) -> Result<Option<SavedOverview>, StoreError> {
        Ok(lock(&self.overviews).get(&request).cloned())
    }
    fn save_overview(&self, request: i64, overview: &SavedOverview) -> Result<(), StoreError> {
        lock(&self.overviews).insert(request, overview.clone());
        Ok(())
    }
    fn add_turn(&self, request: i64, turn: &Turn) -> Result<(), StoreError> {
        let mut overviews = lock(&self.overviews);
        overviews
            .get_mut(&request)
            .unwrap()
            .turns
            .push(turn.clone());
        Ok(())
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

/// Gives these answers one after the other. Without one it waits for the user to stop it.
#[derive(Default)]
struct FakeModels {
    is_running: bool,
    answers: Mutex<Vec<Result<&'static str, &'static str>>>,
    chats: Mutex<Vec<(String, Chat)>>,
}

impl LanguageModels for FakeModels {
    fn version(&self, _: &str) -> Result<String, OllamaError> {
        if self.is_running {
            Ok("0.34.2".into())
        } else {
            Err(OllamaError {
                message: "Ollama is niet bereikbaar.".into(),
                detail: "Connection refused".into(),
            })
        }
    }
    fn models(&self, url: &str) -> Result<Vec<InstalledModel>, OllamaError> {
        self.version(url)?;
        Ok(vec![InstalledModel {
            name: RECOMMENDED_MODEL.into(),
            size_gb: 7.2,
        }])
    }
    fn reads_images(&self, _: &str, _: &str) -> bool {
        true
    }
    fn pull(
        &self,
        _: &str,
        model: &str,
        progress: &mut dyn FnMut(PullProgress),
    ) -> Result<(), OllamaError> {
        progress(PullProgress {
            status: "pulling".into(),
            done: 40,
            total: 100,
        });
        match model {
            "bestaat:niet" => Err(OllamaError::new("Downloaden is niet gelukt: onbekend")),
            _ => Ok(()),
        }
    }
    fn chat(
        &self,
        url: &str,
        chat: &Chat,
        stop: &Stop,
        wrote: &mut dyn FnMut(&str),
    ) -> Result<String, OllamaError> {
        lock(&self.chats).push((url.into(), chat.clone()));
        let answer = {
            let mut answers = lock(&self.answers);
            (!answers.is_empty()).then(|| answers.remove(0))
        };
        match answer {
            Some(Ok(text)) => {
                wrote(text);
                Ok(text.into())
            }
            Some(Err(problem)) => Err(OllamaError::new(problem)),
            None => {
                while !stop.is_stopped() {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(OllamaError::stopped())
            }
        }
    }
    fn chat_with_functions(
        &self,
        _: &str,
        _: &FunctionChat,
        _: &Stop,
        _: &mut dyn FnMut(&str),
    ) -> Result<Value, OllamaError> {
        unreachable!("no questions about the data here")
    }
    fn embed(
        &self,
        _: &str,
        _: &str,
        _: &[String],
        _: usize,
        _: &Stop,
    ) -> Result<Vec<Vec<f32>>, OllamaError> {
        unreachable!()
    }
    fn is_busy(&self) -> bool {
        false
    }
}

struct Set {
    agent: Arc<Agent>,
    store: Arc<FakeStore>,
    models: Arc<FakeModels>,
    changes: Receiver<()>,
}

impl Set {
    fn new(answers: &[Result<&'static str, &'static str>]) -> Self {
        let store = Arc::new(FakeStore::default());
        let models = Arc::new(FakeModels {
            is_running: true,
            answers: Mutex::new(answers.to_vec()),
            ..FakeModels::default()
        });
        let (change, changes) = channel();
        let agent = Agent::new(Parts {
            store: store.clone(),
            contents: Arc::new(FakeContents::new()),
            models: models.clone(),
            skills: &LEF,
            cores: 8,
            spawn: Box::new(|work| {
                thread::spawn(work);
            }),
            on_change: Box::new(move || {
                let _ = change.send(());
            }),
        });
        Self {
            agent: Arc::new(agent),
            store,
            models,
            changes,
        }
    }

    /// Waits until this is so.
    fn until<T>(&self, found: impl Fn() -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(found) = found() {
                return found;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "it never came");
            // Not everything that is waited for reports a change.
            let _ = self.changes.recv_timeout(Duration::from_millis(20));
        }
    }

    /// Why it ended without an answer.
    fn end(&self) -> Option<String> {
        self.until(|| match self.agent.state(70) {
            Some(AiState::Working { .. }) => None,
            Some(AiState::Ended { problem, .. }) => Some(Some(problem)),
            None => Some(None),
        })
    }

    fn overview(&self) -> SavedOverview {
        self.store.overview(70).unwrap().unwrap()
    }

    fn last_line(&self) -> LogLine {
        lock(&self.store.lines).last().unwrap().clone()
    }

    fn last_chat(&self) -> Chat {
        lock(&self.models.chats).last().unwrap().1.clone()
    }
}

#[test]
fn an_overview_is_made_and_kept_without_names() {
    let set = Set::new(&[Ok(ANSWER)]);
    assert!(set.agent.start(70, None));
    assert_eq!(set.end(), None);
    let overview = set.overview();
    let codes: Vec<&str> = overview.skills.iter().map(|skill| &*skill.code).collect();
    assert_eq!(codes, ["PL", "BD"]);
    let plans = SavedText::Overview("Student plant.".into());
    assert_eq!(overview.skills[0].text, plans);
    assert_eq!(overview.model, RECOMMENDED_MODEL);
    assert_eq!((overview.counts.evidence, overview.counts.images), (3, 1));

    let chat = set.last_chat();
    assert_eq!(Some(&chat.question), overview.prompt.as_ref());
    assert!(chat.question.contains("Student plant met @Sprintplanning"));
    assert!(
        chat.question
            .contains("[bestand plan.docx]\nPlanning sprint 3")
    );
    assert!(!chat.question.contains("Lotte"));
    assert_eq!(chat.images, [b"beeld"]);
    assert_eq!((chat.codes, chat.tokens), (vec!["PL", "BD"], 32768));

    let line = set.last_line();
    assert!(line.is_ok);
    for part in [
        "Verzoek 70: overzicht met",
        "(2 vaardigheden, 2 bewijsstukken, 1 afbeeldingen, ",
        "; 7 kernen, 32768 tokens); klaar na ",
    ] {
        assert!(line.text.contains(part), "{}", line.text);
    }
}

#[test]
fn a_question_and_its_answer() {
    let set = Set::new(&[Ok(ANSWER), Ok("Omdat Student dat zegt.")]);
    set.agent.ask(70, "Te vroeg?");
    assert!(set.end().unwrap().contains("Vraag eerst opnieuw"));
    assert!(!set.agent.ask(70, "  "));
    set.agent.start(70, None);
    set.end();
    assert!(set.agent.ask(70, " Waarom plant Lotte zo? "));
    assert_eq!(set.end(), None);
    let turn = &set.overview().turns[0];
    assert_eq!(turn.question, "Waarom plant Lotte zo?");
    assert_eq!(turn.answer, "Omdat Student dat zegt.");
    let chat = set.last_chat();
    let asked = &chat.conversation.last().unwrap().text;
    assert!(asked.ends_with("Waarom plant Student zo?"));
    assert!(chat.codes.is_empty());
    assert_eq!(set.last_line().topic, LogTopic::Question);
    // Nothing of a student.
    let lines = lock(&set.store.lines);
    for line in &*lines {
        for secret in ["Lotte", "PL & BD", "Sprintplanning", "plant"] {
            assert!(!line.text.contains(secret), "{}", line.text);
        }
    }
}

#[test]
fn the_user_stops_it() {
    let set = Set::new(&[]);
    set.agent.start(70, None);
    assert!(!set.agent.start(70, None), "it runs already");
    set.until(|| {
        let AiState::Working { work, .. } = set.agent.state(70)? else {
            panic!("it ended");
        };
        matches!(work.phase, AiPhase::Reading { .. }).then_some(())
    });
    set.agent.stop(70);
    assert_eq!(set.end().as_deref(), Some("Gestopt."));
    assert!(set.last_line().text.contains("gestopt door de gebruiker"));
    assert!(lock(&set.store.overviews).is_empty());
}

#[test]
fn an_answer_that_is_not_usable() {
    for answer in ["{}", "geen json"] {
        let set = Set::new(&[Ok(answer)]);
        set.agent.start(70, None);
        assert!(set.end().is_some());
        let line = set.last_line();
        assert!(!line.is_ok);
        assert!(
            line.text
                .contains("mislukt bij het controleren van het antwoord")
        );
    }
}

#[test]
fn a_model_or_a_request_that_is_not_there() {
    let set = Set::new(&[]);
    set.agent.start(70, Some("gemma4:e4b"));
    assert!(
        set.end()
            .unwrap()
            .contains("gemma4:e4b staat niet in Ollama")
    );
    set.agent.start(71, None);
    let problem = set.until(|| match set.agent.state(71)? {
        AiState::Ended { problem, .. } => Some(problem),
        AiState::Working { .. } => None,
    });
    assert!(problem.contains("klik eerst op Verversen"));
}

#[test]
fn once_more_with_less() {
    let set = Set::new(&[Err(TOO_LARGE), Ok(ANSWER)]);
    set.agent.start(70, None);
    assert_eq!(set.end(), None);
    assert_eq!(lock(&set.models.chats).len(), 2);
    let expected = "te veel materiaal voor het model (20950 van 16384 tokens); opnieuw met minder";
    let lines = lock(&set.store.lines);
    assert!(lines.iter().any(|line| line.text.contains(expected)));
    drop(lines);

    let set = Set::new(&[Err(TOO_LARGE), Err(TOO_LARGE)]);
    set.agent.start(70, None);
    let problem = set.end().unwrap();
    assert!(problem.contains("past niet bij de instelling Veel"));
}

#[test]
fn checks_ollama() {
    let mut set = Set::new(&[]);
    let ready = set.agent.check();
    assert!(ready.has_model());
    assert_eq!(ready.version.as_deref(), Some("0.34.2"));
    let line = set.last_line();
    assert!(line.is_ok && line.repeats);
    assert!(
        line.text
            .contains("Ollama 0.34.2 draait op http://127.0.0.1:11434")
    );
    set.agent.choose_model("gemma4:e4b").unwrap();
    assert_eq!(set.last_line().text, "Standaardmodel is nu gemma4:e4b");
    assert!(!set.agent.check().has_model());
    assert!(!set.last_line().is_ok);

    let models = Arc::new(FakeModels::default());
    let agent = Arc::get_mut(&mut set.agent).unwrap();
    agent.parts.models = models;
    let ready = set.agent.check();
    assert_eq!(ready.problem.as_deref(), Some("Ollama is niet bereikbaar."));
    let line = set.last_line();
    assert_eq!(line.detail, "Connection refused");
    assert!(
        line.text
            .starts_with("Vraag naar de versie op http://127.0.0.1:11434")
    );
}

#[test]
fn a_trial_question_is_remembered() {
    let trial =
        r#"{"vaardigheden": [{"code": "PL", "tekst": "De student plant het eigen werk."}]}"#;
    let set = Set::new(&[
        Ok(r#"{"vaardigheden": [{"code": "PL", "tekst": "PL"}]}"#),
        Ok(trial),
    ]);
    assert_eq!(set.agent.try_model().unwrap_err(), NOT_USABLE);
    assert_eq!(set.agent.trial(RECOMMENDED_MODEL), None);
    assert_eq!(set.agent.try_model(), Ok(0));
    assert_eq!(set.last_chat().tokens, TRIAL_TOKENS);
    assert_eq!(set.agent.trial(RECOMMENDED_MODEL), Some(0));
    assert_eq!(set.agent.trial("gemma4:e4b"), None);
}

#[test]
fn settings_go_along_from_the_next_question() {
    let set = Set::new(&[]);
    let problem = set
        .agent
        .choose_url("http://example.org:11434")
        .unwrap_err();
    assert!(problem.contains("op deze laptop"));
    set.agent.choose_url(" http://localhost:9999/ ").unwrap();
    let limits = LaptopLimits {
        threads: 3,
        material: MaterialSize::Normal,
        unloads: true,
        wait_minutes: 30,
    };
    set.agent.save_limits(&limits).unwrap();
    let line = set.last_line().text;
    assert!(line.contains("3 van 8 kernen, materiaal normaal"), "{line}");
    set.agent.start(70, None);
    set.until(|| (!lock(&set.models.chats).is_empty()).then_some(()));
    set.agent.stop(70);
    set.end();
    let (url, chat) = lock(&set.models.chats).pop().unwrap();
    assert_eq!(url, "http://localhost:9999");
    assert_eq!((chat.limits, chat.tokens), (limits, 16384));
}

#[test]
fn downloads_one_model_at_a_time() {
    let set = Set::new(&[]);
    assert!(!set.agent.download("geen naam"));
    let problem = set.agent.downloading().problem.unwrap();
    assert!(problem.contains("geen geldige modelnaam"));
    let ended = || {
        let download = set.agent.downloading();
        (!download.is_running).then_some(download)
    };
    assert!(set.agent.download("gemma4:e4b"));
    let download = set.until(ended);
    assert_eq!((download.progress.done, download.problem), (40, None));
    assert!(
        set.last_line()
            .text
            .starts_with("gemma4:e4b gedownload in ")
    );
    assert!(set.agent.download("bestaat:niet"));
    assert!(set.until(ended).problem.unwrap().contains("onbekend"));
    assert!(
        set.last_line()
            .text
            .contains("Downloaden van bestaat:niet mislukt")
    );
}
