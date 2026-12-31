//! Firefox, through WebDriver BiDi, which it has by itself since version 129.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;

use domain::Token;
use serde_json::{Value, json};

use super::client::{BrowserSocket, Client, Closed, Socket};
use super::page::{self, OpenBrowser, PORTFOLIO_ID_JS, bearer_token, is_portflow};
use super::process::Process;
use super::{CaptureRequest, Captured, LoginError, LoginErrorKind};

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

pub fn capture(
    program: &Path,
    preferences: &[&str],
    request: &CaptureRequest,
) -> Result<Captured, LoginError> {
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
    if request.headless {
        arguments.push("--headless".into());
    }
    let mut process = Process::start(program, arguments, request.browser.name())?;
    let socket = process.connect(request, || BrowserSocket::connect(port, "/session"))?;
    let mut firefox = Firefox {
        client: Client::new(socket),
    };
    let captured = firefox
        .open(&request.canvas_url)
        .map_err(|Closed| page::closed())
        .and_then(|()| page::wait(&mut firefox, request));
    if firefox
        .client
        .post("browser.close", json!({}), None)
        .is_ok()
    {
        process.wait();
    }
    captured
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
    pub client: Client<S>,
}

impl<S: Socket> Firefox<S> {
    /// Opens the address in the first tab.
    pub fn open(&mut self, url: &str) -> Result<(), Closed> {
        self.client
            .command("session.new", json!({"capabilities": {}}), None)?;
        let events = [
            "network.beforeRequestSent",
            "browsingContext.contextDestroyed",
        ];
        self.client
            .command("session.subscribe", json!({"events": events}), None)?;
        let tab = match self.tree()?.first() {
            Some(tab) => tab["context"].clone(),
            None => {
                let new = json!({"type": "tab"});
                let tab = self.client.command("browsingContext.create", new, None)?;
                tab.unwrap_or_default()["context"].take()
            }
        };
        let page = json!({"context": tab, "url": url, "wait": "none"});
        self.client
            .command("browsingContext.navigate", page, None)?;
        Ok(())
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

impl<S: Socket> OpenBrowser for Firefox<S> {
    fn poll(&mut self) -> Result<Option<Token>, Closed> {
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
        if event["method"] != "network.beforeRequestSent" {
            return Ok(None);
        }
        let request = &params["request"];
        let headers = request["headers"].as_array().into_iter().flatten();
        let headers = headers.filter_map(|header| {
            Some((header["name"].as_str()?, header["value"]["value"].as_str()?))
        });
        Ok(bearer_token(
            request["url"].as_str().unwrap_or_default(),
            headers,
        ))
    }

    fn portfolio_id(&mut self) -> Result<Option<String>, Closed> {
        let mut frames = Vec::new();
        portflow_frames(&self.tree()?, &mut frames);
        for frame in frames {
            let call = json!({
                "functionDeclaration": PORTFOLIO_ID_JS,
                "awaitPromise": false,
                "target": {"context": frame},
            });
            let answer = self.client.command("script.callFunction", call, None)?;
            if let Some(id) = answer.unwrap_or_default()["result"]["value"].as_str() {
                return Ok(Some(id.into()));
            }
        }
        Ok(None)
    }
}
