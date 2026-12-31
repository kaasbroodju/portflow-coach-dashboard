//! Firefox, through WebDriver BiDi, which it has by itself since version 129.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;

use serde_json::{Value, json};

use super::client::{BrowserSocket, Client, Closed, Socket};
use super::page::{self, Seen, Session, bearer_token, is_portflow, is_submission};
use super::process::Process;
use super::{CaptureRequest, LoginError, LoginErrorKind, Window};

/// No welcome pages or questions in our own profile.
const PREFERENCES: &str = r#"user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("browser.startup.page", 0);
user_pref("startup.homepage_welcome_url", "");
user_pref("startup.homepage_welcome_url.additional", "");
user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);
user_pref("toolkit.telemetry.reportingpolicy.firstRun", false);
user_pref("browser.tabs.warnOnClose", false);
user_pref("browser.warnOnQuit", false);
user_pref("browser.sessionstore.resume_from_crash", false);
"#;

pub fn start(
    program: &Path,
    preferences: &[&str],
    request: &CaptureRequest,
) -> Result<Firefox<BrowserSocket>, LoginError> {
    let unusable = |error: io::Error| {
        let message = format!("Het browserprofiel is niet te gebruiken ({error}).");
        LoginError::new(LoginErrorKind::Other, message)
    };
    fs::create_dir_all(&request.profile).map_err(unusable)?;
    if in_use(&request.profile) {
        return Err(page::still_open());
    }
    let preferences = format!("{PREFERENCES}{}", preferences.join("\n"));
    fs::write(request.profile.join("user.js"), preferences).map_err(unusable)?;

    let port = free_port().map_err(unusable)?;
    let mut arguments: Vec<OsString> = vec![
        "--remote-debugging-port".into(),
        port.to_string().into(),
        "--profile".into(),
    ];
    arguments.push(request.profile.clone().into());
    arguments.push("--no-remote".into());
    if matches!(request.window, Window::Headless) {
        arguments.push("--headless".into());
    }
    let mut process = Process::start(program, arguments, request.browser.name())?;
    let socket = process.connect(request, || BrowserSocket::connect(port, "/session"))?;
    Firefox::new(socket, Some(process)).map_err(|Closed| page::closed())
}

fn free_port() -> io::Result<u16> {
    Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port())
}

/// Whether a Firefox still runs with this profile: it keeps a lock on a file.
#[cfg(unix)]
fn in_use(profile: &Path) -> bool {
    use rustix::fs::{FlockOperation, fcntl_lock};
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .open(profile.join(".parentlock"));
    lock.is_ok_and(|lock| fcntl_lock(&lock, FlockOperation::NonBlockingLockExclusive).is_err())
}

/// Whether a Firefox still runs with this profile: nobody else can open its file.
#[cfg(not(unix))]
fn in_use(profile: &Path) -> bool {
    let lock = profile.join("parent.lock");
    lock.exists() && OpenOptions::new().append(true).open(lock).is_err()
}

pub struct Firefox<S> {
    client: Client<S>,
    process: Option<Process>,
    temporary: Option<Value>,
}

impl<S: Socket> Firefox<S> {
    pub fn new(socket: S, process: Option<Process>) -> Result<Self, Closed> {
        let mut client = Client::new(socket);
        client.command("session.new", json!({"capabilities": {}}), None)?;
        let events = [
            "network.beforeRequestSent",
            "network.responseCompleted",
            "browsingContext.contextDestroyed",
        ];
        client.command("session.subscribe", json!({"events": events}), None)?;
        Ok(Self {
            client,
            process,
            temporary: None,
        })
    }

    /// The open tabs, each with its frames.
    fn tree(&mut self) -> Result<Vec<Value>, Closed> {
        let tree = self
            .client
            .command("browsingContext.getTree", json!({}), None)?;
        Ok(tree.unwrap_or_default()["contexts"]
            .as_array()
            .cloned()
            .unwrap_or_default())
    }

    /// The first tab that is not the temporary one.
    fn first_tab(&mut self) -> Result<Option<Value>, Closed> {
        let tabs = self
            .tree()?
            .into_iter()
            .map(|mut tab| tab["context"].take());
        let temporary = self.temporary.as_ref();
        Ok(tabs.into_iter().find(|tab| Some(tab) != temporary))
    }

    fn create_tab(&mut self) -> Result<Value, Closed> {
        let new = json!({"type": "tab", "background": true});
        let tab = self.client.command("browsingContext.create", new, None)?;
        Ok(tab.unwrap_or_default()["context"].take())
    }

    fn navigate(&mut self, tab: Value, url: &str) -> Result<(), Closed> {
        let page = json!({"context": tab, "url": url, "wait": "none"});
        self.client
            .command("browsingContext.navigate", page, None)?;
        Ok(())
    }

    fn window(&mut self) -> Option<Value> {
        let answer = self
            .client
            .command("browser.getClientWindows", json!({}), None);
        let mut answer = answer.ok()??;
        answer["clientWindows"].get_mut(0).map(Value::take)
    }

    fn set_window(&mut self, state: &str) {
        if let Some(window) = self.window() {
            let state = json!({"clientWindow": window["clientWindow"], "state": state});
            let _ = self
                .client
                .command("browser.setClientWindowState", state, None);
        }
    }
}

fn portflow_frames(tree: &[Value], found: &mut Vec<Value>) {
    for frame in tree {
        if frame["url"].as_str().is_some_and(is_portflow) {
            found.push(frame["context"].clone());
        }
        portflow_frames(
            frame["children"].as_array().map_or(&[], Vec::as_slice),
            found,
        );
    }
}

impl<S: Socket> Session for Firefox<S> {
    fn poll(&mut self) -> Result<Option<Seen>, Closed> {
        let Some(event) = self.client.next_event()? else {
            return Ok(None);
        };
        let params = &event["params"];
        if event["method"] == "browsingContext.contextDestroyed" {
            // On macOS, Firefox keeps running without a window.
            if params["parent"].is_null() && self.tree()?.is_empty() {
                return Err(Closed);
            }
            return Ok(None);
        }
        let request = &params["request"];
        let url = request["url"].as_str().unwrap_or_default();
        if event["method"] == "network.responseCompleted" {
            let status = &params["response"]["status"];
            return Ok(is_submission(url, status).then_some(Seen::Submitted));
        }
        if event["method"] != "network.beforeRequestSent" {
            return Ok(None);
        }
        let headers = request["headers"].as_array().into_iter().flatten();
        let headers = headers.filter_map(|header| {
            Some((header["name"].as_str()?, header["value"]["value"].as_str()?))
        });
        Ok(bearer_token(url, headers).map(Seen::Token))
    }

    fn load(&mut self, url: &str) -> Result<(), Closed> {
        let tab = match self.first_tab()? {
            Some(tab) => tab,
            None => self.create_tab()?,
        };
        self.navigate(tab, url)
    }

    fn open_tab(&mut self, url: &str) -> Result<(), Closed> {
        let tab = self.create_tab()?;
        self.temporary = Some(tab.clone());
        self.navigate(tab, url)
    }

    fn close_tab(&mut self) -> Result<(), Closed> {
        if let Some(tab) = self.temporary.take() {
            self.client
                .command("browsingContext.close", json!({"context": tab}), None)?;
        }
        Ok(())
    }

    fn evaluate(&mut self, function: &str) -> Result<Option<String>, Closed> {
        let mut tabs = self.tree()?;
        // Another tab may show the portfolio of someone else.
        match &self.temporary {
            Some(temporary) => tabs.retain(|tab| tab["context"] == *temporary),
            None => tabs.truncate(1),
        }
        let mut frames = Vec::new();
        portflow_frames(&tabs, &mut frames);
        for frame in frames {
            let call = json!({
                "functionDeclaration": function,
                "awaitPromise": false,
                "target": {"context": frame},
            });
            let answer = self.client.command("script.callFunction", call, None)?;
            if let Some(text) = answer.unwrap_or_default()["result"]["value"].as_str() {
                return Ok(Some(text.into()));
            }
        }
        Ok(None)
    }

    fn is_visible(&mut self) -> bool {
        self.window()
            .is_none_or(|window| window["state"] != "minimized")
    }

    fn minimize(&mut self) {
        self.set_window("minimized");
    }

    fn restore(&mut self) {
        self.set_window("normal");
        let tab = match self.temporary.clone() {
            Some(tab) => Some(tab),
            None => self.first_tab().unwrap_or_default(),
        };
        if let Some(tab) = tab {
            let _ = self
                .client
                .command("browsingContext.activate", json!({"context": tab}), None);
        }
    }

    fn close(&mut self) {
        let closing = self.client.post("browser.close", json!({}), None);
        if let Some(mut process) = self.process.take()
            && closing.is_ok()
        {
            process.wait();
        }
    }
}
