//! Chrome and Edge, through the Chrome DevTools Protocol.
//!
//! Portflow is a frame of another site inside Canvas. Chrome gives such a frame a session of its
//! own, so every page and frame is attached to before it loads.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::client::{BrowserSocket, Client, Closed, Socket};
use super::page::{self, Seen, Session, bearer_token, is_portflow, is_submission};
use super::process::Process;
use super::{CaptureRequest, LoginError, LoginErrorKind, Window};

/// Chrome writes here how to reach it.
const PORT_FILE: &str = "DevToolsActivePort";
const FIRST_PAGE_TIMEOUT: Duration = Duration::from_secs(15);

pub fn start(
    program: &Path,
    extra: &[&str],
    request: &CaptureRequest,
) -> Result<Chromium<BrowserSocket>, LoginError> {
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
    Chromium::new(socket, Some(process)).map_err(|Closed| page::closed())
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
    if matches!(request.window, Window::Headless) {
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

/// A tab. `target` is its name for the browser, `session` for its own commands.
struct Page {
    target: String,
    session: String,
}

pub struct Chromium<S> {
    client: Client<S>,
    process: Option<Process>,
    /// In the order they opened.
    pages: Vec<Page>,
    /// The tab each session belongs to: its own, or the one that a frame is in.
    page_of: HashMap<String, String>,
    /// The target of the temporary tab.
    temporary: Option<String>,
    portflow_frames: Vec<Frame>,
}

impl<S: Socket> Chromium<S> {
    pub fn new(socket: S, process: Option<Process>) -> Result<Self, Closed> {
        let mut this = Self {
            client: Client::new(socket),
            process,
            pages: Vec::new(),
            page_of: HashMap::new(),
            temporary: None,
            portflow_frames: Vec::new(),
        };
        this.attach(None)?;
        let deadline = Instant::now() + FIRST_PAGE_TIMEOUT;
        while this.pages.is_empty() && Instant::now() < deadline {
            this.poll()?;
        }
        Ok(this)
    }

    /// Follows the pages of the browser, or the frames in one page.
    fn attach(&mut self, session: Option<&str>) -> Result<(), Closed> {
        let all = json!({"autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true});
        self.client.post("Target.setAutoAttach", all, session)?;
        Ok(())
    }

    fn attached(&mut self, params: &Value, parent: &str) -> Result<(), Closed> {
        let Some(session) = params["sessionId"].as_str() else {
            return Ok(());
        };
        let target = &params["targetInfo"];
        let page = if target["type"] == "page" {
            let target = target["targetId"].as_str().unwrap_or_default().into();
            self.pages.push(Page {
                target,
                session: session.into(),
            });
            session
        } else {
            self.page_of.get(parent).map_or("", String::as_str)
        };
        self.page_of.insert(session.into(), page.into());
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
        self.page_of.remove(session);
        let before = self.pages.len();
        self.pages.retain(|page| page.session != session);
        if self.pages.is_empty() && before > 0 {
            Err(Closed)
        } else {
            Ok(())
        }
    }

    fn first_page(&self) -> Result<&Page, Closed> {
        let temporary = self.temporary.as_deref();
        let mut pages = self.pages.iter();
        pages
            .find(|page| Some(page.target.as_str()) != temporary)
            .ok_or(Closed)
    }

    /// The tab it works in.
    fn page(&self) -> Result<&Page, Closed> {
        let temporary = self.temporary.as_deref();
        let mut pages = self.pages.iter();
        let temporary = pages.find(|page| Some(page.target.as_str()) == temporary);
        temporary.map_or_else(|| self.first_page(), Ok)
    }

    /// The window: its number and its state.
    fn window(&mut self) -> Option<(Value, Value)> {
        let target = json!({"targetId": self.page().ok()?.target});
        let answer = self
            .client
            .command("Browser.getWindowForTarget", target, None);
        let mut answer = answer.ok()??;
        Some((
            answer["windowId"].take(),
            answer["bounds"]["windowState"].take(),
        ))
    }

    fn set_window(&mut self, state: &str) {
        if let Some((window, _)) = self.window() {
            let bounds = json!({"windowId": window, "bounds": {"windowState": state}});
            let _ = self.client.command("Browser.setWindowBounds", bounds, None);
        }
    }
}

impl<S: Socket> Session for Chromium<S> {
    fn poll(&mut self) -> Result<Option<Seen>, Closed> {
        let Some(event) = self.client.next_event()? else {
            return Ok(None);
        };
        let params = &event["params"];
        let session = event["sessionId"].as_str().unwrap_or_default();
        match event["method"].as_str().unwrap_or_default() {
            "Target.attachedToTarget" => self.attached(params, session)?,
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
                let url = request["url"].as_str().unwrap_or_default();
                return Ok(bearer_token(url, headers).map(Seen::Token));
            }
            "Network.responseReceived" => {
                let response = &params["response"];
                let url = response["url"].as_str().unwrap_or_default();
                return Ok(is_submission(url, &response["status"]).then_some(Seen::Submitted));
            }
            _ => {}
        }
        Ok(None)
    }

    fn load(&mut self, url: &str) -> Result<(), Closed> {
        let page = self.first_page()?.session.clone();
        self.client
            .post("Page.navigate", json!({"url": url}), Some(&page))?;
        Ok(())
    }

    fn open_tab(&mut self, url: &str) -> Result<(), Closed> {
        let tab = json!({"url": url, "background": true});
        let answer = self.client.command("Target.createTarget", tab, None)?;
        self.temporary = answer.unwrap_or_default()["targetId"]
            .as_str()
            .map(String::from);
        Ok(())
    }

    fn close_tab(&mut self) -> Result<(), Closed> {
        if let Some(target) = self.temporary.take() {
            self.client
                .command("Target.closeTarget", json!({"targetId": target}), None)?;
        }
        Ok(())
    }

    fn evaluate(&mut self, function: &str) -> Result<Option<String>, Closed> {
        // Another tab may show the portfolio of someone else.
        let page = self.page()?.session.clone();
        for frame in &self.portflow_frames {
            let of_frame = self.page_of.get(&frame.session).map(String::as_str);
            if of_frame != Some(&page) {
                continue;
            }
            let call = json!({
                "expression": format!("({function})()"),
                "contextId": frame.context,
                "returnByValue": true,
            });
            let answer = self
                .client
                .command("Runtime.evaluate", call, Some(&frame.session))?;
            let answer = answer.unwrap_or_default();
            if let Some(text) = answer["result"]["value"].as_str() {
                return Ok(Some(text.into()));
            }
        }
        Ok(None)
    }

    fn is_visible(&mut self) -> bool {
        self.window().is_some_and(|(_, state)| state != "minimized")
    }

    fn minimize(&mut self) {
        self.set_window("minimized");
    }

    fn restore(&mut self) {
        self.set_window("normal");
        if let Ok(page) = self.page() {
            let page = page.session.clone();
            let _ = self
                .client
                .command("Page.bringToFront", json!({}), Some(&page));
        }
    }

    fn close(&mut self) {
        let closing = self.client.post("Browser.close", json!({}), None);
        if let Some(mut process) = self.process.take()
            && closing.is_ok()
        {
            process.wait();
        }
    }
}
