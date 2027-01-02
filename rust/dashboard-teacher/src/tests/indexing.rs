//! Making the search index, and its section in the settings (spec 088, F12, F13 and F16).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use domain::{
    AiStore, EvidenceContents, EvidenceDetail, INDEX_MODEL, IndexStore, LEF, RECOMMENDED_MODEL,
    SearchStore, Source,
};
use local_repository::SearchDatabase;
use ollama_agent::{Indexer, IndexerParts};
use serde_json::json;

use super::ai::{FakeModels, open_ai, with_models};
use super::*;

const DATA: &str = include_str!("../../../local-repository/tests/asking.sql");

/// Counts what is read.
#[derive(Default)]
struct Contents(Mutex<Vec<i64>>);

impl EvidenceContents for Contents {
    fn detail(&self, _: i64, evidence: i64) -> Result<EvidenceDetail, String> {
        self.0.lock().unwrap().push(evidence);
        Ok(EvidenceDetail {
            text: format!("<p>Inhoud {evidence} van Lina Post</p>"),
            ..EvidenceDetail::default()
        })
    }
    fn shown_file(&self, _: i64, _: i64, _: i64) -> Result<PathBuf, String> {
        unreachable!()
    }
    fn original_bytes(&self, _: i64, _: i64, _: i64) -> Result<Vec<u8>, String> {
        unreachable!()
    }
}

struct Case {
    database: Arc<Database>,
    contents: Arc<Contents>,
    fetched: Arc<Mutex<Vec<i64>>>,
    is_connected: Arc<AtomicBool>,
    indexer: Arc<Indexer>,
    _folder: TempDir,
}

impl Case {
    fn new(models: Arc<FakeModels>) -> Self {
        let folder = TempDir::new().unwrap();
        let database = own_database(folder.path());
        database.run(DATA);
        let database = Arc::new(database);
        let contents = Arc::new(Contents::default());
        let fetched = Arc::new(Mutex::new(Vec::new()));
        let is_connected = Arc::new(AtomicBool::new(true));
        let (fetching, connected) = (fetched.clone(), is_connected.clone());
        let indexer = Indexer::new(IndexerParts {
            store: database.clone(),
            log: database.clone(),
            fetch_evidence: Box::new(move |student| {
                fetching.lock().unwrap().push(student);
                Ok(())
            }),
            is_connected: Box::new(move || connected.load(Ordering::SeqCst)),
            contents: contents.clone(),
            models,
            skills: &LEF,
            cores: 4,
            spawn: Box::new(|work| work()),
            on_change: Box::new(|| {}),
        });
        Self {
            database,
            contents,
            fetched,
            is_connected,
            indexer: Arc::new(indexer),
            _folder: folder,
        }
    }

    fn index(&self, again: bool) -> Option<String> {
        self.contents.0.lock().unwrap().clear();
        self.fetched.lock().unwrap().clear();
        assert!(self.indexer.start(again));
        self.indexer.state().problem
    }

    fn search(&self) -> SearchDatabase {
        self.database.for_search().unwrap()
    }

    fn read(&self) -> Vec<i64> {
        self.contents.0.lock().unwrap().clone()
    }

    fn log(&self) -> String {
        let lines = self.database.log_lines().unwrap();
        lines.into_iter().map(|line| line.text + "\n").collect()
    }
}

#[test]
fn reads_new_evidence_once() {
    let case = Case::new(with_models(&[INDEX_MODEL]));
    assert_eq!(case.index(false), None);
    // Of Lina (reflection) and Sem (product); Noor has no assessment with that evidence.
    assert_eq!(case.read(), [501, 504]);
    assert!(case.fetched.lock().unwrap().contains(&6), "a request waits");
    let found = case.search().ranked("inhoud", None, &[Source::Evidence]);
    let found: HashSet<String> = found.unwrap().into_iter().collect();
    assert_eq!(found, HashSet::from(["B1-501".into(), "B3-504".into()]));
    let counts = case.indexer.counts().unwrap();
    assert!(counts.total > 20);
    assert_eq!(counts.ready, counts.total);

    assert_eq!(case.index(false), None);
    assert!(case.read().is_empty(), "nothing changed");
    assert_eq!(case.index(true), None);
    assert_eq!(case.read(), [501, 504], "everything again");
    let log = case.log();
    assert!(!log.contains("Lina") && !log.contains("Retro"), "{log}");
}

#[test]
fn goes_on_without_portflow() {
    let case = Case::new(with_models(&[INDEX_MODEL]));
    case.is_connected.store(false, Ordering::SeqCst);
    let problem = case.index(false).unwrap();
    assert!(problem.contains("nieuwe en gewijzigde bewijsstukken"));
    assert!(case.read().is_empty());
    assert!(case.search().has_vectors(INDEX_MODEL).unwrap());
    let problem = case.index(true).unwrap();
    assert!(problem.contains("Verbind eerst met Portflow"));
    assert!(case.search().has_vectors(INDEX_MODEL).unwrap(), "kept");
}

#[test]
fn without_the_model_only_the_words() {
    let case = Case::new(with_models(&[RECOMMENDED_MODEL]));
    let problem = case.index(false).unwrap();
    assert_eq!(
        problem,
        "Het embeddingmodel bge-m3 staat niet in Ollama. Download het eerst."
    );
    let sources = [Source::SelfEvaluation];
    let found = case.search().ranked("Korthagen", None, &sources);
    assert_eq!(found.unwrap().len(), 2);
    assert!(!case.search().has_vectors(INDEX_MODEL).unwrap());
}

#[gpui::test]
fn the_user_starts_it_in_the_settings(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = own_database(data.path());
    database.run(DATA);
    let search = database.for_search().unwrap();
    let models = with_models(&[RECOMMENDED_MODEL, INDEX_MODEL]);
    let (held, cx) = open_ai(data.path(), models, cx);
    click(cx, "Vragen");
    assert!(!search.has_vectors(INDEX_MODEL).unwrap(), "not by itself");
    click(cx, "Instellen");
    all_there(
        cx,
        &[
            "Nu indexeren",
            "Alleen nieuwe en gewijzigde teksten",
            "Helemaal opnieuw",
        ],
    );
    held.hold();
    click(cx, "Nu indexeren");
    assert!(is_there(cx, "indexeren bezig"));
    click(cx, "Stoppen");
    held.do_it(cx);
    assert!(!is_there(cx, "indexeren bezig"));
    assert_eq!(database.index_counts(INDEX_MODEL).unwrap().ready, 0);

    click(cx, "Nu indexeren");
    assert!(search.has_vectors(INDEX_MODEL).unwrap());
}

#[gpui::test]
fn downloads_the_model(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    own_database(data.path()).run(DATA);
    let (_, cx) = open_ai(data.path(), with_models(&[RECOMMENDED_MODEL]), cx);
    click(cx, "Vragen");
    click(cx, "Instellen");
    assert!(!is_there(cx, "Nu indexeren"));
    click(cx, "Embeddingmodel downloaden");
    assert!(is_there(cx, "Nu indexeren"));
}

#[gpui::test]
fn questions_find_what_is_alike(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    own_database(data.path()).run(DATA);
    let models = with_models(&[RECOMMENDED_MODEL, INDEX_MODEL]);
    let values = json!({"zoekwoorden": "bestaat nergens"});
    let call = json!({"function": {"name": "zoek_feedback", "arguments": values}});
    *models.messages.lock().unwrap() = vec![
        json!({"role": "assistant", "content": "", "tool_calls": [call]}),
        json!({"role": "assistant", "content": "Zie [F302] en [F303]."}),
    ];
    let (_, cx) = open_ai(data.path(), models, cx);
    click(cx, "Vragen");
    click(cx, "Instellen");
    click(cx, "Nu indexeren");
    click(cx, "Vragen");
    click(cx, "vraagveld");
    cx.simulate_input("Wat lijkt erop?");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(is_there(cx, "kaart 1"), "found by its meaning");
}
