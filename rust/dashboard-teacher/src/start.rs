//! Puts the parts together: the database, Portflow, the login browser and the window.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_channel::Receiver;
use domain::{LEF, PortflowAccount, PortflowStudents, StoreError};
use gpui::App;
use jiff::Timestamp;
use local_repository::Database;
use login::{Connection, InstalledBrowsers, LoginBrowser, Parts, Work};
use remote_repository::Portflow;
use sync::Fetcher;
use ui::open_main_window;

use crate::shell::{self, Shell};

const DATABASE: &str = "dashboard.sqlite3";
/// Closing the browser takes at most this long.
const STOP_TIMEOUT: Duration = Duration::from_secs(7);

/// The data folder of the Python app. The app in Rust has a folder of its own in it.
pub fn data_folder() -> PathBuf {
    std::env::var_os("PORTFLOW_DASHBOARD_DATA").map_or_else(
        || concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").into(),
        PathBuf::from,
    )
}

pub struct Dashboard {
    store: Arc<Database>,
    portflow: Arc<dyn PortflowStudents>,
    connection: Connection,
    fetcher: Fetcher,
    changes: Receiver<()>,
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
        portflow: Arc<impl PortflowAccount + PortflowStudents + 'static>,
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
        let fetcher = Fetcher::new(sync::Parts {
            store: store.clone(),
            portflow: portflow.clone(),
            session: Arc::new(connection.clone()),
            skills: &LEF,
            now: Box::new(Timestamp::now),
            spawn: Box::new(spawn),
            on_change: Box::new(on_change),
        });
        let first = fetcher.clone();
        connection.after_connect(move || {
            first.start_first();
        });
        Ok(Self {
            store,
            portflow,
            connection,
            fetcher,
            changes,
        })
    }

    pub fn open(self, cx: &mut App) {
        let Self {
            store,
            portflow,
            connection,
            fetcher,
            changes,
        } = self;
        let stopping = connection.clone();
        cx.on_app_quit(move |_| {
            stopping.stop(STOP_TIMEOUT);
            async {}
        })
        .detach();
        shell::bind_keys(cx);
        open_main_window("Portflow coach dashboard", cx, move |window, cx| {
            connection.start_up();
            Shell::new(store, portflow, connection, fetcher, changes, window, cx)
        });
    }
}
