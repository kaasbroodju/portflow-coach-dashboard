//! Puts the parts together: the database, Portflow, the login browser and the window.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use async_channel::Receiver;
use domain::{
    LEF, PortflowAccount, PortflowEvidence, PortflowFeedback, PortflowReviews, PortflowStudents,
    StoreError,
};
use gpui::App;
use jiff::Timestamp;
use local_repository::{Database, FileFolder};
use login::{Connection, InstalledBrowsers, LoginBrowser, Parts, Work};
use remote_repository::Portflow;
use sync::{EvidenceReader, FeedbackDesk, Fetcher};
use ui::open_main_window;

use crate::shell::{self, Shell};

const DATABASE: &str = "dashboard.sqlite3";
/// The files of students that were opened.
const FILES: &str = "bestanden";
/// Closing the browser takes at most this long.
const STOP_TIMEOUT: Duration = Duration::from_secs(7);

/// The data folder of the Python app. The app in Rust has a folder of its own in it.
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
    pub(crate) store: Arc<Database>,
    pub(crate) portflow: Arc<dyn PortflowStudents>,
    pub(crate) reviews: Arc<dyn PortflowReviews>,
    pub(crate) feedback: FeedbackDesk,
    pub(crate) connection: Connection,
    pub(crate) fetcher: Fetcher,
    pub(crate) reader: EvidenceReader,
    pub(crate) changes: Receiver<()>,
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
            spawn,
        )
    }

    pub(crate) fn with(
        data: &Path,
        portflow: Arc<impl PortflowParts + 'static>,
        browser: Arc<dyn LoginBrowser>,
        spawn: impl Fn(Work) + Clone + Send + Sync + 'static,
    ) -> Result<Self, StoreError> {
        let own = data.join("rust");
        let (python, database) = (data.join(DATABASE), own.join(DATABASE));
        if python.exists() && !database.exists() {
            Database::copy(&python, &database)?;
        }
        // One place is enough: a change that is not yet drawn tells it all.
        let (changed, changes) = async_channel::bounded(1);
        let on_change = move || {
            let _ = changed.try_send(());
        };
        let store = Arc::new(Database::open(&database)?);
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
        let fetcher = Fetcher::new(sync::Parts {
            store: store.clone(),
            portflow: portflow.clone(),
            session: Arc::new(connection.clone()),
            feedback: Box::new(move |token, now| desk.fetch(token, now)),
            skills: &LEF,
            now: Box::new(Timestamp::now),
            spawn: Box::new(spawn),
            on_change: Box::new(on_change),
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
        let first = fetcher.clone();
        connection.after_connect(move || {
            first.start_first();
        });
        Ok(Self {
            store,
            reviews: portflow.clone(),
            portflow,
            feedback,
            connection,
            fetcher,
            reader,
            changes,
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
