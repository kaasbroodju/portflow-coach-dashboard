//! Chrome and Edge, through the Chrome DevTools Protocol.
//!
//! Portflow is a frame of another site inside Canvas. Chrome gives such a frame a session of its
//! own, so every page and frame is attached to before it loads.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use domain::Token;
use serde_json::{Value, json};

use super::client::{BrowserSocket, Client, Closed, Socket};
use super::page::{self, OpenBrowser, PORTFOLIO_ID_JS, bearer_token, is_portflow};
use super::process::Process;
use super::{CaptureRequest, Captured, LoginError, LoginErrorKind};

/// Chrome writes here how to reach it.
const PORT_FILE: &str = "DevToolsActivePort";
const FIRST_PAGE_TIMEOUT: Duration = Duration::from_secs(15);

pub fn capture(
    program: &Path,
    extra: &[&str],
    request: &CaptureRequest,
) -> Result<Captured, LoginError> {
    let unusable = |error: std::io::Error| {
        let message = format!("Het browserprofiel is niet te gebruiken ({error}).");
        LoginError::new(LoginErrorKind::Other, message)
    };
    fs::create_dir_all(&request.profile).map_err(unusable)?;
    let port_file = request.profile.join(PORT_FILE);
    if port_file.exists() {
        fs::remove_file(&port_file).map_err(unusable)?;
    }
    let mut process = Process::start(program, arguments(request, extra), request.browser.name())?;
    let socket = process.connect(request, || {
        let text = fs::read_to_string(&port_file).ok()?;
        let (port, path) = text.split_once('\n')?;
        BrowserSocket::connect(port.trim().parse().ok()?, path.trim())
    })?;
    let mut chromium = Chromium::new(socket);
    let captured = chromium
        .open(&request.canvas_url)
        .map_err(|Closed| page::closed())
        .and_then(|()| page::wait(&mut chromium, request));
    if chromium
        .client
        .post("Browser.close", json!({}), None)
        .is_ok()
    {
        process.wait();
    }
    captured
}

fn arguments(request: &CaptureRequest, extra: &[&str]) -> Vec<OsString> {
    let mut profile = OsString::from("--user-data-dir=");
    profile.push(&request.profile);
    let mut arguments = vec![profile];
    arguments.extend(
        [
            "--remote-debugging-port=0",
            "--no-first-run",
            "--no-default-browser-check",
        ]
        .map(OsString::from),
    );
    // No question for the password of a key ring, as with Playwright.
    if cfg!(target_os = "linux") {
        arguments.push("--password-store=basic".into());
    } else if cfg!(target_os = "macos") {
        arguments.push("--use-mock-keychain".into());
    }
    if request.headless {
        arguments.push("--headless=new".into());
    }
    arguments.extend(extra.iter().map(OsString::from));
    arguments.push("about:blank".into());
    arguments
}

/// A place where a script can run: a frame, in the session of its page.
#[derive(PartialEq)]
struct Frame {
    session: String,
    context: u64,
}

pub struct Chromium<S> {
    client: Client<S>,
    pages: HashSet<String>,
    portflow_frames: Vec<Frame>,
}

impl<S: Socket> Chromium<S> {
    pub fn new(socket: S) -> Self {
        Self {
            client: Client::new(socket),
            pages: HashSet::new(),
            portflow_frames: Vec::new(),
        }
    }

    /// Opens the address in the first tab.
    pub fn open(&mut self, url: &str) -> Result<(), Closed> {
        self.attach(None)?;
        let deadline = Instant::now() + FIRST_PAGE_TIMEOUT;
        while self.pages.is_empty() && Instant::now() < deadline {
            self.poll()?;
        }
        let page = self.pages.iter().next().cloned().ok_or(Closed)?;
        self.client
            .post("Page.navigate", json!({"url": url}), Some(&page))?;
        self.client
            .post("Page.bringToFront", json!({}), Some(&page))?;
        Ok(())
    }

    /// Follows the pages of the browser, or the frames in one page.
    fn attach(&mut self, session: Option<&str>) -> Result<(), Closed> {
        let all = json!({"autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true});
        self.client.post("Target.setAutoAttach", all, session)?;
        Ok(())
    }

    fn attached(&mut self, params: &Value) -> Result<(), Closed> {
        let Some(session) = params["sessionId"].as_str() else {
            return Ok(());
        };
        if params["targetInfo"]["type"] == "page" {
            self.pages.insert(session.into());
        }
        self.client
            .post("Network.enable", json!({}), Some(session))?;
        self.client
            .post("Runtime.enable", json!({}), Some(session))?;
        self.attach(Some(session))?;
        // It waited, so that no request is missed.
        self.client
            .post("Runtime.runIfWaitingForDebugger", json!({}), Some(session))?;
        Ok(())
    }

    fn detached(&mut self, params: &Value) -> Result<(), Closed> {
        let session = params["sessionId"].as_str().unwrap_or_default();
        self.portflow_frames
            .retain(|frame| frame.session != session);
        if self.pages.remove(session) && self.pages.is_empty() {
            return Err(Closed);
        }
        Ok(())
    }
}

impl<S: Socket> OpenBrowser for Chromium<S> {
    fn poll(&mut self) -> Result<Option<Token>, Closed> {
        let Some(event) = self.client.next_event()? else {
            return Ok(None);
        };
        let params = &event["params"];
        let session = event["sessionId"].as_str().unwrap_or_default();
        match event["method"].as_str().unwrap_or_default() {
            "Target.attachedToTarget" => self.attached(params)?,
            "Target.detachedFromTarget" => self.detached(params)?,
            "Runtime.executionContextCreated" => {
                let context = &params["context"];
                let is_portflow = context["origin"].as_str().is_some_and(is_portflow);
                if let Some(id) = context["id"].as_u64()
                    && is_portflow
                    && context["auxData"]["isDefault"] == true
                {
                    self.portflow_frames.push(Frame {
                        session: session.into(),
                        context: id,
                    });
                }
            }
            "Runtime.executionContextDestroyed" => {
                let id = params["executionContextId"].as_u64();
                self.portflow_frames
                    .retain(|frame| frame.session != session || Some(frame.context) != id);
            }
            "Runtime.executionContextsCleared" => {
                self.portflow_frames
                    .retain(|frame| frame.session != session);
            }
            "Network.requestWillBeSent" => {
                let request = &params["request"];
                let headers = request["headers"].as_object().into_iter().flatten();
                let headers = headers.filter_map(|(name, value)| Some((&**name, value.as_str()?)));
                return Ok(bearer_token(
                    request["url"].as_str().unwrap_or_default(),
                    headers,
                ));
            }
            _ => {}
        }
        Ok(None)
    }

    fn portfolio_id(&mut self) -> Result<Option<String>, Closed> {
        for frame in &self.portflow_frames {
            let call = json!({
                "expression": format!("({PORTFOLIO_ID_JS})()"),
                "contextId": frame.context,
                "returnByValue": true,
            });
            let answer = self
                .client
                .command("Runtime.evaluate", call, Some(&frame.session))?;
            let answer = answer.unwrap_or_default();
            if let Some(id) = answer["result"]["value"].as_str() {
                return Ok(Some(id.into()));
            }
        }
        Ok(None)
    }
}
