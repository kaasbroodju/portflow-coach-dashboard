//! Translated from LoginWindowTest in tests/test_naar_portflow.py.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use domain::Token;

use crate::browser::page::{PORTFOLIO_ID_JS, Seen};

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
    /// Portflow is in the page.
    is_loaded: bool,
    /// Where Portflow goes when it is told to.
    leads_to: &'static str,
    place: &'static str,
    is_submitted: bool,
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
    fn poll(&mut self) -> Result<Option<Seen>, Closed> {
        let mut fake = self.fake();
        if fake.is_closed {
            return Err(Closed);
        }
        if std::mem::take(&mut fake.is_submitted) {
            return Ok(Some(Seen::Submitted));
        }
        // Only what comes in for a loaded page, not while catching up.
        let is_loading = fake
            .calls
            .iter()
            .any(|call| call == "load" || call == "tab");
        if is_loading && fake.from.is_none_or(|from| Instant::now() >= from) {
            let token = fake.arrive.pop_front().map(Token::new);
            fake.is_loaded |= token.is_some();
            return Ok(token.map(Seen::Token));
        }
        drop(fake);
        std::thread::sleep(Duration::from_millis(if is_loading { 1 } else { 101 }));
        Ok(None)
    }
    fn load(&mut self, _: &str) -> Result<(), Closed> {
        self.call("load");
        self.fake().is_loaded = false;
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
    fn evaluate(&mut self, function: &str) -> Result<Option<String>, Closed> {
        if function == PORTFOLIO_ID_JS {
            return Ok(Some("23".into()));
        }
        let mut fake = self.fake();
        if !fake.is_loaded {
            return Ok(None);
        }
        if function != WHERE_JS {
            assert!(
                function.contains("'/portfolio/progress-review/start-review/555/portfolio/101'")
            );
            fake.calls.push("review".into());
            fake.place = fake.leads_to;
        }
        Ok(Some(fake.place.into()))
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
    let kept = Kept::with(unseen, SHORT);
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
    let kept = Kept::with(LONG, SHORT);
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
    let kept = Kept::with(LONG, SHORT);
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
    let kept = Kept::with(LONG, SHORT);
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

/// Without `new`, no browser may start.
fn open_review(kept: &Kept, new: Option<&FakeSession>) -> Result<(), String> {
    let request = CaptureRequest {
        canvas_url: "https://canvas.example/tool".into(),
        browser: Browser::Chrome,
        profile: "profile".into(),
        window: Window::Kept {
            show: true,
            may_show: true,
            old_token: None,
            on_show: &|| (),
        },
        timeout: Duration::from_millis(100),
        validate: &|_| true,
        cancel: &AtomicBool::new(false),
    };
    let ids = PortflowIds {
        invitation: 555,
        portfolio: 101,
    };
    let opened = kept.open_review(&request, ids, || {
        Ok(Box::new(new.expect("no second browser").clone()))
    });
    opened.map_err(|error| error.message)
}

const REVIEW: &str = "/portfolio/101/progress-review";

#[test]
fn opens_a_review_in_the_open_browser_and_hides_it_after_submitting() {
    let (kept, session) = logged_in(LONG);
    session.fake().leads_to = REVIEW;
    assert_eq!(open_review(&kept, None), Ok(()));
    assert_eq!(session.take_calls(), ["restore", "review"]);
    assert!(kept.catch_up() && session.fake().is_visible);
    session.fake().is_submitted = true;
    assert!(!kept.catch_up());
    assert_eq!(session.take_calls(), ["minimize"]);
}

#[test]
fn loads_portflow_for_a_review_when_needed() {
    let kept = Kept::with(LONG, SHORT);
    let session = FakeSession::with(&["ok-1"]);
    session.fake().leads_to = REVIEW;
    assert_eq!(open_review(&kept, Some(&session)), Ok(()));
    assert_eq!(session.take_calls(), ["load", "review"]);

    // Portflow never comes.
    session.fake().is_loaded = false;
    let opened = open_review(&kept, None).unwrap_err();
    assert!(opened.contains("niet op tijd"), "{opened}");
}

#[test]
fn a_review_that_does_not_open() {
    let (kept, session) = logged_in(LONG);
    session.fake().leads_to = "error";
    assert!(open_review(&kept, None).unwrap_err().contains("foutpagina"));
    session.fake().leads_to = "/portfolio/23";
    assert!(
        open_review(&kept, None)
            .unwrap_err()
            .contains("opende de evaluatie niet")
    );
    assert!(!kept.catch_up() && kept.is_open());
}
