//! What to look for on the Portflow page, the same in every browser.

use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use domain::Token;

use super::client::Closed;
use super::{CaptureRequest, Captured, LoginError, LoginErrorKind, Window};

/// Portflow passes its start data in data-react-props, with the user's own portfolio.
pub const PORTFOLIO_ID_JS: &str = "() => {
  for (const el of document.querySelectorAll('div[data-react-class]')) {
    try {
      const props = JSON.parse(el.dataset.reactProps || '{}');
      if (props.portfolio && props.portfolio.id) return String(props.portfolio.id);
    } catch (e) {}
  }
  return null;
}";

const PORTFLOW_HOSTS: [&str; 2] = ["portflow.io", "drieam.app"];
const PORTFOLIO_ID_TIMEOUT: Duration = Duration::from_secs(10);
const CATCH_UP_TIMEOUT: Duration = Duration::from_secs(3);
/// A look that takes this long found nothing.
const QUIET: Duration = Duration::from_millis(100);

fn host(url: &str) -> &str {
    let address = url.split_once("://").map_or("", |(_, address)| address);
    let end = address.find(['/', '?', '#', '\\']).unwrap_or(address.len());
    let host = address[..end].rsplit('@').next().unwrap_or_default();
    host.split(':').next().unwrap_or_default()
}

fn is_on(url: &str, domain: &str) -> bool {
    let host = host(url).to_lowercase();
    host.strip_suffix(domain)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

pub fn is_portflow(url: &str) -> bool {
    PORTFLOW_HOSTS.iter().any(|domain| is_on(url, domain))
}

/// The token of a request to Portflow or Canvas, if it has one.
pub fn bearer_token<'a>(
    url: &str,
    headers: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Option<Token> {
    if !is_portflow(url) && !is_on(url, "hu.nl") {
        return None;
    }
    let mut headers = headers.into_iter();
    let (_, value) = headers.find(|(name, _)| name.eq_ignore_ascii_case("authorization"))?;
    let token = value.strip_prefix("Bearer ")?.trim();
    (!token.is_empty()).then(|| Token::new(token))
}

/// A running browser. It works in its first tab, or in the temporary one while that is open.
pub trait Session: Send {
    /// Looks at what happened; gives the token of a request. Closed when no window is left.
    fn poll(&mut self) -> Result<Option<Token>, Closed>;
    /// Loads an address in the first tab.
    fn load(&mut self, url: &str) -> Result<(), Closed>;
    /// Loads an address in a temporary tab, in the background.
    fn open_tab(&mut self, url: &str) -> Result<(), Closed>;
    fn close_tab(&mut self) -> Result<(), Closed>;
    /// The user's own portfolio, once the page shows it.
    fn portfolio_id(&mut self) -> Result<Option<String>, Closed>;
    fn is_visible(&mut self) -> bool;
    fn minimize(&mut self);
    /// Brings the window back, with the tab it works in.
    fn restore(&mut self);
    /// Closes the browser and waits, so it can save the login in its profile.
    fn close(&mut self);
}

/// Handles what already happened, without using it. False when the window is closed.
pub fn catch_up(session: &mut dyn Session) -> bool {
    let deadline = Instant::now() + CATCH_UP_TIMEOUT;
    let mut quiet = false;
    while !quiet && Instant::now() < deadline {
        let started = Instant::now();
        if session.poll().is_err() {
            return false;
        }
        quiet = started.elapsed() >= QUIET;
    }
    true
}

/// Waits for a new token that Portflow accepts, and then for the portfolio. `on_wait` gets the
/// time that has passed, and can stop the attempt.
pub fn wait(
    session: &mut dyn Session,
    request: &CaptureRequest,
    mut on_wait: impl FnMut(&mut dyn Session, Duration) -> Result<(), LoginError>,
) -> Result<Captured, LoginError> {
    let old = match request.window {
        Window::Kept { old_token, .. } => old_token.map(Token::expose),
        _ => None,
    };
    let mut seen: HashSet<String> = old.map(String::from).into_iter().collect();
    let started = Instant::now();
    let token = loop {
        if request.cancel.load(Ordering::SeqCst) {
            return Err(cancelled());
        }
        let token = session.poll().map_err(|Closed| closed())?;
        if let Some(token) = token.filter(|token| seen.insert(token.expose().to_string()))
            && (request.validate)(&token)
        {
            break token;
        }
        if started.elapsed() >= request.timeout {
            let message = "Inloggen is niet afgerond binnen de tijd. Probeer het opnieuw.";
            return Err(LoginError::new(LoginErrorKind::TimedOut, message));
        }
        on_wait(session, started.elapsed())?;
    };
    let deadline = Instant::now() + PORTFOLIO_ID_TIMEOUT;
    let mut portfolio_id = None;
    while portfolio_id.is_none()
        && Instant::now() < deadline
        && !request.cancel.load(Ordering::SeqCst)
        && session.poll().is_ok()
    {
        let found = session.portfolio_id().unwrap_or_default();
        portfolio_id = found.filter(|id| id.bytes().all(|byte| byte.is_ascii_digit()));
    }
    Ok(Captured {
        token,
        portfolio_id,
    })
}

pub fn cancelled() -> LoginError {
    LoginError::new(LoginErrorKind::Cancelled, "Inloggen is afgebroken.")
}

pub fn closed() -> LoginError {
    let message = "Inloggen is niet afgerond: het venster is gesloten. Probeer het opnieuw.";
    LoginError::new(LoginErrorKind::Closed, message)
}

pub fn still_open() -> LoginError {
    let message = "Er staat nog een inlogvenster open. Sluit dat en probeer het opnieuw.";
    LoginError::new(LoginErrorKind::Other, message)
}
