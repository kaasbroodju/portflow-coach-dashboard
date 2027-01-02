//! Puts the parts together: the database, Portflow, the login browser and the window.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use async_channel::Receiver;
use domain::{
    LEF, PortflowAccount, PortflowEvidence, PortflowFeedback, PortflowReviews, PortflowStudents,
    StoreError, found_lines,
};
use gpui::App;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use local_repository::{Database, FileFolder};
use login::{Connection, InstalledBrowsers, LoginBrowser, Parts, Work};
use ollama_agent::{
    Agent, AheadParts, AheadWorker, Asker, AskerParts, Indexer, IndexerParts, LanguageModels,
    Ollama, ThemeChecker, ThemeCheckerParts,
};
use remote_repository::Portflow;
use sync::{EvidenceReader, FeedbackDesk, Fetcher};
use ui::open_main_window;

use crate::ai_parts::AiParts;
use crate::index_settings::IndexParts;
use crate::questions_page::QuestionParts;
use crate::shell::{self, Shell};
use crate::student_table::current_period;
use crate::theme_settings::ThemeParts;

const DATABASE: &str = "dashboard.sqlite3";
/// The files of students that were opened.
const FILES: &str = "bestanden";
/// Closing the browser takes at most this long.
const STOP_TIMEOUT: Duration = Duration::from_secs(7);

/// The data folder, with the database that this app shares with the Python app. What only this app
/// has is in a folder of its own in it.
pub fn data_folder() -> PathBuf {
    std::env::var_os("PORTFLOW_DASHBOARD_DATA").map_or_else(
        || concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").into(),
        PathBuf::from,
    )
}

/// Everything that the dashboard asks from Portflow.
pub(crate) trait PortflowParts:
    PortflowAccount + PortflowEvidence + PortflowFeedback + PortflowReviews + PortflowStudents
{
}

impl<T: PortflowAccount + PortflowEvidence + PortflowFeedback + PortflowReviews + PortflowStudents>
    PortflowParts for T
{
}

pub struct Dashboard {
    /// For the window: it can hide the names of students.
    pub(crate) store: Arc<Database>,
    pub(crate) portflow: Arc<dyn PortflowStudents>,
    pub(crate) reviews: Arc<dyn PortflowReviews>,
    pub(crate) feedback: FeedbackDesk,
    pub(crate) connection: Connection,
    pub(crate) fetcher: Fetcher,
    pub(crate) reader: EvidenceReader,
    pub(crate) ai: AiParts,
    pub(crate) questions: QuestionParts,
    pub(crate) changes: Receiver<()>,
    /// Apart: a fetch round takes a step all the time, and only its button shows that.
    pub(crate) progress: Receiver<()>,
    /// Apart: while a model writes there is something new all the time.
    pub(crate) ai_changes: Receiver<()>,
}

impl Dashboard {
    pub fn load(data: &Path) -> Result<Self, StoreError> {
        let portflow = Arc::new(Portflow::new()?);
        let spawn = |work: Work| {
            std::thread::spawn(work);
        };
        Self::with(
            data,
            portflow,
            Arc::new(InstalledBrowsers::default()),
            Arc::new(Ollama),
            spawn,
        )
    }

    pub(crate) fn with(
        data: &Path,
        portflow: Arc<impl PortflowParts + 'static>,
        browser: Arc<dyn LoginBrowser>,
        models: Arc<dyn LanguageModels>,
        spawn: impl Fn(Work) + Clone + Send + Sync + 'static,
    ) -> Result<Self, StoreError> {
        let own = data.join("rust");
        // One place is enough: a change that is not yet drawn tells it all.
        let (changed, changes) = async_channel::bounded(1);
        let on_change = move || {
            let _ = changed.try_send(());
        };
        let store = Arc::new(Database::open_shared(
            &data.join(DATABASE),
            &own.join(DATABASE),
            Timestamp::now(),
        )?);
        let connection = Connection::new(Parts {
            store: store.clone(),
            portflow: portflow.clone(),
            browser,
            profile: own.join("browser-profile"),
            now: Box::new(Timestamp::now),
            spawn: Box::new(spawn.clone()),
            on_change: Box::new(on_change.clone()),
        });
        let feedback = FeedbackDesk {
            store: store.clone(),
            portflow: portflow.clone(),
            session: Arc::new(connection.clone()),
        };
        let desk = feedback.clone();
        let (stepped, progress) = async_channel::bounded(1);
        let fetcher = Fetcher::new(sync::Parts {
            store: store.clone(),
            portflow: portflow.clone(),
            session: Arc::new(connection.clone()),
            feedback: Box::new(move |token, now| desk.fetch(token, now)),
            skills: &LEF,
            now: Box::new(Timestamp::now),
            spawn: Box::new(spawn.clone()),
            on_change: Box::new(on_change),
            on_progress: Box::new(move || {
                let _ = stepped.try_send(());
            }),
        });
        let files = Arc::new(FileFolder::new(own.join(FILES)));
        if let Err(error) = files.clean_up(SystemTime::now()) {
            eprintln!("Old files could not be removed: {error}");
        }
        let reader = EvidenceReader {
            store: store.clone(),
            portflow: portflow.clone(),
            session: Arc::new(connection.clone()),
            files,
            skills: &LEF,
        };
        let (changed, ai_changes) = async_channel::bounded(1);
        let on_ai_change = move || {
            let _ = changed.try_send(());
        };
        let found = store.clone();
        let asker = Asker::new(AskerParts {
            store: store.clone(),
            log: store.clone(),
            search: Arc::new(store.for_search()?),
            found_lines: Box::new(move |numbers| {
                found_lines(&*found, &TimeZone::system(), numbers)
            }),
            contents: Arc::new(reader.clone()),
            models: models.clone(),
            skills: &LEF,
            cores: ollama_agent::cores(),
            spawn: Box::new(spawn.clone()),
            on_change: Box::new(on_ai_change.clone()),
        })?;
        let (fetching, periods, session) = (reader.clone(), store.clone(), connection.clone());
        let indexer = Indexer::new(IndexerParts {
            store: store.clone(),
            log: store.clone(),
            fetch_evidence: Box::new(move |student| {
                fetching.fetch(student, current_period(&*periods))
            }),
            is_connected: Box::new(move || session.token().is_some()),
            contents: Arc::new(reader.clone()),
            models: models.clone(),
            skills: &LEF,
            cores: ollama_agent::cores(),
            spawn: Box::new(spawn.clone()),
            on_change: Box::new(on_ai_change.clone()),
        });
        let indexer = Arc::new(indexer);
        let agent = Agent::new(ollama_agent::Parts {
            store: store.clone(),
            contents: Arc::new(reader.clone()),
            models: models.clone(),
            skills: &LEF,
            cores: ollama_agent::cores(),
            spawn: Box::new(spawn.clone()),
            on_change: Box::new(on_ai_change.clone()),
        });
        let agent = Arc::new(agent);
        let checker = Arc::new(ThemeChecker::new(ThemeCheckerParts {
            store: store.clone(),
            contents: Arc::new(reader.clone()),
            models: models.clone(),
            skills: &LEF,
            cores: ollama_agent::cores(),
            spawn: Box::new(spawn.clone()),
            on_change: Box::new(on_ai_change.clone()),
        }));
        let ahead = AheadWorker::new(AheadParts {
            store: store.clone(),
            models,
            indexer: indexer.clone(),
            agent: agent.clone(),
            checker: checker.clone(),
            keeps_awake: !cfg!(test),
            spawn: Box::new(spawn),
            on_change: Box::new(on_ai_change),
        });
        let window = Arc::new(store.for_window()?);
        let ai = AiParts {
            agent,
            themes: ThemeParts {
                checker,
                ahead: Arc::new(ahead),
                store: window.clone(),
            },
            store: window.clone(),
            names: window.clone(),
        };
        let questions = QuestionParts {
            asker: Arc::new(asker),
            agent: ai.agent.clone(),
            store: window.clone(),
            index: IndexParts {
                indexer,
                agent: ai.agent.clone(),
                store: window.clone(),
            },
        };
        let first = fetcher.clone();
        connection.after_connect(move || {
            first.start_first();
        });
        Ok(Self {
            store: window,
            reviews: portflow.clone(),
            portflow,
            feedback,
            connection,
            fetcher,
            reader,
            ai,
            questions,
            changes,
            progress,
            ai_changes,
        })
    }

    pub fn open(self, cx: &mut App) {
        let connection = self.connection.clone();
        let stopping = connection.clone();
        cx.on_app_quit(move |_| {
            stopping.stop(STOP_TIMEOUT);
            async {}
        })
        .detach();
        shell::bind_keys(cx);
        open_main_window("Portflow coach dashboard", cx, move |window, cx| {
            connection.start_up();
            Shell::new(self, window, cx)
        });
    }
}
