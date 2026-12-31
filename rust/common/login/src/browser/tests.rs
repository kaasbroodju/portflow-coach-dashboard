//! Translated from tests/test_browsers.py. The last tests use a real browser, when there is one.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::Browser::{Chrome, Edge, Firefox};
use super::chromium::Chromium;
use super::client::{Closed, Socket};
use super::page::{Session, bearer_token, wait};
use super::*;

const TOOL: &str = "https://canvas.hu.nl/tool";

// Choosing -------------------------------------------------------------------

#[test]
fn automatic_takes_chrome_then_edge_then_firefox() {
    assert_eq!(choose(Some("auto"), &[Chrome, Firefox]), Ok(Chrome));
    assert_eq!(choose(None, &[Firefox, Edge]), Ok(Edge));
    assert_eq!(choose(Some("auto"), &[Firefox]), Ok(Firefox));
}

#[test]
fn no_login_browser_at_all() {
    let message = choose(None, &[]).unwrap_err();
    assert!(message.contains("Installeer Chrome, Edge of Firefox"));
}

#[test]
fn fixed_choice_that_is_missing_gives_a_message_not_another_browser() {
    assert_eq!(
        choose(Some("firefox"), &[Chrome, Edge]).unwrap_err(),
        "Firefox is niet gevonden. Kies een andere browser in Instellingen › Browsers, \
         of plak een token."
    );
}

#[test]
fn fixed_choice_that_is_there() {
    assert_eq!(choose(Some("edge"), &[Chrome, Edge]), Ok(Edge));
}

// The token in a request -----------------------------------------------------

#[test]
fn bearer_token_only_from_portflow_hosts() {
    let token = |url: &str, value: &str| {
        bearer_token(url, [("Accept", "*/*"), ("authorization", value)])
            .map(|token| token.expose().to_string())
    };
    for url in [
        "https://portfolio.drieam.app/api/v1/x",
        "https://DRIEAM.app",
        "https://canvas.hu.nl:443/api?x=1",
        "https://app.portflow.io/",
    ] {
        assert_eq!(token(url, "Bearer abc").as_deref(), Some("abc"), "{url}");
    }
    for url in [
        "https://example.org/drieam.app",
        "https://nietdrieam.app/",
        "https://drieam.app.example.org/",
        "https://drieam.app@example.org/",
        "https://example.org\\.drieam.app/",
        "geen adres",
    ] {
        assert_eq!(token(url, "Bearer abc"), None, "{url}");
    }
    assert_eq!(token("https://drieam.app/", "Basic abc"), None);
    assert_eq!(token("https://drieam.app/", "Bearer "), None);
}

#[test]
fn a_submission_is_recognised() {
    let api = "https://portfolio.drieam.app/api/v1/portfolios/101/progress-review/reviews";
    let is_submission = |url: String, status: u16| page::is_submission(&url, &json!(status));
    assert!(is_submission(format!("{api}/900/submit"), 204));
    assert!(is_submission(format!("{api}/900/submit?x=1"), 200));
    assert!(!is_submission(format!("{api}/900/submit"), 422));
    assert!(!is_submission(format!("{api}/900"), 200));
    let other = "https://example.org/progress-review/reviews/900/submit";
    assert!(!is_submission(other.into(), 200));
}

// A made-up browser ----------------------------------------------------------

type Answer = fn(&Value, &mut VecDeque<Value>) -> Value;

/// Answers each command with `answer`, which can also add events.
struct FakeSocket {
    answer: Answer,
    messages: VecDeque<Value>,
}

impl FakeSocket {
    fn new(answer: Answer) -> Self {
        Self {
            answer,
            messages: VecDeque::new(),
        }
    }
}

impl Socket for FakeSocket {
    fn send(&mut self, text: String) -> Result<(), Closed> {
        let command: Value = serde_json::from_str(&text).unwrap();
        let mut events = VecDeque::new();
        let result = (self.answer)(&command, &mut events);
        self.messages
            .push_back(json!({"id": command["id"], "result": result}));
        self.messages.append(&mut events);
        Ok(())
    }
    fn receive(&mut self) -> Result<Option<String>, Closed> {
        Ok(self.messages.pop_front().map(|message| message.to_string()))
    }
}

/// Waits a moment for the token "good", as `capture` does.
fn login(session: &mut dyn Session, cancel: bool) -> Result<Captured, LoginError> {
    let cancel = AtomicBool::new(cancel);
    let request = request(TOOL.into(), Chrome, Path::new(""), &cancel, 200);
    wait(session, &request, |_, _| Ok(()))
}

fn request<'a>(
    canvas_url: String,
    browser: Browser,
    profile: &Path,
    cancel: &'a AtomicBool,
    milliseconds: u64,
) -> CaptureRequest<'a> {
    CaptureRequest {
        canvas_url,
        browser,
        profile: profile.into(),
        window: Window::Headless,
        timeout: Duration::from_millis(milliseconds),
        validate: &|token| token.expose() == "good",
        cancel,
    }
}

fn found(captured: Result<Captured, LoginError>) -> (String, Option<String>) {
    let captured = captured.unwrap();
    (captured.token.expose().into(), captured.portfolio_id)
}

fn chrome(command: &Value, events: &mut VecDeque<Value>) -> Value {
    let request = |url: &str, token: &str| {
        json!({"method": "Network.requestWillBeSent", "sessionId": "frame", "params": {"request": {
            "url": url, "headers": {"Authorization": format!("Bearer {token}")}}}})
    };
    match command["method"].as_str().unwrap() {
        "Target.setAutoAttach" if command.get("sessionId").is_none() => {
            events.push_back(json!({"method": "Target.attachedToTarget", "params": {
                "sessionId": "page", "targetInfo": {"type": "page"}}}));
        }
        "Page.navigate" => {
            assert_eq!(
                (&command["sessionId"], &command["params"]["url"]),
                (&json!("page"), &json!(TOOL))
            );
            events.push_back(
                json!({"method": "Target.attachedToTarget", "sessionId": "page",
                "params": {"sessionId": "frame", "targetInfo": {"type": "iframe"}}}),
            );
            events.push_back(
                json!({"method": "Runtime.executionContextCreated", "sessionId": "frame",
                "params": {"context": {"id": 7, "origin": "https://portfolio.drieam.app",
                    "auxData": {"isDefault": true}}}}),
            );
            events.push_back(request("https://canvas.hu.nl/api", "other"));
            events.push_back(request("https://portfolio.drieam.app/api/v1/x", "good"));
        }
        "Runtime.evaluate" => {
            assert_eq!(
                (&command["sessionId"], &command["params"]["contextId"]),
                (&json!("frame"), &json!(7))
            );
            return json!({"result": {"type": "string", "value": "23588"}});
        }
        _ => {}
    }
    json!({})
}

fn chrome_that_is_closed(command: &Value, events: &mut VecDeque<Value>) -> Value {
    if command["method"] == "Page.navigate" {
        let gone = json!({"sessionId": "page"});
        events.push_back(json!({"method": "Target.detachedFromTarget", "params": gone}));
        return json!({});
    }
    chrome(command, events)
}

fn chrome_without_token(command: &Value, events: &mut VecDeque<Value>) -> Value {
    if command["method"] == "Page.navigate" {
        json!({})
    } else {
        chrome(command, events)
    }
}

fn opened(answer: Answer) -> Chromium<FakeSocket> {
    let mut chromium = Chromium::new(FakeSocket::new(answer), None).unwrap();
    chromium.load(TOOL).unwrap();
    chromium
}

#[test]
fn chrome_gives_token_and_portfolio_id() {
    let expected = ("good".into(), Some("23588".into()));
    assert_eq!(found(login(&mut opened(chrome), false)), expected);
}

#[test]
fn closing_the_last_chrome_window_stops() {
    let error = login(&mut opened(chrome_that_is_closed), false).unwrap_err();
    assert_eq!(error.kind, LoginErrorKind::Closed);
}

#[test]
fn without_a_valid_token_the_time_runs_out() {
    let error = login(&mut opened(chrome_without_token), false).unwrap_err();
    assert_eq!(error.kind, LoginErrorKind::TimedOut);
}

#[test]
fn an_attempt_can_be_cancelled() {
    let error = login(&mut opened(chrome_without_token), true).unwrap_err();
    assert_eq!(error.kind, LoginErrorKind::Cancelled);
}

fn firefox(command: &Value, events: &mut VecDeque<Value>) -> Value {
    let request = |url: &str, token: &str| {
        json!({"method": "network.beforeRequestSent", "params": {"request": {"url": url, "headers": [
            {"name": "Authorization", "value": {"type": "string", "value": format!("Bearer {token}")}}]}}})
    };
    match command["method"].as_str().unwrap() {
        "browsingContext.getTree" => {
            return json!({"contexts": [{"context": "tab", "url": TOOL, "children": [
                {"context": "frame", "url": "https://portfolio.drieam.app/p", "children": []}]}]});
        }
        "browsingContext.navigate" => {
            events.push_back(request("https://canvas.hu.nl/api/v1/x", "other"));
            events.push_back(request(
                "https://portfolio.drieam.app/api/v1/capabilities",
                "good",
            ));
        }
        "script.callFunction" => {
            assert_eq!(command["params"]["target"]["context"], "frame");
            return json!({"type": "success", "result": {"type": "string", "value": "23588"}});
        }
        _ => {}
    }
    json!({})
}

fn firefox_that_is_closed(command: &Value, events: &mut VecDeque<Value>) -> Value {
    if command["method"] == "browsingContext.navigate" {
        let gone = json!({"context": "tab", "parent": null});
        events.push_back(json!({"method": "browsingContext.contextDestroyed", "params": gone}));
    }
    json!({"contexts": []})
}

#[test]
fn firefox_gives_token_and_portfolio_id() {
    let mut browser = firefox::Firefox::new(FakeSocket::new(firefox), None).unwrap();
    browser.load(TOOL).unwrap();
    assert_eq!(
        found(login(&mut browser, false)),
        ("good".into(), Some("23588".into()))
    );
}

#[test]
fn closing_the_last_firefox_window_stops() {
    let answer = firefox_that_is_closed;
    let mut browser = firefox::Firefox::new(FakeSocket::new(answer), None).unwrap();
    browser.load(TOOL).unwrap();
    assert_eq!(
        login(&mut browser, false).unwrap_err().kind,
        LoginErrorKind::Closed
    );
}

// A real browser -------------------------------------------------------------

/// A page with a frame of another site, that asks something with a token, as Portflow in Canvas.
fn portflow_in_canvas() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            // Chrome also opens connections that it does not use yet.
            std::thread::spawn(move || answer(stream.unwrap(), port));
        }
    });
    port
}

fn answer(mut stream: TcpStream, port: u16) {
    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
    let first = lines.next().and_then(Result::ok).unwrap_or_default();
    while lines
        .next()
        .and_then(Result::ok)
        .is_some_and(|line| !line.is_empty())
    {}
    let body = if first.starts_with("GET /tool ") {
        format!("<iframe src='http://app.portflow.io:{port}/portfolio'></iframe>")
    } else if first.starts_with("GET /portfolio ") {
        r#"<div data-react-class="App" data-react-props='{"portfolio":{"id":23588}}'></div>
        <script>for (const token of ["bad", "good"])
            fetch("/api", {headers: {Authorization: "Bearer " + token}});</script>"#
            .into()
    } else {
        String::new()
    };
    let head = format!("Content-Type: text/html\r\nContent-Length: {}", body.len());
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\n{head}\r\nConnection: close\r\n\r\n{body}"
    );
}

/// Logs in twice with one profile, first in a browser that closes, then in one that stays open.
fn real_login(browser: Browser, variable: &str, extra: &[&str]) {
    let program = std::env::var_os(variable);
    let program = PathBuf::from(program.unwrap_or_else(|| panic!("set {variable}")));
    let folder = TempDir::new().unwrap();
    let url = format!("http://localhost:{}/tool", portflow_in_canvas());
    let cancel = AtomicBool::new(false);
    let profile = folder.path().join("profile");
    let mut request = request(url, browser, &profile, &cancel, 20_000);
    let kept = Kept::default();
    let expected = ("good".to_string(), Some("23588".to_string()));
    for _ in 0..2 {
        let captured = capture_with(&kept, &program, extra, &request);
        assert_eq!(found(captured), expected);
    }

    let on_show = || panic!("the window was shown");
    request.window = Window::Kept {
        show: false,
        may_show: true,
        old_token: None,
        on_show: &on_show,
    };
    for _ in 0..3 {
        let start = || panic!("a second browser");
        let captured = if kept.is_open() {
            kept.capture(&request, start)
        } else {
            capture_with(&kept, &program, extra, &request)
        };
        assert_eq!(found(captured), expected);
        kept.catch_up();
        assert!(kept.is_open());
    }
    kept.close();
    assert!(!kept.is_open());
}

#[test]
#[ignore = "needs a real browser: PORTFLOW_TEST_CHROME=<program>"]
fn real_chrome_logs_in() {
    // Ubuntu gives a downloaded Chrome no sandbox. Only here, for a page of our own.
    let mut extra = vec![
        "--host-resolver-rules=MAP app.portflow.io 127.0.0.1",
        "--no-sandbox",
    ];
    if std::env::var_os("PORTFLOW_TEST_VISIBLE").is_none() {
        extra.push("--headless=new");
    }
    real_login(Chrome, "PORTFLOW_TEST_CHROME", &extra);
}

#[test]
#[ignore = "needs a real browser: PORTFLOW_TEST_FIREFOX=<program>, and a screen"]
fn real_firefox_logs_in() {
    let extra = [r#"user_pref("network.dns.localDomains", "app.portflow.io");"#];
    real_login(Firefox, "PORTFLOW_TEST_FIREFOX", &extra);
}
