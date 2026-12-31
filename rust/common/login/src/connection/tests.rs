//! Translated from tests/test_portflow.py and tests/test_browsers.py. No real browser or Portflow.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc;

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use domain::{Ownership, Settings, StoreError, TokenCheck};
use jiff::ToSpan;

use super::*;

const PORTFOLIO: &str = "23588";

fn start() -> Timestamp {
    "2026-11-09T12:00:00Z".parse().unwrap()
}

/// A fake token (not signed) with only an expiry.
fn make_token(expires: Timestamp) -> Token {
    let part = |json: String| BASE64_URL_SAFE_NO_PAD.encode(json);
    let head = part(r#"{"alg":"none"}"#.into());
    let body = part(format!(r#"{{"exp":{},"sub":1}}"#, expires.as_second()));
    Token::new(format!("{head}.{body}.signature"))
}

#[derive(Default)]
struct FakeStore {
    settings: Mutex<HashMap<String, String>>,
    coaches: Mutex<Vec<String>>,
    broken: AtomicBool,
}

impl Settings for FakeStore {
    fn setting(&self, key: &str) -> Option<String> {
        self.settings.lock().unwrap().get(key).cloned()
    }
    fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        if self.broken.load(Ordering::SeqCst) {
            return Err("disk full".into());
        }
        let mut settings = self.settings.lock().unwrap();
        settings.insert(key.into(), value.into());
        Ok(())
    }
}

impl ConnectionStore for FakeStore {
    fn token(&self) -> Option<Token> {
        self.setting("portflow_token").map(Token::new)
    }
    fn save_token(&self, token: &Token) -> Result<(), StoreError> {
        self.set_setting("portflow_token", token.expose())
    }
    fn delete_token(&self) -> Result<(), StoreError> {
        self.settings.lock().unwrap().remove("portflow_token");
        Ok(())
    }
    fn add_user_as_coach(&self, name: &str) -> Result<(), StoreError> {
        self.coaches.lock().unwrap().push(name.into());
        Ok(())
    }
}

#[derive(Default)]
struct FakePortflow {
    valid: Mutex<HashSet<String>>,
    unreachable: AtomicBool,
    picture: Mutex<Option<(String, Vec<u8>)>>,
}

impl PortflowAccount for FakePortflow {
    fn check_token(&self, token: &Token) -> TokenCheck {
        if self.unreachable.load(Ordering::SeqCst) {
            TokenCheck::Unreachable
        } else if self.valid.lock().unwrap().contains(token.expose()) {
            TokenCheck::Accepted
        } else {
            TokenCheck::Refused
        }
    }
    fn own_name(&self, _: &Token, _: &str) -> Option<String> {
        Some("Anna van der Berg".into())
    }
    fn own_picture(&self, _: &Token, _: &str) -> Option<(String, Vec<u8>)> {
        self.picture.lock().unwrap().clone()
    }
    fn ownership(&self, _: &Token, portfolio_id: &str) -> Ownership {
        if portfolio_id == PORTFOLIO {
            Ownership::Own
        } else {
            Ownership::OfSomeoneElse
        }
    }
}

#[derive(Default)]
struct FakeBrowser {
    installed: Mutex<Vec<Browser>>,
    script: Mutex<VecDeque<Result<Captured, LoginError>>>,
    calls: Mutex<Vec<&'static str>>,
    profiles: Mutex<Vec<(Browser, String)>>,
    urls: Mutex<Vec<String>>,
    /// Of the last attempt in a browser that stays open.
    old_token: Mutex<Option<String>>,
    /// Waits for this before it answers.
    release: Mutex<Option<mpsc::Receiver<()>>>,
}

impl LoginBrowser for FakeBrowser {
    fn installed(&self) -> Vec<Browser> {
        self.installed.lock().unwrap().clone()
    }
    fn capture(&self, request: &CaptureRequest) -> Result<Captured, LoginError> {
        let call = match request.window {
            Window::Headless => "headless",
            Window::Visible => "visible",
            Window::Kept { show: true, .. } => "kept, shown",
            Window::Kept {
                may_show: true,
                on_show,
                ..
            } => {
                on_show();
                "kept, unseen"
            }
            Window::Kept { .. } => "kept, never shown",
        };
        if let Window::Kept { old_token, .. } = request.window {
            let old_token = old_token.map(|token| token.expose().to_string());
            *self.old_token.lock().unwrap() = old_token;
        }
        self.calls.lock().unwrap().push(call);
        self.urls.lock().unwrap().push(request.canvas_url.clone());
        let profile = request.profile.file_name().unwrap().to_str().unwrap();
        let mut profiles = self.profiles.lock().unwrap();
        profiles.push((request.browser, profile.into()));
        drop(profiles);
        if let Some(release) = self.release.lock().unwrap().take() {
            release.recv().unwrap();
        }
        let outcome = self.script.lock().unwrap().pop_front();
        let outcome = outcome.expect("the browser was not expected to open");
        if let Ok(captured) = &outcome {
            assert!((request.validate)(&captured.token));
        }
        outcome
    }
    fn open_review(&self, request: &CaptureRequest, ids: PortflowIds) -> Result<(), LoginError> {
        assert!(matches!(request.window, Window::Kept { show: true, .. }));
        self.calls.lock().unwrap().push("review");
        if ids.invitation == 555 {
            return Ok(());
        }
        Err(LoginError::new(LoginErrorKind::Other, "Het lukte niet."))
    }
    fn idle(&self) -> bool {
        false
    }
    fn close(&self) {
        self.calls.lock().unwrap().push("close");
    }
}

struct Setup {
    store: Arc<FakeStore>,
    portflow: Arc<FakePortflow>,
    browser: Arc<FakeBrowser>,
    clock: Arc<Mutex<Timestamp>>,
    connection: Connection,
}

impl Setup {
    fn new() -> Self {
        Self::with_spawn(|work| work())
    }

    fn with_spawn(spawn: impl Fn(Work) + Send + Sync + 'static) -> Self {
        let store = Arc::new(FakeStore::default());
        let portflow = Arc::new(FakePortflow::default());
        let browser = Arc::new(FakeBrowser::default());
        *browser.installed.lock().unwrap() = vec![Browser::Chrome];
        let clock = Arc::new(Mutex::new(start()));
        let now = clock.clone();
        let connection = Connection::new(Parts {
            store: store.clone(),
            portflow: portflow.clone(),
            browser: browser.clone(),
            profile: "data/browser-profile".into(),
            now: Box::new(move || *now.lock().unwrap()),
            spawn: Box::new(spawn),
            on_change: Box::new(|| ()),
        });
        // As in most of the Python tests; the browser that stays open has tests of its own.
        store
            .set_setting("portflow_keep_login_browser", "0")
            .unwrap();
        Self {
            store,
            portflow,
            browser,
            clock,
            connection,
        }
    }

    fn now(&self) -> Timestamp {
        *self.clock.lock().unwrap()
    }

    fn pass(&self, minutes: i64) {
        *self.clock.lock().unwrap() += minutes.minutes();
    }

    fn fresh_token(&self, minutes: i64) -> Token {
        let token = make_token(self.now() + minutes.minutes());
        let mut valid = self.portflow.valid.lock().unwrap();
        valid.insert(token.expose().into());
        token
    }

    fn succeeds(&self) {
        let token = self.fresh_token(8 * 60);
        let captured = Captured {
            token,
            portfolio_id: Some(PORTFOLIO.into()),
        };
        self.browser.script.lock().unwrap().push_back(Ok(captured));
    }

    fn fails(&self, kind: LoginErrorKind) {
        let error = LoginError::new(kind, "Inloggen is niet afgerond.");
        self.browser.script.lock().unwrap().push_back(Err(error));
    }

    fn connected(&self, minutes: i64) {
        self.store.save_token(&self.fresh_token(minutes)).unwrap();
        self.connection.start_up();
        assert_eq!(self.state(), State::Connected);
    }

    fn headless_first(&self) {
        self.connection.save_settings("", false).unwrap();
    }

    fn state(&self) -> State {
        self.connection.status().state
    }

    fn message(&self) -> String {
        self.connection.status().message.unwrap_or_default()
    }

    fn calls(&self) -> Vec<&'static str> {
        self.browser.calls.lock().unwrap().clone()
    }
}

// Connecting -----------------------------------------------------------------

#[test]
fn connect_saves_token_name_and_coach() {
    let setup = Setup::new();
    setup.succeeds();
    setup.connection.connect();
    assert_eq!(setup.state(), State::Connected);
    assert_eq!(setup.calls(), ["visible"]);
    assert!(setup.store.token().is_some());
    let status = setup.connection.status();
    assert_eq!(status.user_name.as_deref(), Some("Anna van der Berg"));
    assert_eq!(status.last_refresh_kind.as_deref(), Some("handmatig"));
    assert_eq!(*setup.store.coaches.lock().unwrap(), ["Anna van der Berg"]);
}

/// Spec 060, F3, F4.
#[test]
fn keeps_the_picture_when_there_is_no_new_one() {
    let setup = Setup::new();
    let shows = |mime: &str, bytes: &[u8]| Some((mime.to_string(), bytes.to_vec()));
    let first = shows("image/png", b"\x89PNG-eerste");
    let steps = [
        (first.clone(), first),
        (shows("image/jpeg", b"nieuw"), shows("image/jpeg", b"nieuw")),
        (None, shows("image/jpeg", b"nieuw")),
    ];
    assert_eq!(setup.connection.user_picture(), None);
    for (in_portflow, expected) in steps {
        *setup.portflow.picture.lock().unwrap() = in_portflow;
        setup.succeeds();
        setup.connection.connect();
        assert_eq!(setup.connection.user_picture(), expected);
    }
}

#[test]
fn fetches_the_picture_at_the_start_too() {
    let setup = Setup::new();
    let picture = Some(("image/png".to_string(), b"start".to_vec()));
    *setup.portflow.picture.lock().unwrap() = picture.clone();
    setup
        .store
        .set_setting(setting::PORTFOLIO_ID, PORTFOLIO)
        .unwrap();
    setup.connected(60);
    assert_eq!(setup.connection.user_picture(), picture);
}

#[test]
fn only_one_attempt_at_a_time() {
    let threads = Arc::new(Mutex::new(Vec::new()));
    let started = threads.clone();
    let setup = Setup::with_spawn(move |work| {
        started.lock().unwrap().push(std::thread::spawn(work));
    });
    let (release, wait) = mpsc::channel();
    *setup.browser.release.lock().unwrap() = Some(wait);
    setup.succeeds();
    setup.connection.connect();
    assert_eq!(setup.state(), State::LoggingIn);
    setup.connection.connect(); // ignored
    assert_eq!(threads.lock().unwrap().len(), 1);
    release.send(()).unwrap();
    let thread = threads.lock().unwrap().pop().unwrap();
    thread.join().unwrap();
    assert_eq!(setup.state(), State::Connected);
}

#[test]
fn closed_window_returns_to_previous_state() {
    let setup = Setup::new();
    setup.fails(LoginErrorKind::Closed);
    setup.connection.connect();
    assert_eq!(setup.state(), State::Disconnected);
    assert!(setup.message().contains("niet afgerond"));
}

#[test]
fn an_unexpected_error_does_not_leave_the_app_logging_in() {
    let setup = Setup::new(); // the browser has no answer, so it panics
    setup.connection.connect();
    assert_eq!(setup.state(), State::Disconnected);
    assert!(!setup.connection.status().busy);
    assert!(setup.message().contains("onverwachte fout"));

    setup.store.broken.store(true, Ordering::SeqCst);
    setup.succeeds();
    setup.connection.connect();
    assert_eq!(setup.state(), State::Disconnected);
    assert!(setup.message().contains("onverwachte fout"));
}

#[test]
fn tells_when_something_changed() {
    let setup = Setup::new();
    let changes = Arc::new(Mutex::new(0));
    let count = changes.clone();
    let connection = Connection::new(Parts {
        store: setup.store.clone(),
        portflow: setup.portflow.clone(),
        browser: setup.browser.clone(),
        profile: "data/browser-profile".into(),
        now: Box::new(start),
        spawn: Box::new(|work| work()),
        on_change: Box::new(move || *count.lock().unwrap() += 1),
    });
    setup.succeeds();
    connection.connect();
    assert!(
        *changes.lock().unwrap() >= 2,
        "for logging in and for connected"
    );
}

// Pasting a token ------------------------------------------------------------

#[test]
fn paste_valid_token() {
    let setup = Setup::new();
    let token = setup.fresh_token(8 * 60);
    let pasted = format!("  {}\n", token.expose());
    assert_eq!(
        setup.connection.paste_token(&pasted, Some(PORTFOLIO)),
        Ok(())
    );
    assert_eq!(setup.state(), State::Connected);
}

#[test]
fn paste_rejections() {
    let setup = Setup::new();
    let paste = |token: &Token, id| {
        setup
            .connection
            .paste_token(token.expose(), id)
            .unwrap_err()
    };
    assert!(paste(&Token::new("rommel"), None).contains("geen Portflow-token"));
    let expired = make_token(start() - 1.minute());
    assert!(paste(&expired, Some(PORTFOLIO)).contains("verlopen"));
    let unknown = make_token(start() + 9.hours());
    assert!(paste(&unknown, Some(PORTFOLIO)).contains("accepteert"));
    let valid = setup.fresh_token(8 * 60);
    assert!(paste(&valid, None).contains("portfolio-id"));
    assert!(paste(&valid, Some("999")).contains("eigen portfolio"));
    assert!(paste(&valid, Some("1/../2")).contains("alleen uit cijfers"));
    setup.portflow.unreachable.store(true, Ordering::SeqCst);
    assert!(paste(&valid, Some(PORTFOLIO)).contains("niet bereikbaar"));
    assert_eq!(setup.state(), State::Disconnected);
}

#[test]
fn known_portfolio_id_is_reused() {
    let setup = Setup::new();
    setup
        .store
        .set_setting("portflow_portfolio_id", PORTFOLIO)
        .unwrap();
    let token = setup.fresh_token(8 * 60);
    assert_eq!(setup.connection.paste_token(token.expose(), None), Ok(()));
}

// Starting up ----------------------------------------------------------------

#[test]
fn valid_token_connects_without_window() {
    let setup = Setup::new();
    setup.connected(8 * 60);
    assert!(setup.calls().is_empty());
}

#[test]
fn no_token_opens_login_window() {
    let setup = Setup::new();
    setup.succeeds();
    setup.connection.start_up();
    assert_eq!(setup.calls(), ["visible"]);
    assert_eq!(setup.state(), State::Connected);
}

#[test]
fn expired_token_refreshes_first() {
    let setup = Setup::new();
    setup
        .store
        .save_token(&make_token(start() - 1.hour()))
        .unwrap();
    setup.succeeds();
    setup.connection.start_up();
    assert_eq!(setup.calls(), ["visible"]); // a visible refresh is the default
    assert_eq!(setup.state(), State::Connected);
}

// Refreshing -----------------------------------------------------------------

#[test]
fn refresh_one_hour_before_expiry() {
    let setup = Setup::new();
    setup.headless_first();
    setup.connected(8 * 60);
    setup.connection.tick();
    assert!(setup.calls().is_empty());
    setup.pass(7 * 60 + 1);
    setup.succeeds();
    setup.connection.tick();
    assert_eq!(setup.calls(), ["headless"]);
    let status = setup.connection.status();
    assert_eq!(status.state, State::Connected);
    assert_eq!(status.expires, Some(setup.now() + 8.hours()));
    assert_eq!(status.last_refresh_kind.as_deref(), Some("automatisch"));
}

#[test]
fn visible_by_default() {
    let setup = Setup::new();
    setup.connected(30);
    setup.succeeds();
    setup.connection.tick();
    assert_eq!(setup.calls(), ["visible"]);
}

#[test]
fn visible_fallback_when_headless_fails() {
    let setup = Setup::new();
    setup.headless_first();
    setup.connected(30);
    setup.fails(LoginErrorKind::Closed);
    setup.succeeds();
    setup.connection.tick();
    assert_eq!(setup.calls(), ["headless", "visible"]);
    assert_eq!(setup.state(), State::Connected);
}

#[test]
fn a_cancelled_refresh_opens_no_window() {
    let setup = Setup::new();
    setup.headless_first();
    setup.connected(30);
    setup.fails(LoginErrorKind::Cancelled);
    setup.connection.tick();
    assert_eq!(setup.calls(), ["headless"]);
}

#[test]
fn always_visible_skips_headless_and_uses_the_canvas_address() {
    let setup = Setup::new();
    let saved = setup
        .connection
        .save_settings("https://canvas.example/tool", true);
    saved.unwrap();
    setup.connected(30);
    setup.succeeds();
    setup.connection.tick();
    assert_eq!(setup.calls(), ["visible"]);
    assert_eq!(
        *setup.browser.urls.lock().unwrap(),
        ["https://canvas.example/tool"]
    );
}

#[test]
fn no_automatic_windows_after_failure() {
    let setup = Setup::new();
    setup.connected(30);
    setup.fails(LoginErrorKind::Closed);
    setup.connection.tick();
    assert_eq!(setup.state(), State::NeedsLogin);
    setup.pass(20);
    setup.connection.tick();
    assert_eq!(setup.calls(), ["visible"]); // no new window; the user clicks
}

#[test]
fn needs_login_and_retry_interval() {
    let setup = Setup::new();
    setup.headless_first();
    setup.connected(30);
    setup.fails(LoginErrorKind::Closed);
    setup.fails(LoginErrorKind::Closed);
    setup.connection.tick();
    assert_eq!(setup.state(), State::NeedsLogin);
    assert!(setup.connection.status().sub.starts_with("verloopt om"));
    setup.pass(10);
    setup.connection.tick();
    assert_eq!(setup.calls().len(), 2); // no new attempt within 15 minutes
    setup.pass(6);
    setup.fails(LoginErrorKind::Closed);
    setup.connection.tick();
    assert_eq!(setup.calls()[2..], ["headless"]); // a retry opens no window
}

#[test]
fn expired() {
    let setup = Setup::new();
    setup.headless_first();
    setup.connected(30);
    setup.fails(LoginErrorKind::Closed);
    setup.fails(LoginErrorKind::Closed);
    setup.connection.tick();
    assert!(setup.connection.token().is_some());
    setup.pass(31);
    setup.fails(LoginErrorKind::Closed);
    setup.connection.tick();
    assert_eq!(setup.state(), State::Expired);
    assert!(setup.connection.token().is_none());
}

#[test]
fn unauthorized() {
    let setup = Setup::new();
    setup.connected(8 * 60);
    setup.connection.mark_unauthorized();
    assert_eq!(setup.state(), State::Expired);
}

#[test]
fn disconnect_removes_token() {
    let setup = Setup::new();
    setup.connected(8 * 60);
    setup.connection.disconnect().unwrap();
    assert_eq!(setup.state(), State::Disconnected);
    assert!(setup.store.token().is_none());
    assert!(setup.connection.token().is_none());
}

// The browser that logs in (spec 045) ----------------------------------------

#[test]
fn login_with_the_chosen_browser_and_its_own_profile() {
    let setup = Setup::new();
    *setup.browser.installed.lock().unwrap() = vec![Browser::Chrome, Browser::Firefox];
    setup.succeeds();
    setup.connection.connect();
    setup.store.set_setting("login_browser", "firefox").unwrap();
    setup.succeeds();
    setup.connection.connect();
    let expected = [
        (Browser::Chrome, "browser-profile".to_string()),
        (Browser::Firefox, "browser-profile-firefox".to_string()),
    ];
    assert_eq!(*setup.browser.profiles.lock().unwrap(), expected);
}

#[test]
fn missing_login_browser_opens_nothing() {
    let setup = Setup::new();
    setup.store.set_setting("login_browser", "edge").unwrap();
    setup.connection.connect();
    assert!(setup.calls().is_empty());
    assert_eq!(setup.state(), State::Disconnected);
    assert!(setup.message().contains("Edge is niet gevonden"));
}

#[test]
fn texts_name_the_browser() {
    let setup = Setup::new();
    *setup.browser.installed.lock().unwrap() = vec![Browser::Firefox];
    setup.connection.shared().state = State::LoggingIn;
    assert_eq!(
        setup.connection.status().sub,
        "Log in in het Firefox-venster"
    );
    setup.browser.installed.lock().unwrap().clear();
    assert_eq!(setup.connection.status().browser, "browser");
}

#[test]
fn choosing_a_browser() {
    let setup = Setup::new();
    assert_eq!(setup.connection.chosen_browser(), None);
    setup
        .connection
        .choose_browser(Some(Browser::Edge))
        .unwrap();
    assert_eq!(setup.connection.chosen_browser(), Some(Browser::Edge));
    setup.connection.choose_browser(None).unwrap();
    assert_eq!(setup.connection.chosen_browser(), None);
    assert_eq!(setup.connection.status().browser, "Chrome");
}

// The browser that stays open (spec 074), from ConnectionTest in tests/test_naar_portflow.py ---

fn keeping_open() -> Setup {
    let setup = Setup::new();
    setup.store.settings.lock().unwrap().clear();
    assert!(setup.connection.keep_open(), "on by default");
    setup
}

#[test]
fn connects_and_refreshes_in_the_open_browser() {
    let setup = keeping_open();
    setup.succeeds();
    setup.connection.connect();
    assert_eq!(setup.state(), State::Connected);
    let first = setup.store.token().unwrap();

    setup.pass(7 * 60 + 30);
    setup.succeeds();
    setup.connection.tick();
    assert_eq!(setup.calls(), ["kept, shown", "kept, unseen"]);
    let old_token = setup.browser.old_token.lock().unwrap().clone();
    assert_eq!(old_token.as_deref(), Some(first.expose()));
    assert_ne!(setup.store.token().unwrap(), first);
    assert_eq!(setup.state(), State::Connected);
}

#[test]
fn a_retry_never_shows_the_open_browser() {
    let setup = keeping_open();
    setup.connected(30);
    setup.fails(LoginErrorKind::TimedOut);
    setup.connection.tick();
    assert_eq!(setup.state(), State::NeedsLogin);
    setup.pass(16);
    setup.fails(LoginErrorKind::Other);
    setup.connection.tick();
    assert_eq!(setup.calls(), ["kept, unseen", "kept, never shown"]);
}

#[test]
fn not_keeping_it_open_closes_it_and_logs_in_the_old_way() {
    let setup = keeping_open();
    setup.connection.set_keep_open(false).unwrap();
    assert!(!setup.connection.keep_open());
    setup.succeeds();
    setup.connection.connect();
    assert_eq!(setup.calls(), ["close", "visible"]);
}

#[test]
fn disconnecting_and_stopping_close_the_open_browser() {
    let setup = keeping_open();
    setup.connection.disconnect().unwrap();
    setup.connection.stop(Duration::ZERO);
    assert_eq!(setup.calls(), ["close", "close"]);
}

// What the pages show --------------------------------------------------------

#[test]
fn every_state_has_dot_label_and_sub() {
    let setup = Setup::new();
    setup.connected(8 * 60);
    let table = [
        (State::Disconnected, Dot::Grey, false, "Niet verbonden", ""),
        (
            State::LoggingIn,
            Dot::Blue,
            true,
            "Inloggen…",
            "Log in in het Chrome-venster",
        ),
        (State::Connected, Dot::Green, false, "Verbonden", "tot "),
        (State::Refreshing, Dot::Green, true, "Verversen…", ""),
        (
            State::NeedsLogin,
            Dot::Orange,
            false,
            "Opnieuw inloggen nodig",
            "verloopt om ",
        ),
        (State::Expired, Dot::Red, false, "Verlopen", "sinds "),
    ];
    for (state, dot, pulse, label, sub) in table {
        setup.connection.shared().state = state;
        let status = setup.connection.status();
        assert_eq!(
            (status.dot, status.pulse, status.label),
            (dot, pulse, label)
        );
        assert!(status.sub.starts_with(sub), "{state:?}: {}", status.sub);
        assert_eq!(status.sub.is_empty(), sub.is_empty(), "{state:?}");
    }
}

#[test]
fn status_never_contains_token() {
    let setup = Setup::new();
    let token = setup.fresh_token(8 * 60);
    setup
        .connection
        .paste_token(token.expose(), Some(PORTFOLIO))
        .unwrap();
    assert!(!format!("{:?}", setup.connection.status()).contains(token.expose()));
}

#[test]
fn a_review_opens_in_the_login_browser() {
    let setup = Setup::new();
    let ids = |invitation| PortflowIds {
        invitation,
        portfolio: 101,
    };
    let opened = setup.connection.open_review(ids(555));
    assert_eq!(
        opened.unwrap(),
        "Portflow is geopend in het Chrome-venster."
    );
    let opened = setup.connection.open_review(ids(1));
    assert_eq!(opened.unwrap_err(), "Het lukte niet.");
    setup.browser.installed.lock().unwrap().clear();
    let opened = setup.connection.open_review(ids(555));
    assert!(opened.unwrap_err().contains("Geen browser gevonden"));
}
