//! The AI overview in the window. Translated from the parts about pages in tests/test_ai_advice.py,
//! tests/test_ai_log.py and tests/test_settings_ai_section.py.

use domain::{AiStore, RECOMMENDED_MODEL};
use ollama_agent::{
    Chat, FunctionChat, InstalledModel, LanguageModels, OllamaError, PullProgress, Stop, Work,
};

use serde_json::Value;

use super::*;

/// Ollama with models, that answers right away.
#[derive(Default)]
pub struct FakeModels {
    is_running: AtomicBool,
    models: Mutex<Vec<String>>,
    /// The text for every skill. Empty is no usable answer.
    pub answer: Mutex<String>,
    asked: Mutex<Vec<Chat>>,
    /// The user clicks Stoppen while it writes this overview, counted from 1.
    pub stops_at: Mutex<Option<usize>>,
    /// The messages that it gives for a question about the data, one by one.
    pub messages: Mutex<Vec<Value>>,
}

impl LanguageModels for FakeModels {
    fn version(&self, _: &str) -> Result<String, OllamaError> {
        if self.is_running.load(Ordering::Relaxed) {
            return Ok("0.34.2".into());
        }
        Err(OllamaError::new("Ollama is niet bereikbaar"))
    }
    fn models(&self, _: &str) -> Result<Vec<InstalledModel>, OllamaError> {
        let models = self.models.lock().unwrap().clone();
        let models = models
            .into_iter()
            .map(|name| InstalledModel { name, size_gb: 7.2 });
        Ok(models.collect())
    }
    fn reads_images(&self, _: &str, _: &str) -> bool {
        false
    }
    fn pull(
        &self,
        _: &str,
        model: &str,
        _: &mut dyn FnMut(PullProgress),
    ) -> Result<(), OllamaError> {
        self.models.lock().unwrap().push(model.into());
        Ok(())
    }
    fn chat(
        &self,
        _: &str,
        chat: &Chat,
        stop: &Stop,
        _: &mut dyn FnMut(&str),
    ) -> Result<String, OllamaError> {
        if stop.is_stopped() {
            return Err(OllamaError::new("Gestopt."));
        }
        let count = {
            let mut asked = self.asked.lock().unwrap();
            asked.push(chat.clone());
            asked.len()
        };
        if self
            .stops_at
            .lock()
            .unwrap()
            .take_if(|at| *at == count)
            .is_some()
        {
            stop.stop();
            return Err(OllamaError::new("Gestopt."));
        }
        if chat.codes.is_empty() {
            return Ok("Bij **PL** kreeg Student feedback.".into());
        }
        let text = self.answer.lock().unwrap().clone();
        let skills = chat.codes.iter().filter(|_| !text.is_empty());
        let skills = skills.map(|code| format!(r#"{{"code": "{code}", "tekst": "{text}"}}"#));
        let skills: Vec<String> = skills.collect();
        Ok(format!(r#"{{"vaardigheden": [{}]}}"#, skills.join(", ")))
    }
    fn chat_with_functions(
        &self,
        _: &str,
        chat: &FunctionChat,
        stop: &Stop,
        wrote: &mut dyn FnMut(&str),
    ) -> Result<Value, OllamaError> {
        if stop.is_stopped() {
            return Err(OllamaError::new("Gestopt."));
        }
        if chat.format.is_some() {
            let text = chat.messages[1]["content"].as_str().unwrap();
            let verdict = if text.contains("cirkel van Korthagen") {
                r#"{"citaat": "cirkel van Korthagen", "uitkomst": "ja"}"#
            } else if text.contains("vijf fasen") {
                r#"{"citaat": "dit staat er niet", "uitkomst": "ja"}"#
            } else {
                r#"{"citaat": "", "uitkomst": "nee"}"#
            };
            return Ok(serde_json::json!({"role": "assistant", "content": verdict}));
        }
        let message = self.messages.lock().unwrap().remove(0);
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
        Ok(texts
            .iter()
            .map(|text| vec![1., text.len() as f32])
            .collect())
    }
    fn is_busy(&self) -> bool {
        false
    }
}

pub fn with_models(models: &[&str]) -> Arc<FakeModels> {
    let fake = FakeModels::default();
    fake.is_running.store(true, Ordering::Relaxed);
    *fake.models.lock().unwrap() = models.iter().map(|name| (*name).into()).collect();
    *fake.answer.lock().unwrap() =
        "**Wat de student deed**: Student maakte een planning voor het hele team en besprak die \
         met de opdrachtgever."
            .into();
    Arc::new(fake)
}

/// Work waits here while it is held.
#[derive(Clone, Default)]
pub struct Held(Arc<Mutex<Option<Vec<Work>>>>);

impl Held {
    pub fn hold(&self) {
        *self.0.lock().unwrap() = Some(Vec::new());
    }
    pub fn do_it(&self, cx: &mut VisualTestContext) {
        let work = self.0.lock().unwrap().take().unwrap();
        for work in work {
            work();
        }
        cx.run_until_parked();
    }
}

pub fn open_ai<'a>(
    data: &Path,
    models: Arc<FakeModels>,
    cx: &'a mut TestAppContext,
) -> (Held, &'a mut VisualTestContext) {
    let browser = Arc::new(FakeBrowser {
        works: false.into(),
        used: Mutex::default(),
        closed: Mutex::default(),
        reviews: Mutex::default(),
    });
    let held = Held::default();
    let holding = held.clone();
    let spawn = move |work: Work| {
        let work = match &mut *holding.0.lock().unwrap() {
            Some(waiting) => return waiting.push(work),
            None => work,
        };
        work();
    };
    domain::use_agent(&super::own_database(data), true).unwrap();
    let portflow = Arc::new(FakePortflow::default());
    let dashboard = Dashboard::with(data, portflow, browser, models, spawn).unwrap();
    let cx = show(dashboard, cx);
    cx.simulate_resize(size(px(1600.), px(4000.)));
    cx.run_until_parked();
    (held, cx)
}

fn open_overview(cx: &mut VisualTestContext) {
    click(cx, "Evaluaties");
    click(cx, "verzoek BD voor mij");
    click(cx, "tab AI-overzicht");
}

#[gpui::test]
fn asks_for_an_overview_and_asks_on(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    let models = with_models(&[RECOMMENDED_MODEL]);
    let (_, cx) = open_ai(data.path(), models.clone(), cx);
    open_overview(cx);
    assert!(!is_there(cx, "overzicht BD"));
    click(cx, "Wat gaat er naar het model?");
    click(cx, "Overzicht vragen");
    all_there(cx, &["overzicht BD", "Opnieuw vragen", "Vraag stellen"]);
    let asked = models.asked.lock().unwrap()[0].clone();
    assert_eq!(asked.codes, ["BD"]);
    assert!(!asked.question.contains("Lotte"));

    write_in_field_above(cx, "Vraag stellen", "Wat deed Lotte Bakker bij PL?");
    click(cx, "Vraag stellen");
    let saved = AiStore::overview(&database, 7).unwrap().unwrap();
    assert_eq!(saved.turns.len(), 1);
    assert_eq!(saved.turns[0].question, "Wat deed Lotte Bakker bij PL?");
    let asked = models.asked.lock().unwrap()[1].clone();
    assert!(!asked.question.contains("Lotte"), "{}", asked.question);

    click(cx, "Opnieuw vragen");
    let saved = AiStore::overview(&database, 7).unwrap().unwrap();
    assert!(saved.turns.is_empty(), "a new overview clears the talk");
}

#[gpui::test]
fn shows_the_progress_and_can_be_stopped(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    let (held, cx) = open_ai(data.path(), with_models(&[RECOMMENDED_MODEL]), cx);
    open_overview(cx);
    held.hold();
    click(cx, "Overzicht vragen");
    all_there(cx, &["Stoppen"]);
    assert!(!is_there(cx, "Overzicht vragen"));

    // Another page meanwhile; it goes on.
    click(cx, "terug");
    open_overview(cx);
    click(cx, "Stoppen");
    held.do_it(cx);
    all_there(cx, &["problem", "Overzicht vragen"]);
    assert!(AiStore::overview(&database, 7).unwrap().is_none());
    let log = database.log_lines().unwrap();
    let stopped = |line: &domain::LoggedLine| line.text.contains("gestopt door de gebruiker");
    assert!(log.iter().any(stopped));
}

#[gpui::test]
fn an_answer_without_use_says_so(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    let models = with_models(&[RECOMMENDED_MODEL]);
    models.answer.lock().unwrap().clear();
    let (_, cx) = open_ai(data.path(), models, cx);
    open_overview(cx);
    click(cx, "Overzicht vragen");
    all_there(cx, &["problem", "Overzicht vragen"]);
    assert!(AiStore::overview(&database, 7).unwrap().is_none());
}

#[gpui::test]
fn another_model_for_one_overview(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    let models = with_models(&[RECOMMENDED_MODEL, "gemma4:e4b"]);
    let (_, cx) = open_ai(data.path(), models, cx);
    open_overview(cx);
    click(cx, "AI");
    click(cx, "gemma4:e4b");
    click(cx, "Overzicht vragen");
    let saved = AiStore::overview(&database, 7).unwrap().unwrap();
    assert_eq!(saved.model, "gemma4:e4b");
    assert_eq!(domain::default_model(&database), RECOMMENDED_MODEL);
}

#[gpui::test]
fn without_ollama_there_is_a_way_to_the_setup(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let (_, cx) = open_ai(data.path(), Arc::default(), cx);
    open_overview(cx);
    assert!(is_there(cx, "geen AI"));
    click(cx, "AI-overzicht instellen");
    all_there(cx, &["stap 2 nu doen", "stap 3 nog niet", "Controleren"]);
    click(cx, "terug");
    assert!(is_there(cx, "Ollama niet gevonden"), "the settings");
}

#[gpui::test]
fn sets_up_ollama_step_by_step(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let models = Arc::new(FakeModels::default());
    let (_, cx) = open_ai(data.path(), models.clone(), cx);
    click(cx, "Instellingen");
    click(cx, "sectie AI-overzicht");
    click(cx, "AI-overzicht instellen");
    assert!(is_there(cx, "stap 2 nu doen"));

    models.is_running.store(true, Ordering::Relaxed);
    click(cx, "Controleren");
    all_there(cx, &["stap 2 klaar", "stap 3 nu doen"]);
    click(cx, "Model downloaden");
    all_there(cx, &["stap 3 klaar", "stap 4 nu doen"]);

    click(cx, "Proefvraag stellen");
    all_there(cx, &["problem", "stap 4 nu doen"]);
    *models.answer.lock().unwrap() =
        "Student maakte een planning voor het hele team en besprak die met de opdrachtgever."
            .into();
    click(cx, "Proefvraag stellen");
    all_there(cx, &["stap 4 klaar", "proefvraag gelukt", "AI klaar"]);
    click(cx, "Naar Evaluaties");
    assert!(!is_there(cx, "AI klaar"));
}

#[gpui::test]
fn only_an_address_on_this_laptop(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open_ai(data.path(), Arc::default(), cx);
    let database = own_database(data.path());
    click(cx, "Instellingen");
    click(cx, "sectie AI-overzicht");
    click(cx, "AI-overzicht instellen");
    click(cx, "Geavanceerd: adres van Ollama");
    write_in_field_above(cx, "Adres opslaan", ".voorbeeld.nl");
    click(cx, "Adres opslaan");
    assert!(is_there(cx, "problem"));
    assert_eq!(domain::ollama_url(&database), domain::OLLAMA_URL);
}

#[gpui::test]
fn the_instruction_can_be_changed_and_put_back(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open_ai(data.path(), Arc::default(), cx);
    let database = own_database(data.path());
    click(cx, "Instellingen");
    click(cx, "sectie AI-overzicht");
    click(cx, "AI-overzicht instellen");
    let reflecting = cx.debug_bounds("aanvulling RE").unwrap();
    let place = point(reflecting.right() - px(60.), reflecting.center().y);
    cx.simulate_click(place, Modifiers::none());
    cx.simulate_input("Let op de volgende stap.");
    click(cx, "Opdracht opslaan");
    assert!(is_there(cx, "opdracht opgeslagen"));
    let added = domain::additions(&database, &LEF);
    assert_eq!(added, [("RE", "Let op de volgende stap.".to_string())]);

    domain::save_instruction(&database, "Kort graag.").unwrap();
    click(cx, "Standaardtekst terugzetten");
    assert_eq!(
        domain::instruction(&database),
        domain::standard_instruction()
    );
    assert_eq!(domain::additions(&database, &LEF).len(), 1);
}

#[gpui::test]
fn the_settings_of_the_ai(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let models = with_models(&[RECOMMENDED_MODEL]);
    let (held, cx) = open_ai(data.path(), models, cx);
    let database = own_database(data.path());
    assert!(database.log_lines().unwrap().is_empty(), "not asked yet");
    click(cx, "Instellingen");
    click(cx, "sectie AI-overzicht");
    assert!(is_there(cx, "Ollama klaar"));

    click(cx, "Modellen downloaden");
    held.hold();
    click(cx, "Downloaden gemma4:e4b");
    assert!(is_there(cx, "downloaden"));
    held.do_it(cx);
    assert!(!is_there(cx, "Downloaden gemma4:e4b"), "it is there now");
    write_in_field_above(cx, "Ander model downloaden", "");
    click(cx, "Ander model downloaden");
    assert!(is_there(cx, "downloaden"), "not a name");

    click(cx, "De laptop ontlasten");
    click(cx, "materiaal");
    click(cx, "Weinig");
    click(cx, "Model na het overzicht uit het geheugen halen");
    let limits = domain::LaptopLimits::stored(&database, 8);
    assert_eq!(limits.material, domain::MaterialSize::Little);
    assert!(limits.unloads);
}

#[gpui::test]
fn the_log_can_be_copied_and_cleared(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open_ai(data.path(), Arc::default(), cx);
    let database = own_database(data.path());
    click(cx, "Instellingen");
    click(cx, "sectie AI-overzicht");
    // Open by itself after a failure.
    click(cx, "logboek kopiëren");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    let copied = copied.unwrap();
    assert!(copied.starts_with("Portflow coach dashboard"));
    assert!(copied.contains("Ollama: niet bereikbaar"), "{copied}");
    assert!(copied.contains("FOUT"));
    click(cx, "Logboek leegmaken");
    assert!(database.log_lines().unwrap().is_empty());
}

/// Spec 088, F1.
#[gpui::test]
fn the_agent_is_in_the_menu_when_it_is_used(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    {
        // Without Ollama: what is on can go off, but not back on.
        let (_, cx) = open_ai(data.path(), Arc::default(), cx);
        assert!(is_there(cx, "Agent"));
        click(cx, "Instellingen");
        click(cx, "sectie AI-overzicht");
        click(cx, "Agent gebruiken");
        assert!(!is_there(cx, "Agent"));
        click(cx, "Agent gebruiken");
        assert!(!is_there(cx, "Agent"));
    }
    let (_, cx) = open_ai(data.path(), with_models(&[RECOMMENDED_MODEL]), cx);
    click(cx, "Instellingen");
    click(cx, "sectie AI-overzicht");
    click(cx, "Agent gebruiken");
    assert!(!is_there(cx, "Agent"));
    click(cx, "Agent gebruiken");
    assert!(is_there(cx, "Agent"));
    assert!(domain::uses_agent(&super::own_database(data.path())));
}
