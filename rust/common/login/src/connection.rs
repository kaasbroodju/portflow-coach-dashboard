//! The Portflow connection: one state machine (spec 003).
//!
//! What opens a browser runs in the background; the pages only read `status()`.

#[cfg(test)]
mod tests;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use domain::{
    ConnectionStore, Ownership, PortflowAccount, PortflowIds, Session, StoreError, Token,
    TokenCheck, initials,
};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::browser::{self, Browser, CaptureRequest, Captured, LoginBrowser};
use crate::browser::{LoginError, LoginErrorKind, Window};
use crate::text::{local_time, remaining};
use crate::token::{expires_at, looks_like_token};

const REFRESH_BEFORE: SignedDuration = SignedDuration::from_hours(1); // F7
const RETRY_INTERVAL: SignedDuration = SignedDuration::from_mins(15); // F9
const VISIBLE_TIMEOUT: Duration = Duration::from_secs(300); // F4
const HEADLESS_TIMEOUT: Duration = Duration::from_secs(60); // F7
const FOLLOW_EVERY: Duration = Duration::from_secs(1);
const DEFAULT_CANVAS_URL: &str = "https://canvas.hu.nl/accounts/1/external_tools/1134";
const UNREACHABLE: &str = "Portflow is niet bereikbaar. Controleer je internetverbinding.";

/// The names of the settings in the database, the same as in the Python app.
mod setting {
    pub const CANVAS_URL: &str = "portflow_canvas_url";
    pub const ALWAYS_VISIBLE: &str = "portflow_always_visible";
    pub const PORTFOLIO_ID: &str = "portflow_portfolio_id";
    pub const USER_NAME: &str = "portflow_user_name";
    /// "<type>;<base64>" (spec 060).
    pub const USER_PICTURE: &str = "portflow_user_picture";
    pub const LAST_REFRESH: &str = "portflow_last_refresh";
    pub const LAST_REFRESH_KIND: &str = "portflow_last_refresh_kind";
    pub const KEEP_OPEN: &str = "portflow_keep_login_browser";
    pub const LOGIN_BROWSER: &str = "login_browser";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Disconnected,
    LoggingIn,
    Connected,
    Refreshing,
    NeedsLogin,
    Expired,
}

/// The colour of the dot next to the state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    Grey,
    Blue,
    Green,
    Orange,
    Red,
}

impl State {
    /// The dot, whether it pulses, and the text (F12).
    fn display(self) -> (Dot, bool, &'static str) {
        match self {
            Self::Disconnected => (Dot::Grey, false, "Niet verbonden"),
            Self::LoggingIn => (Dot::Blue, true, "Inloggen…"),
            Self::Connected => (Dot::Green, false, "Verbonden"),
            Self::Refreshing => (Dot::Green, true, "Verversen…"),
            Self::NeedsLogin => (Dot::Orange, false, "Opnieuw inloggen nodig"),
            Self::Expired => (Dot::Red, false, "Verlopen"),
        }
    }
}

/// What the pages show about the connection. It never holds the token.
#[derive(Clone, Debug)]
pub struct Status {
    pub state: State,
    pub dot: Dot,
    pub pulse: bool,
    pub label: &'static str,
    pub sub: String,
    pub busy: bool,
    pub message: Option<String>,
    pub user_name: Option<String>,
    pub user_initials: String,
    /// The name of the browser that logs in, or "browser" when there is none.
    pub browser: &'static str,
    pub portfolio_id: Option<String>,
    pub expires: Option<Timestamp>,
    /// Only for a token that is still valid.
    pub valid_until: Option<String>,
    pub remaining: Option<String>,
    pub last_refresh: Option<String>,
    pub last_refresh_kind: Option<String>,
}

pub type Work = Box<dyn FnOnce() + Send>;

/// What the connection works with; the tests put in parts of their own.
pub struct Parts {
    pub store: Arc<dyn ConnectionStore>,
    pub portflow: Arc<dyn PortflowAccount>,
    pub browser: Arc<dyn LoginBrowser>,
    /// The folder of the browser profile.
    pub profile: PathBuf,
    pub now: Box<dyn Fn() -> Timestamp + Send + Sync>,
    /// Runs work in the background.
    pub spawn: Box<dyn Fn(Work) + Send + Sync>,
    /// Called after each change, so the window can draw the new state (F14).
    pub on_change: Box<dyn Fn() + Send + Sync>,
}

struct Shared {
    state: State,
    message: Option<String>,
    token: Option<Token>,
    expires: Option<Timestamp>,
    last_automatic: Option<Timestamp>,
    busy: bool,
}

struct Inner {
    parts: Parts,
    shared: Mutex<Shared>,
    cancel: AtomicBool,
    after_connect: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

#[derive(Clone)]
pub struct Connection(Arc<Inner>);

impl Connection {
    pub fn new(parts: Parts) -> Self {
        let shared = Shared {
            state: State::Disconnected,
            message: None,
            token: None,
            expires: None,
            last_automatic: None,
            busy: false,
        };
        Self(Arc::new(Inner {
            parts,
            shared: Mutex::new(shared),
            cancel: AtomicBool::new(false),
            after_connect: OnceLock::new(),
        }))
    }

    /// Called each time that a new token is in use. Only the first call of this counts.
    pub fn after_connect(&self, action: impl Fn() + Send + Sync + 'static) {
        let _ = self.0.after_connect.set(Box::new(action));
    }

    // Actions ----------------------------------------------------------------

    /// Uses the stored token, refreshes an expired one, or else opens the login window (F6).
    pub fn start_up(&self) {
        let Some(token) = self.0.parts.store.token() else {
            return self.connect();
        };
        let expires = expires_at(&token);
        let valid = expires.is_some_and(|expires| expires > self.now());
        self.change(|shared| {
            shared.token = Some(token);
            shared.expires = expires;
            shared.state = if valid {
                State::Connected
            } else {
                State::Expired
            };
        });
        if valid {
            self.fetch_picture();
        } else {
            self.refresh(true);
        }
    }

    /// Opens the login window (F1), unless an attempt is already running (F3).
    pub fn connect(&self) {
        let Some(previous) = self.begin(State::LoggingIn) else {
            return;
        };
        self.run(
            "Inloggen",
            "handmatig",
            move |this| {
                if this.keep_open() {
                    this.capture_kept(true, true)
                } else {
                    this.capture(Window::Visible)
                }
            },
            move |shared, valid| match (valid, previous) {
                (true, State::NeedsLogin) => State::NeedsLogin,
                (true, _) => State::Connected,
                (false, _) => without_valid_token(shared),
            },
        );
    }

    /// Refreshes the token (F7, F8). Without `may_show` no window opens: a retry must not open
    /// one every 15 minutes while the user may be away (F9).
    fn refresh(&self, may_show: bool) {
        if self.begin(State::Refreshing).is_none() {
            return;
        }
        self.shared().last_automatic = Some(self.now());
        let work = move |this: &Self| {
            if this.keep_open() {
                return this.capture_kept(false, may_show);
            }
            if !this.always_visible() {
                match this.capture(Window::Headless) {
                    Err(error)
                        if !matches!(
                            error.kind,
                            LoginErrorKind::BrowserMissing | LoginErrorKind::Cancelled
                        ) => {}
                    result => return result,
                }
            }
            if !may_show {
                return Err(LoginError::new(
                    LoginErrorKind::Other,
                    "Automatisch verversen is niet gelukt. Log opnieuw in.",
                ));
            }
            this.change(|shared| shared.state = State::LoggingIn);
            this.capture(Window::Visible)
        };
        self.run("Verversen", "automatisch", work, |shared, valid| {
            if valid {
                State::NeedsLogin
            } else {
                without_valid_token(shared)
            }
        });
    }

    /// Stops a running attempt (F4).
    pub fn cancel(&self) {
        self.0.cancel.store(true, Ordering::SeqCst);
    }

    /// For when the app stops: waits a moment, so that no browser stays open.
    pub fn stop(&self, at_most: Duration) {
        self.cancel();
        let deadline = Instant::now() + at_most;
        while self.shared().busy && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        if !self.shared().busy {
            self.0.parts.browser.close();
        }
    }

    /// Shows a review of the user in the login browser (spec 074, F7, F8). Gives what to tell the
    /// user, also in the error. Takes a while, so not for the thread of the window.
    pub fn open_review(&self, ids: PortflowIds) -> Result<String, String> {
        if !self.shared().busy {
            self.0.cancel.store(false, Ordering::SeqCst);
        }
        let window = Window::Kept {
            show: true,
            may_show: true,
            old_token: None,
            on_show: &|| (),
        };
        let browser = &self.0.parts.browser;
        self.with_request(window, |request| {
            browser.open_review(request, ids)?;
            let name = request.browser.name();
            Ok(format!("Portflow is geopend in het {name}-venster."))
        })
        .inspect(|_| self.follow_review())
        .map_err(|error| error.message)
    }

    /// Until the user submitted it or closed the window.
    fn follow_review(&self) {
        let this = self.clone();
        (self.0.parts.spawn)(Box::new(move || {
            while this.0.parts.browser.idle() {
                std::thread::sleep(FOLLOW_EVERY);
            }
        }));
    }

    /// The reserve route (F5). The error is a message for the user.
    pub fn paste_token(&self, token: &str, portfolio_id: Option<&str>) -> Result<(), String> {
        let token = Token::new(token.trim());
        if !looks_like_token(&token) {
            return Err(
                "Dit lijkt geen Portflow-token te zijn. Kopieer het hele token \
                        (drie delen, gescheiden door punten)."
                    .into(),
            );
        }
        if expires_at(&token).is_some_and(|expires| expires <= self.now()) {
            return Err("Dit token is al verlopen. Haal een nieuw token op.".into());
        }
        let portflow = &self.0.parts.portflow;
        match portflow.check_token(&token) {
            TokenCheck::Accepted => {}
            TokenCheck::Unreachable => return Err(UNREACHABLE.into()),
            TokenCheck::Refused => {
                return Err("Portflow accepteert dit token niet. Haal een nieuw token op.".into());
            }
        }
        let given = portfolio_id
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(String::from);
        let Some(id) = given.or_else(|| self.setting(setting::PORTFOLIO_ID)) else {
            return Err(
                "Vul ook je eigen portfolio-id in. Je vindt het in de adresbalk van je \
                        eigen portfolio: portfolio.drieam.app/portfolio/<id>/…"
                    .into(),
            );
        };
        if !id.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err("Een portfolio-id bestaat alleen uit cijfers.".into());
        }
        match portflow.ownership(&token, &id) {
            Ownership::Own => {}
            Ownership::Unreachable => return Err(UNREACHABLE.into()),
            Ownership::OfSomeoneElse => {
                return Err(format!("Portfolio {id} is niet je eigen portfolio."));
            }
            Ownership::NotFound => {
                return Err(format!(
                    "Portfolio {id} is niet gevonden of je hebt er geen toegang toe."
                ));
            }
        }
        let captured = Captured {
            token,
            portfolio_id: Some(id),
        };
        self.apply(captured, "handmatig")
            .map_err(|_| "Het token kon niet worden bewaard.".to_string())
    }

    /// Removes the token; the browser profile stays (F11).
    pub fn disconnect(&self) -> Result<(), StoreError> {
        self.0.parts.store.delete_token()?;
        self.close_browser();
        self.change(|shared| {
            shared.token = None;
            shared.expires = None;
            shared.state = State::Disconnected;
            shared.message = None;
        });
        Ok(())
    }

    /// For when Portflow answers that the token is no longer valid (F10).
    pub fn mark_unauthorized(&self) {
        self.change(|shared| {
            if matches!(shared.state, State::Connected | State::NeedsLogin) {
                shared.state = State::Expired;
            }
        });
    }

    /// To be called about every 30 seconds: refreshes in time (F7, F9, F10).
    pub fn tick(&self) {
        self.0.parts.browser.idle();
        let now = self.now();
        let (state, due, may_retry, has_token) = {
            let shared = self.shared();
            if shared.busy {
                return;
            }
            let left = shared.expires.map(|expires| expires.duration_since(now));
            let mut state = shared.state;
            if left.is_some_and(|left| left <= SignedDuration::ZERO)
                && matches!(state, State::Connected | State::NeedsLogin)
            {
                state = State::Expired;
            }
            let last = shared.last_automatic;
            (
                state,
                left.is_some_and(|left| left <= REFRESH_BEFORE),
                last.is_none_or(|last| now.duration_since(last) >= RETRY_INTERVAL),
                shared.token.is_some(),
            )
        };
        if state == State::Expired && self.shared().state != State::Expired {
            self.change(|shared| shared.state = State::Expired);
        }
        if !may_retry {
            return;
        }
        match state {
            State::Connected if due => self.refresh(true),
            State::NeedsLogin | State::Expired
                if has_token && (self.keep_open() || !self.always_visible()) =>
            {
                self.refresh(false);
            }
            _ => {}
        }
    }

    // Reading ----------------------------------------------------------------

    pub fn installed_browsers(&self) -> Vec<Browser> {
        self.0.parts.browser.installed()
    }

    /// The browser the user chose, or None for "Automatisch" (spec 045, F1).
    pub fn chosen_browser(&self) -> Option<Browser> {
        self.setting(setting::LOGIN_BROWSER)
            .and_then(|id| Browser::from_id(&id))
    }

    /// Holds from the next login; a valid token stays valid (spec 045, F6).
    pub fn choose_browser(&self, browser: Option<Browser>) -> Result<(), StoreError> {
        let id = browser.map_or(browser::AUTOMATIC, Browser::id);
        self.0.parts.store.set_setting(setting::LOGIN_BROWSER, id)?;
        (self.0.parts.on_change)();
        Ok(())
    }

    /// Whether the login browser stays open, out of sight (spec 074, F12). On by default.
    pub fn keep_open(&self) -> bool {
        self.setting(setting::KEEP_OPEN)
            .is_none_or(|value| value == "1")
    }

    /// Turning it off closes an open browser.
    pub fn set_keep_open(&self, on: bool) -> Result<(), StoreError> {
        let value = if on { "1" } else { "0" };
        self.0.parts.store.set_setting(setting::KEEP_OPEN, value)?;
        if !on {
            self.close_browser();
        }
        (self.0.parts.on_change)();
        Ok(())
    }

    /// The page of Canvas that opens Portflow.
    pub fn canvas_url(&self) -> String {
        self.setting(setting::CANVAS_URL)
            .unwrap_or_else(|| DEFAULT_CANVAS_URL.into())
    }

    /// Only for requests to Portflow.
    pub fn token(&self) -> Option<Token> {
        let shared = self.shared();
        let usable = matches!(
            shared.state,
            State::Connected | State::Refreshing | State::NeedsLogin
        );
        shared.token.clone().filter(|_| usable)
    }

    pub fn status(&self) -> Status {
        let (now, zone) = (self.now(), TimeZone::system());
        let time = |moment| local_time(moment, now, &zone);
        let browser = self.browser().map_or("browser", Browser::name);
        let user_name = self.setting(setting::USER_NAME);
        let last_refresh = self.setting(setting::LAST_REFRESH);
        let last_refresh = last_refresh.and_then(|moment| moment.parse().ok());

        let shared = self.shared();
        let (dot, pulse, label) = shared.state.display();
        let sub = match (shared.state, shared.expires) {
            (State::LoggingIn, _) => format!("Log in in het {browser}-venster"),
            (State::Connected, Some(expires)) => format!("tot {}", time(expires)),
            (State::NeedsLogin, Some(expires)) => format!("verloopt om {}", time(expires)),
            (State::Expired, Some(expires)) => format!("sinds {}", time(expires)),
            _ => String::new(),
        };
        let valid = shared
            .expires
            .filter(|expires| *expires > now && shared.token.is_some());
        Status {
            state: shared.state,
            dot,
            pulse,
            label,
            sub,
            busy: shared.busy,
            message: shared.message.clone(),
            user_initials: initials(user_name.as_deref().unwrap_or_default()),
            user_name,
            browser,
            portfolio_id: self.setting(setting::PORTFOLIO_ID),
            expires: shared.expires,
            valid_until: valid.map(time),
            remaining: valid.map(|expires| remaining(expires, now)),
            last_refresh: last_refresh.map(time),
            last_refresh_kind: self.setting(setting::LAST_REFRESH_KIND),
        }
    }

    pub fn save_settings(&self, canvas_url: &str, always_visible: bool) -> Result<(), StoreError> {
        let url = match canvas_url.trim() {
            "" => DEFAULT_CANVAS_URL,
            url => url,
        };
        let store = &self.0.parts.store;
        store.set_setting(setting::CANVAS_URL, url)?;
        store.set_setting(
            setting::ALWAYS_VISIBLE,
            if always_visible { "1" } else { "0" },
        )
    }

    // Inside -----------------------------------------------------------------

    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.0.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut Shared)) {
        change(&mut self.shared());
        (self.0.parts.on_change)();
    }

    fn now(&self) -> Timestamp {
        (self.0.parts.now)()
    }

    fn setting(&self, key: &str) -> Option<String> {
        self.0
            .parts
            .store
            .setting(key)
            .filter(|value| !value.is_empty())
    }

    /// On by default: without a window, the refresh gets stuck on the choice of account of
    /// SURFconext (docs/architectuur.md, "Inloggen").
    fn always_visible(&self) -> bool {
        self.setting(setting::ALWAYS_VISIBLE)
            .is_none_or(|value| value == "1")
    }

    fn browser(&self) -> Result<Browser, String> {
        let choice = self.setting(setting::LOGIN_BROWSER);
        browser::choose(choice.as_deref(), &self.0.parts.browser.installed())
    }

    /// Each browser has a profile of its own; Chrome has the plain name (spec 045, F6).
    fn profile(&self, browser: Browser) -> PathBuf {
        let profile = &self.0.parts.profile;
        if browser == Browser::Chrome {
            return profile.clone();
        }
        let mut name = profile.file_name().unwrap_or_default().to_os_string();
        name.push(format!("-{}", browser.id()));
        profile.with_file_name(name)
    }

    /// Starts an attempt and gives the state before it, or None if one is already running.
    fn begin(&self, state: State) -> Option<State> {
        let previous = {
            let mut shared = self.shared();
            if shared.busy {
                return None;
            }
            shared.busy = true;
            shared.message = None;
            std::mem::replace(&mut shared.state, state)
        };
        self.0.cancel.store(false, Ordering::SeqCst);
        (self.0.parts.on_change)();
        Some(previous)
    }

    /// Runs an attempt in the background. However it ends, the app does not stay "Inloggen…".
    fn run(
        &self,
        what: &'static str,
        kind: &'static str,
        work: impl FnOnce(&Self) -> Result<Captured, LoginError> + Send + 'static,
        state_after_failure: impl FnOnce(&Shared, bool) -> State + Send + 'static,
    ) {
        let this = self.clone();
        (self.0.parts.spawn)(Box::new(move || {
            let unexpected = || format!("{what} is mislukt door een onverwachte fout.");
            let attempt = || {
                let captured = work(&this).map_err(|error| error.message)?;
                this.apply(captured, kind).map_err(|_| unexpected())
            };
            let outcome = catch_unwind(AssertUnwindSafe(attempt));
            let failure = outcome.unwrap_or_else(|_| Err(unexpected())).err();
            let now = this.now();
            this.change(|shared| {
                if let Some(message) = failure {
                    let valid = shared.token.is_some()
                        && shared.expires.is_some_and(|expires| expires > now);
                    shared.state = state_after_failure(shared, valid);
                    shared.message = Some(message);
                }
                shared.busy = false;
            });
        }));
    }

    /// In the background, because the browser may need a moment.
    fn close_browser(&self) {
        let this = self.clone();
        (self.0.parts.spawn)(Box::new(move || this.0.parts.browser.close()));
    }

    fn capture_kept(&self, show: bool, may_show: bool) -> Result<Captured, LoginError> {
        let old_token = self.shared().token.clone();
        self.capture(Window::Kept {
            show,
            may_show,
            old_token: old_token.as_ref(),
            on_show: &|| self.change(|shared| shared.state = State::LoggingIn),
        })
    }

    fn capture(&self, window: Window) -> Result<Captured, LoginError> {
        self.with_request(window, |request| self.0.parts.browser.capture(request))
    }

    fn with_request<T>(
        &self,
        window: Window,
        work: impl FnOnce(&CaptureRequest) -> Result<T, LoginError>,
    ) -> Result<T, LoginError> {
        let browser = self
            .browser()
            .map_err(|message| LoginError::new(LoginErrorKind::BrowserMissing, message))?;
        let portflow = &self.0.parts.portflow;
        work(&CaptureRequest {
            canvas_url: self.canvas_url(),
            browser,
            profile: self.profile(browser),
            window,
            timeout: match window {
                Window::Headless => HEADLESS_TIMEOUT,
                _ => VISIBLE_TIMEOUT,
            },
            validate: &|token| portflow.check_token(token) == TokenCheck::Accepted,
            cancel: &self.0.cancel,
        })
    }

    /// Stores what an attempt found; after this the app is connected.
    fn apply(&self, captured: Captured, kind: &str) -> Result<(), StoreError> {
        let Captured {
            token,
            portfolio_id,
        } = captured;
        let Parts {
            store, portflow, ..
        } = &self.0.parts;
        store.save_token(&token)?;
        if let Some(id) = portfolio_id.or_else(|| self.setting(setting::PORTFOLIO_ID)) {
            store.set_setting(setting::PORTFOLIO_ID, &id)?;
            if let Some(name) = portflow.own_name(&token, &id) {
                store.set_setting(setting::USER_NAME, &name)?;
                store.add_user_as_coach(&name)?;
            }
        }
        store.set_setting(setting::LAST_REFRESH, &self.now().to_string())?;
        store.set_setting(setting::LAST_REFRESH_KIND, kind)?;
        self.change(|shared| {
            shared.expires = expires_at(&token);
            shared.token = Some(token);
            shared.state = State::Connected;
            shared.message = None;
        });
        self.fetch_picture();
        if let Some(action) = self.0.after_connect.get() {
            action();
        }
        Ok(())
    }

    /// Again at every connection; when it fails the old one stays (spec 060, F4).
    fn fetch_picture(&self) {
        let this = self.clone();
        (self.0.parts.spawn)(Box::new(move || {
            let (store, portflow) = (&this.0.parts.store, &this.0.parts.portflow);
            let (Some(token), Some(id)) = (store.token(), this.setting(setting::PORTFOLIO_ID))
            else {
                return;
            };
            if let Some((mime, bytes)) = portflow.own_picture(&token, &id) {
                let picture = format!("{mime};{}", BASE64_STANDARD.encode(bytes));
                if store.set_setting(setting::USER_PICTURE, &picture).is_ok() {
                    this.change(|_| {});
                }
            }
        }));
    }

    /// The type and the bytes of the picture of the user.
    pub fn user_picture(&self) -> Option<(String, Vec<u8>)> {
        let picture = self.setting(setting::USER_PICTURE)?;
        let (mime, bytes) = picture.split_once(';')?;
        Some((mime.into(), BASE64_STANDARD.decode(bytes).ok()?))
    }
}

impl Session for Connection {
    fn token(&self) -> Option<Token> {
        self.token()
    }
    fn expires(&self) -> Option<Timestamp> {
        self.shared().expires
    }
    fn is_busy(&self) -> bool {
        self.shared().busy
    }
    fn user_name(&self) -> Option<String> {
        self.setting(setting::USER_NAME)
    }
    fn mark_unauthorized(&self) {
        self.mark_unauthorized();
    }
}

fn without_valid_token(shared: &Shared) -> State {
    if shared.token.is_some() {
        State::Expired
    } else {
        State::Disconnected
    }
}
