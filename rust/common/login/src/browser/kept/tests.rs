//! Translated from LoginWindowTest in tests/test_naar_portflow.py.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use domain::Token;

use super::*;
use crate::browser::client::Closed;

/// What a made-up browser does and did; the tests keep a hand on it.
#[derive(Default)]
struct Fake {
    calls: Vec<String>,
    /// The tokens that come in, one per look, once this moment has passed.
    arrive: VecDeque<&'static str>,
    from: Option<Instant>,
    is_visible: bool,
    is_closed: bool,
}

#[derive(Clone, Default)]
struct FakeSession(Arc<Mutex<Fake>>);

impl FakeSession {
    fn with(tokens: &[&'static str]) -> Self {
        let session = Self::default();
        session.fake().arrive.extend(tokens);
        session.fake().is_visible = true;
        session
    }

    fn fake(&self) -> MutexGuard<'_, Fake> {
        self.0.lock().unwrap()
    }

    fn call(&self, call: &str) {
        self.fake().calls.push(call.into());
    }

    fn take_calls(&self) -> Vec<String> {
        std::mem::take(&mut self.fake().calls)
    }
}

impl Session for FakeSession {
    fn poll(&mut self) -> Result<Option<Token>, Closed> {
        let mut fake = self.fake();
        if fake.is_closed {
            return Err(Closed);
        }
        // Only what comes in for a loaded page, not while catching up.
        let is_loading = fake
            .calls
            .iter()
            .any(|call| call == "load" || call == "tab");
        if is_loading && fake.from.is_none_or(|from| Instant::now() >= from) {
            return Ok(fake.arrive.pop_front().map(Token::new));
        }
        drop(fake);
        std::thread::sleep(Duration::from_millis(if is_loading { 1 } else { 101 }));
        Ok(None)
    }
    fn load(&mut self, _: &str) -> Result<(), Closed> {
        self.call("load");
        Ok(())
    }
    fn open_tab(&mut self, _: &str) -> Result<(), Closed> {
        self.call("tab");
        Ok(())
    }
    fn close_tab(&mut self) -> Result<(), Closed> {
        self.call("close tab");
        Ok(())
    }
    fn portfolio_id(&mut self) -> Result<Option<String>, Closed> {
        Ok(Some("23".into()))
    }
    fn is_visible(&mut self) -> bool {
        self.fake().is_visible
    }
    fn minimize(&mut self) {
        self.call("minimize");
        self.fake().is_visible = false;
    }
    fn restore(&mut self) {
        self.call("restore");
        self.fake().is_visible = true;
    }
    fn close(&mut self) {
        self.call("close");
        self.fake().is_closed = true;
    }
}

struct Attempt {
    browser: Browser,
    show: bool,
    may_show: bool,
    old_token: Option<&'static str>,
}

const CONNECT: Attempt = Attempt {
    browser: Browser::Chrome,
    show: true,
    may_show: true,
    old_token: None,
};
const REFRESH: Attempt = Attempt {
    show: false,
    old_token: Some("ok-1"),
    ..CONNECT
};

/// Gives the token, and how often the window came forward later. Without `new`, no browser may
/// start.
fn capture(
    kept: &Kept,
    attempt: Attempt,
    new: Option<&FakeSession>,
) -> (Result<String, LoginErrorKind>, usize) {
    let shown = Mutex::new(0);
    let old_token = attempt.old_token.map(Token::new);
    let request = CaptureRequest {
        canvas_url: "https://canvas.example/tool".into(),
        browser: attempt.browser,
        profile: "profile".into(),
        window: Window::Kept {
            show: attempt.show,
            may_show: attempt.may_show,
            old_token: old_token.as_ref(),
            on_show: &|| *shown.lock().unwrap() += 1,
        },
        timeout: Duration::from_secs(2),
        validate: &|token| token.expose().starts_with("ok"),
        cancel: &AtomicBool::new(false),
    };
    let captured = kept.capture(&request, || {
        Ok(Box::new(new.expect("no second browser").clone()))
    });
    let token = captured.map(|captured| {
        assert_eq!(captured.portfolio_id.as_deref(), Some("23"));
        captured.token.expose().to_string()
    });
    let shown = *shown.lock().unwrap();
    (token.map_err(|error| error.kind), shown)
}

/// A browser that is open after a first login.
fn logged_in(unseen: Duration) -> (Kept, FakeSession) {
    let kept = Kept::with_unseen(unseen);
    let session = FakeSession::with(&["ok-1"]);
    assert_eq!(
        capture(&kept, CONNECT, Some(&session)).0.as_deref(),
        Ok("ok-1")
    );
    assert_eq!(session.take_calls(), ["load", "minimize"]);
    assert!(kept.is_open());
    (kept, session)
}

const LONG: Duration = Duration::from_secs(5);
const SHORT: Duration = Duration::from_millis(30);

#[test]
fn refreshes_in_a_temporary_tab_with_a_new_token() {
    let (kept, session) = logged_in(LONG);
    session.fake().arrive.extend(["ok-1", "bad", "ok-2"]);
    assert_eq!(capture(&kept, REFRESH, None), (Ok("ok-2".into()), 0));
    assert_eq!(session.take_calls(), ["tab", "close tab", "minimize"]);
}

#[test]
fn leaves_a_window_in_use_alone() {
    let (kept, session) = logged_in(LONG);
    session.fake().is_visible = true; // the user brought it back
    session.fake().arrive.push_back("ok-2");
    assert_eq!(capture(&kept, REFRESH, None).0.as_deref(), Ok("ok-2"));
    assert_eq!(session.take_calls(), ["tab", "close tab"]);
}

#[test]
fn shows_the_window_when_a_login_is_needed() {
    let (kept, session) = logged_in(SHORT);
    session.fake().from = Some(Instant::now() + Duration::from_millis(400));
    session.fake().arrive.push_back("ok-2");
    assert_eq!(capture(&kept, REFRESH, None), (Ok("ok-2".into()), 1));
    assert_eq!(
        session.take_calls(),
        ["tab", "restore", "close tab", "minimize"]
    );
}

#[test]
fn a_quiet_retry_never_shows_the_window() {
    let (kept, session) = logged_in(SHORT);
    let attempt = Attempt {
        may_show: false,
        ..REFRESH
    };
    assert_eq!(
        capture(&kept, attempt, None),
        (Err(LoginErrorKind::Other), 0)
    );
    assert_eq!(session.take_calls(), ["tab", "close tab", "minimize"]);
    assert!(kept.is_open());
}

#[test]
fn a_new_browser_for_a_refresh_starts_out_of_sight() {
    let kept = Kept::with_unseen(LONG);
    let session = FakeSession::with(&["ok-2"]);
    assert_eq!(
        capture(&kept, REFRESH, Some(&session)).0.as_deref(),
        Ok("ok-2")
    );
    assert_eq!(session.take_calls(), ["load", "minimize", "minimize"]);
}

#[test]
fn starts_again_after_the_user_closed_the_window() {
    let (kept, session) = logged_in(LONG);
    session.fake().is_closed = true;
    let next = FakeSession::with(&["ok-3"]);
    assert_eq!(
        capture(&kept, REFRESH, Some(&next)).0.as_deref(),
        Ok("ok-3")
    );
}

#[test]
fn notices_a_closed_window_while_idle() {
    let (kept, session) = logged_in(LONG);
    kept.catch_up();
    assert!(kept.is_open());
    session.fake().is_closed = true;
    kept.catch_up();
    assert!(!kept.is_open());
}

#[test]
fn closed_while_logging_in() {
    let kept = Kept::with_unseen(LONG);
    let session = FakeSession::default();
    session.fake().is_closed = true;
    assert_eq!(
        capture(&kept, CONNECT, Some(&session)).0,
        Err(LoginErrorKind::Closed)
    );
    assert!(!kept.is_open());
}

#[test]
fn a_first_login_that_fails_leaves_no_window() {
    let kept = Kept::with_unseen(LONG);
    let session = FakeSession::with(&["bad"]);
    assert_eq!(
        capture(&kept, CONNECT, Some(&session)).0,
        Err(LoginErrorKind::TimedOut)
    );
    assert!(session.fake().is_closed);
    assert!(!kept.is_open());
}

#[test]
fn another_browser_closes_the_old_one() {
    let (kept, session) = logged_in(LONG);
    let next = FakeSession::with(&["ok-2"]);
    let attempt = Attempt {
        browser: Browser::Firefox,
        ..CONNECT
    };
    assert_eq!(
        capture(&kept, attempt, Some(&next)).0.as_deref(),
        Ok("ok-2")
    );
    assert!(session.fake().is_closed);
    kept.close();
    assert!(next.fake().is_closed);
}
