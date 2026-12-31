//! The browser that logs in: which one (spec 045), and what it must be able to do.

mod chromium;
mod client;
mod firefox;
mod installed;
mod kept;
mod page;
mod process;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use domain::{PortflowIds, Token};

use kept::Kept;
use page::Session;

pub const AUTOMATIC: &str = "auto";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    Chrome,
    Edge,
    Firefox,
}

impl Browser {
    /// The order of "Automatisch" (spec 045, F1).
    const ALL: [Self; 3] = [Self::Chrome, Self::Edge, Self::Firefox];

    /// As it is in the database and in the name of the profile.
    pub fn id(self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Edge => "edge",
            Self::Firefox => "firefox",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|browser| browser.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Chrome => "Chrome",
            Self::Edge => "Edge",
            Self::Firefox => "Firefox",
        }
    }
}

/// The browser to log in with, or why there is none (spec 045, F1, F9). A fixed choice that is
/// missing gives a message, never another browser.
pub fn choose(setting: Option<&str>, installed: &[Browser]) -> Result<Browser, String> {
    let setting = setting.filter(|id| !id.is_empty()).unwrap_or(AUTOMATIC);
    if setting == AUTOMATIC {
        let first = Browser::ALL
            .into_iter()
            .find(|browser| installed.contains(browser));
        return first.ok_or_else(|| {
            "Geen browser gevonden waarmee het dashboard kan inloggen. \
             Installeer Chrome, Edge of Firefox, of plak een token."
                .into()
        });
    }
    let chosen = Browser::from_id(setting);
    chosen
        .filter(|browser| installed.contains(browser))
        .ok_or_else(|| {
            format!(
                "{} is niet gevonden. Kies een andere browser in Instellingen › Browsers, \
             of plak een token.",
                chosen.map(Browser::name).unwrap_or(setting)
            )
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginErrorKind {
    BrowserMissing,
    Cancelled,
    /// The user closed the window.
    Closed,
    TimedOut,
    Other,
}

/// A login attempt without a token. The message is shown to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginError {
    pub kind: LoginErrorKind,
    pub message: String,
}

impl LoginError {
    pub fn new(kind: LoginErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

/// What a browser found on the Portflow page.
#[derive(Clone, Debug)]
pub struct Captured {
    pub token: Token,
    pub portfolio_id: Option<String>,
}

/// The window of the browser during a login attempt.
#[derive(Clone, Copy)]
pub enum Window<'a> {
    /// Opens, and closes afterwards.
    Visible,
    /// The same, but nobody sees it.
    Headless,
    /// Stays open afterwards, out of sight (spec 074, F9).
    Kept {
        /// Comes forward at once. Otherwise only when it seems that the user has to log in.
        show: bool,
        /// Whether it may come forward later.
        may_show: bool,
        /// Not to be given again.
        old_token: Option<&'a Token>,
        /// Called when it comes forward later.
        on_show: &'a dyn Fn(),
    },
}

pub struct CaptureRequest<'a> {
    pub canvas_url: String,
    pub browser: Browser,
    /// The folder of the browser profile that remembers the HU login.
    pub profile: PathBuf,
    pub window: Window<'a>,
    pub timeout: Duration,
    /// Whether Portflow accepts this token.
    pub validate: &'a dyn Fn(&Token) -> bool,
    /// Becomes true when the user stops the attempt.
    pub cancel: &'a AtomicBool,
}

pub trait LoginBrowser: Send + Sync {
    fn installed(&self) -> Vec<Browser>;
    /// Opens the browser on Portflow and waits until it has a token.
    fn capture(&self, request: &CaptureRequest) -> Result<Captured, LoginError>;
    /// Shows a review in the browser that stays open. `request.window` is `Kept`, and shown.
    fn open_review(&self, request: &CaptureRequest, ids: PortflowIds) -> Result<(), LoginError>;
    /// Now and then, while there is nothing to do. Tells whether the user may be working in a
    /// review.
    fn idle(&self) -> bool;
    /// Closes the browser that stayed open, if any.
    fn close(&self);
}

/// The browsers of this computer.
#[derive(Default)]
pub struct InstalledBrowsers {
    kept: Kept,
}

impl LoginBrowser for InstalledBrowsers {
    fn installed(&self) -> Vec<Browser> {
        Browser::ALL
            .into_iter()
            .filter(|browser| installed::program(*browser).is_some())
            .collect()
    }

    fn capture(&self, request: &CaptureRequest) -> Result<Captured, LoginError> {
        let program = installed_program(request)?;
        capture_with(&self.kept, &program, &[], request)
    }

    fn open_review(&self, request: &CaptureRequest, ids: PortflowIds) -> Result<(), LoginError> {
        let program = installed_program(request)?;
        let start = || start(&program, &[], request);
        self.kept.open_review(request, ids, start)
    }

    fn idle(&self) -> bool {
        self.kept.catch_up()
    }

    fn close(&self) {
        self.kept.close();
    }
}

fn installed_program(request: &CaptureRequest) -> Result<PathBuf, LoginError> {
    installed::program(request.browser).ok_or_else(|| {
        let message = choose(Some(request.browser.id()), &[]).unwrap_err();
        LoginError::new(LoginErrorKind::BrowserMissing, message)
    })
}

/// `extra` holds arguments for Chrome and Edge, or preferences for Firefox.
fn start(
    program: &Path,
    extra: &[&str],
    request: &CaptureRequest,
) -> Result<Box<dyn Session>, LoginError> {
    Ok(match request.browser {
        Browser::Chrome | Browser::Edge => Box::new(chromium::start(program, extra, request)?),
        Browser::Firefox => Box::new(firefox::start(program, extra, request)?),
    })
}

fn capture_with(
    kept: &Kept,
    program: &Path,
    extra: &[&str],
    request: &CaptureRequest,
) -> Result<Captured, LoginError> {
    let start = || start(program, extra, request);
    if matches!(request.window, Window::Kept { .. }) {
        return kept.capture(request, start);
    }
    kept.close(); // Two browsers cannot use one profile.
    let mut session = start()?;
    let loaded = session
        .load(&request.canvas_url)
        .map_err(|_| page::closed());
    let captured = loaded.and_then(|()| page::wait(&mut *session, request, |_, _| Ok(())));
    session.close();
    captured
}
