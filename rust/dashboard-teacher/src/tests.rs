//! Uses the window as people do, with a real database but no real browser or Portflow.

use std::path::Path;
use std::sync::{Arc, Mutex};

use domain::{
    ConnectionStore, FeedbackItem, FetchError, Fetched, Goal, Kind, Ownership, PortflowAccount,
    PortflowStudents, ReceivedRequest, RequestResults, Review, ReviewRequest, Settings,
    SharedStudent, StudentStore, Token, TokenCheck,
};
use gpui::{ClipboardItem, Modifiers, TestAppContext, VisualTestContext};
use local_repository::Database;
use login::{Browser, CaptureRequest, Captured, LoginBrowser, LoginError, LoginErrorKind};
use tempfile::TempDir;

use crate::Dashboard;

/// Not signed; expires in 2100.
const TOKEN: &str = "e30.eyJleHAiOjQxMDI0NDQ4MDB9.x";

struct FakePortflow;

impl PortflowAccount for FakePortflow {
    fn check_token(&self, _: &Token) -> TokenCheck {
        TokenCheck::Accepted
    }
    fn own_name(&self, _: &Token, _: &str) -> Option<String> {
        Some("Anna Bakker".into())
    }
    fn ownership(&self, _: &Token, _: &str) -> Ownership {
        Ownership::Own
    }
}

/// One student, with one evaluation on Overzicht creëren.
impl PortflowStudents for FakePortflow {
    fn shared_students(&self, _: &Token) -> Fetched<Vec<SharedStudent>> {
        Ok(vec![SharedStudent {
            portflow_id: 11,
            name: "Sem Bakker".into(),
            portfolios: vec![101],
        }])
    }
    fn goals(&self, _: &Token, _: i64) -> Fetched<Vec<Goal>> {
        let name = "Overzicht creëren".into();
        Ok(vec![Goal { id: 1, name }])
    }
    fn feedback_items(&self, _: &Token, _: i64, _: i64) -> Fetched<Vec<FeedbackItem>> {
        Ok(vec![FeedbackItem {
            kind: Kind::Assessed,
            level: Some("2".into()),
            date: "2026-10-01".into(),
            assessor: Some("Gerrit Gildemeester".into()),
            request_id: None,
            request_title: None,
            request_scored: true,
            text: None,
        }])
    }
    fn reviews(&self, _: &Token, _: i64) -> Fetched<Vec<Review>> {
        Ok(vec![])
    }
    fn review_requests(&self, _: &Token, _: i64) -> Fetched<Vec<ReviewRequest>> {
        Ok(vec![])
    }
    fn request_results(&self, _: &Token, _: i64, _: i64) -> Fetched<RequestResults> {
        Err(FetchError::NotFound)
    }
    fn received_requests(&self, _: &Token, _: &str) -> Fetched<Vec<ReceivedRequest>> {
        Ok(vec![])
    }
}

/// Logs in, or not, and remembers with which browser.
struct FakeBrowser {
    works: bool,
    used: Mutex<Vec<Browser>>,
    closed: Mutex<usize>,
}

impl LoginBrowser for FakeBrowser {
    fn installed(&self) -> Vec<Browser> {
        vec![Browser::Chrome, Browser::Firefox]
    }
    fn capture(&self, request: &CaptureRequest) -> Result<Captured, LoginError> {
        self.used.lock().unwrap().push(request.browser);
        if !self.works {
            return Err(LoginError::new(LoginErrorKind::Closed, "Niet afgerond."));
        }
        Ok(Captured {
            token: Token::new(TOKEN),
            portfolio_id: Some("23588".into()),
        })
    }
    fn idle(&self) {}
    fn close(&self) {
        *self.closed.lock().unwrap() += 1;
    }
}

fn open<'a>(
    data: &Path,
    works: bool,
    cx: &'a mut TestAppContext,
) -> (Arc<FakeBrowser>, &'a mut VisualTestContext) {
    let browser = Arc::new(FakeBrowser {
        works,
        used: Mutex::default(),
        closed: Mutex::default(),
    });
    let dashboard =
        Dashboard::with(data, Arc::new(FakePortflow), browser.clone(), |work| work()).unwrap();
    cx.update(|cx| dashboard.open(cx));
    cx.run_until_parked();
    let window = cx.windows()[0];
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.run_until_parked();
    (browser, cx)
}

fn click(cx: &mut VisualTestContext, button: &'static str) {
    let place = cx
        .debug_bounds(button)
        .unwrap_or_else(|| panic!("no button {button}"));
    cx.simulate_click(place.center(), Modifiers::none());
    cx.run_until_parked();
}

fn own_database(data: &Path) -> Database {
    Database::open(&data.join("rust/dashboard.sqlite3")).unwrap()
}

#[gpui::test]
fn logs_in_at_the_start_and_can_disconnect(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (browser, cx) = open(data.path(), true, cx);
    assert_eq!(*browser.used.lock().unwrap(), [Browser::Chrome]);
    assert_eq!(own_database(data.path()).token(), Some(Token::new(TOKEN)));

    click(cx, "Verbinding verbreken");
    assert!(own_database(data.path()).token().is_some(), "it asks first");
    click(cx, "Klik nog een keer om te verbreken");
    assert!(own_database(data.path()).token().is_none());
    assert!(cx.debug_bounds("Verbinding verbreken").is_none());
}

#[gpui::test]
fn a_failed_login_shows_why_and_can_be_done_again(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (browser, cx) = open(data.path(), false, cx);
    assert!(cx.debug_bounds("message").is_some());
    click(cx, "Verbinden met Portflow");
    assert_eq!(browser.used.lock().unwrap().len(), 2);
}

#[gpui::test]
fn logs_in_with_the_chosen_browser(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (browser, cx) = open(data.path(), true, cx);
    assert!(cx.debug_bounds("Edge").is_none(), "Edge is not installed");
    click(cx, "Firefox");
    click(cx, "Opnieuw verbinden");
    assert_eq!(
        *browser.used.lock().unwrap(),
        [Browser::Chrome, Browser::Firefox]
    );
}

#[gpui::test]
fn works_on_a_copy_of_the_python_database(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let python = data.path().join("dashboard.sqlite3");
    let original = Database::open(&python).unwrap();
    original.set_setting("of_python", "1").unwrap();
    original
        .save_token(&Token::new("geheim.nep.token"))
        .unwrap();
    drop(original);
    let before = std::fs::read(&python).unwrap();

    open(data.path(), true, cx);
    let own = own_database(data.path());
    assert_eq!(own.setting("of_python").as_deref(), Some("1"));
    assert_eq!(own.token(), Some(Token::new(TOKEN)));
    assert_eq!(std::fs::read(&python).unwrap(), before);
}

#[gpui::test]
fn a_token_can_be_pasted(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), false, cx);
    click(cx, "Lukt het niet? Token plakken");
    click(cx, "eyJ…");
    cx.simulate_input("geen token");
    click(cx, "Token gebruiken");
    assert!(cx.debug_bounds("message").is_some());
    assert!(own_database(data.path()).token().is_none());

    click(cx, "eyJ…");
    cx.write_to_clipboard(ClipboardItem::new_string(format!("{TOKEN}\n")));
    cx.simulate_keystrokes("secondary-a secondary-v tab");
    cx.simulate_input("23588");
    click(cx, "Token gebruiken");
    assert_eq!(own_database(data.path()).token(), Some(Token::new(TOKEN)));
    assert!(
        cx.debug_bounds("Token gebruiken").is_none(),
        "the form is closed"
    );
    assert!(cx.debug_bounds("message").is_none());
}

#[gpui::test]
fn the_browser_stays_open_unless_turned_off(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (browser, cx) = open(data.path(), true, cx);
    assert_eq!(*browser.closed.lock().unwrap(), 0);
    click(
        cx,
        "Inlogbrowser openhouden om evaluaties direct in Portflow te openen",
    );
    assert_eq!(*browser.closed.lock().unwrap(), 1);
    let stored = own_database(data.path()).setting("portflow_keep_login_browser");
    assert_eq!(stored.as_deref(), Some("0"));
}

#[gpui::test]
fn the_first_connection_fetches_the_students(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    let own = own_database(data.path());
    let students = own.tracked_students().unwrap();
    assert_eq!(students[0].name, "Sem Bakker");
    assert!(students[0].was_fetched);
    assert!(cx.debug_bounds("failed").is_none());

    // Nothing changed since; with Shift everything is fetched again.
    let changed = || own.setting("fetch_last_changed").unwrap();
    click(cx, "Verversen");
    assert_eq!(changed(), "0");
    let place = cx.debug_bounds("Verversen").unwrap().center();
    cx.simulate_click(place, Modifiers::shift());
    cx.run_until_parked();
    assert_eq!(changed(), "");
}
