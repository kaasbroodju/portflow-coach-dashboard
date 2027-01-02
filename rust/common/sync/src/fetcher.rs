//! Starting fetch rounds, one at a time, and telling how they go.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use domain::{Fetched, PortflowStudents, Session, Skill, StudentStore, Token, moment};
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::automatic::{AutoRefresh, Clock};
use crate::progress::Progress;
use crate::round::{Round, Stop};
use crate::text;

/// The names of the settings in the database, the same as in the Python app.
pub(crate) mod setting {
    pub const LAST_FETCH: &str = "fetch_last_finished";
    /// A JSON list of names.
    pub const LAST_FAILED: &str = "fetch_last_failed";
    /// The number of students with something new; empty after a full round.
    pub const LAST_CHANGED: &str = "fetch_last_changed";
    pub const LAST_AUTOMATIC: &str = "fetch_last_automatic";
    pub const REQUESTS_FETCHED: &str = "requests_last_fetched";
    pub const PORTFOLIO_ID: &str = "portflow_portfolio_id";
}

/// Which students a round is about. New students are always added and fetched too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every student who is not hidden (spec 019, F14).
    Everyone,
    /// The students on the screen, in this order (spec 041). In the very first round: everyone.
    Screen(Vec<i64>),
}

pub type Work = Box<dyn FnOnce() + Send>;

/// The feedback requests to the user, in every round. Only an expired token stops the round.
pub type FetchMore = dyn Fn(&Token, Timestamp) -> Fetched<()> + Send + Sync;

/// What a fetcher works with; the tests put in parts of their own.
pub struct Parts {
    pub store: Arc<dyn StudentStore>,
    pub portflow: Arc<dyn PortflowStudents>,
    pub session: Arc<dyn Session>,
    pub feedback: Box<FetchMore>,
    pub skills: &'static [Skill],
    pub now: Box<dyn Fn() -> Timestamp + Send + Sync>,
    /// Runs work in the background.
    pub spawn: Box<dyn Fn(Work) + Send + Sync>,
    /// Called after each change, so the window can draw it.
    pub on_change: Box<dyn Fn() + Send + Sync>,
    /// Called after each step of a round. Apart, because drawing it takes no data.
    pub on_progress: Box<dyn Fn() + Send + Sync>,
}

/// What the window shows about fetching.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub running: bool,
    pub text: String,
    /// When the last round was, in short; empty when there was none.
    pub moment: String,
    /// The students who could not be fetched in the last round.
    pub failed: Vec<String>,
    pub can_start: bool,
    /// How far the round is, and the number of students it fetched.
    pub percent: u8,
    pub fetched: usize,
}

#[derive(Debug)]
struct Shared {
    running: bool,
    progress: Progress,
    stopped_by_error: bool,
    clock: Clock,
}

struct Inner {
    parts: Parts,
    shared: Mutex<Shared>,
}

#[derive(Clone)]
pub struct Fetcher(Arc<Inner>);

impl Fetcher {
    pub fn new(parts: Parts) -> Self {
        let shared = Shared {
            running: false,
            progress: Progress::default(),
            stopped_by_error: false,
            clock: Clock::new((parts.now)()),
        };
        Self(Arc::new(Inner {
            parts,
            shared: Mutex::new(shared),
        }))
    }

    /// Starts a round by hand. With `full` nobody is skipped (spec 047, F4). Gives false when
    /// a round is running, or without a connection.
    pub fn start(&self, scope: Scope, full: bool) -> bool {
        self.begin(scope, full, false)
    }

    /// For right after connecting: only the very first round starts by itself (spec 019, F2).
    pub fn start_first(&self) -> bool {
        self.last_fetch().is_none() && self.start(Scope::Everyone, false)
    }

    /// To be called about every 30 seconds (spec 063). Asks for the scope only when it is time.
    pub fn tick(&self, scope: impl FnOnce() -> Scope) -> bool {
        let now = self.now();
        self.shared().clock.note_check(now);
        self.is_due(now) && self.begin(scope(), false, true)
    }

    fn is_due(&self, now: Timestamp) -> bool {
        let Parts { store, session, .. } = &self.0.parts;
        let setting = AutoRefresh::load(&**store);
        // Without a valid token a login window would open (F10).
        let is_valid = session.token().is_some()
            && session.expires().is_none_or(|expires| expires > now)
            && !session.is_busy();
        let Some(last) = self.last_fetch().filter(|_| setting.on && is_valid) else {
            return false;
        };
        let shared = self.shared();
        !shared.running && shared.clock.is_due(last, setting.minutes, now)
    }

    fn begin(&self, scope: Scope, full: bool, automatic: bool) -> bool {
        let Some(token) = self.0.parts.session.token() else {
            return false;
        };
        let now = self.now();
        {
            let mut shared = self.shared();
            if shared.running {
                return false;
            }
            shared.running = true;
            shared.progress = Progress::default();
            shared.stopped_by_error = false;
            shared.clock.last_start = Some(now);
        }
        let this = self.clone();
        (self.0.parts.spawn)(Box::new(move || {
            let progress = |step| {
                this.shared().progress.take(step);
                (this.0.parts.on_progress)();
            };
            let round = Round {
                parts: &this.0.parts,
                token: &token,
                full,
                progress: &progress,
            };
            let outcome = catch_unwind(AssertUnwindSafe(|| round.run(&scope, automatic)));
            let by_error = match outcome {
                Ok(Ok(())) => false,
                Ok(Err(Stop::Unauthorized)) => {
                    this.0.parts.session.mark_unauthorized(); // F11: everything stays
                    false
                }
                Ok(Err(Stop::Store(error))) => {
                    eprintln!("The fetch round stopped: {error}");
                    true
                }
                Err(_) => true,
            };
            this.change(|shared| {
                shared.running = false;
                shared.stopped_by_error = by_error;
            });
        }));
        (self.0.parts.on_change)();
        true
    }

    /// While a round runs this reads nothing from the database: the round is writing in it, and
    /// the window would have to wait.
    pub fn status(&self) -> Status {
        {
            let shared = self.shared();
            if shared.running {
                return Status {
                    running: true,
                    text: shared.progress.text(),
                    moment: String::new(),
                    failed: Vec::new(),
                    can_start: false,
                    percent: shared.progress.percent(),
                    fetched: shared.progress.fetched(),
                };
            }
        }
        let store = &self.0.parts.store;
        let failed = store.setting(setting::LAST_FAILED);
        let failed = failed.and_then(|names| serde_json::from_str(&names).ok());
        let mut failed: Vec<String> = failed.unwrap_or_default();
        let last = self.last_fetch();
        let can_start = self.0.parts.session.token().is_some();
        if self.shared().stopped_by_error {
            failed.push("(onverwachte fout)".into());
        }
        let mut text = text::updated(last, self.now(), &TimeZone::system());
        let changed = store.setting(setting::LAST_CHANGED).unwrap_or_default();
        match changed.as_str() {
            _ if last.is_none() => {}
            "" => {}
            "0" => text += " · niets nieuw",
            changed => text += &format!(" · {changed} nieuw"),
        }
        let automatic = store.setting(setting::LAST_AUTOMATIC);
        if last.is_some() && automatic.as_deref() == Some("1") {
            text += " · automatisch";
        }
        Status {
            running: false,
            text,
            moment: text::moment(last, self.now(), &TimeZone::system()),
            failed,
            can_start,
            percent: 0,
            fetched: 0,
        }
    }

    fn last_fetch(&self) -> Option<Timestamp> {
        let last = self.0.parts.store.setting(setting::LAST_FETCH)?;
        moment(&last)
    }

    fn now(&self) -> Timestamp {
        (self.0.parts.now)()
    }

    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.0.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut Shared)) {
        change(&mut self.shared());
        (self.0.parts.on_change)();
    }
}
