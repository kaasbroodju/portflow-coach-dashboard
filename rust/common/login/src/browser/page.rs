//! What to look for on the Portflow page, the same in every browser.

use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use domain::{PortflowIds, Token};
use serde_json::Value;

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

/// Where Portflow is, once it is past the way that Canvas starts it, or that it shows an error.
pub const WHERE_JS: &str = "() => {
  if (location.pathname.startsWith('/lti/') || !document.body) return null;
  return document.body.innerText.includes('Something went wrong') ? 'error' : location.pathname;
}";

const PORTFLOW_HOSTS: [&str; 2] = ["portflow.io", "drieam.app"];
const PORTFOLIO_ID_TIMEOUT: Duration = Duration::from_secs(10);
const CATCH_UP_TIMEOUT: Duration = Duration::from_secs(3);
/// A look that takes this long found nothing.
const QUIET: Duration = Duration::from_millis(100);

/// What a look at the browser found.
pub enum Seen {
    /// The token of a request.
    Token(Token),
    /// The user submitted a review in Portflow.
    Submitted,
}

/// The route of a review in the web app of Portflow (docs/portflow-API-reverse-engineer.md, §4.16).
pub fn review_path(ids: PortflowIds) -> String {
    let PortflowIds {
        invitation,
        portfolio,
    } = ids;
    format!("/portfolio/progress-review/start-review/{invitation}/portfolio/{portfolio}")
}

/// Loading the address as a new page does not work: Portflow keeps its session in the loaded page.
fn switch_js(path: &str) -> String {
    format!(
        "() => {{
  window.history.pushState({{}}, '', '{path}');
  window.dispatchEvent(new PopStateEvent('popstate', {{state: {{}}}}));
  return 'switched';
}}"
    )
}

/// Whether this answer means that a review was submitted.
pub fn is_submission(url: &str, status: &Value) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let review = path
        .strip_suffix("/submit")
        .and_then(|path| path.rsplit_once("/progress-review/reviews/"))
        .map(|(_, review)| review);
    is_portflow(url)
        && review.is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
        && status
            .as_u64()
            .is_some_and(|status| (200..300).contains(&status))
}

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
    /// Looks at what happened. Closed when no window is left.
    fn poll(&mut self) -> Result<Option<Seen>, Closed>;
    /// Loads an address in the first tab.
    fn load(&mut self, url: &str) -> Result<(), Closed>;
    /// Loads an address in a temporary tab, in the background.
    fn open_tab(&mut self, url: &str) -> Result<(), Closed>;
    fn close_tab(&mut self) -> Result<(), Closed>;
    /// Runs this function in Portflow, in the tab it works in. None when Portflow is not there
    /// (yet), or when it gave no text.
    fn evaluate(&mut self, function: &str) -> Result<Option<String>, Closed>;
    fn is_visible(&mut self) -> bool;
    fn minimize(&mut self);
    /// Brings the window back, with the tab it works in.
    fn restore(&mut self);
    /// Closes the browser and waits, so it can save the login in its profile.
    fn close(&mut self);
}

/// Handles what already happened. Tells whether the user submitted a review.
pub fn catch_up(session: &mut dyn Session) -> Result<bool, Closed> {
    let deadline = Instant::now() + CATCH_UP_TIMEOUT;
    let (mut quiet, mut is_submitted) = (false, false);
    while !quiet && Instant::now() < deadline {
        let started = Instant::now();
        is_submitted |= matches!(session.poll()?, Some(Seen::Submitted));
        quiet = started.elapsed() >= QUIET;
    }
    Ok(is_submitted)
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
        let found = session.poll().map_err(|Closed| closed())?;
        if let Some(Seen::Token(token)) = found
            && seen.insert(token.expose().to_string())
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
        let found = session.evaluate(PORTFOLIO_ID_JS).unwrap_or_default();
        portfolio_id = found.filter(|id| id.bytes().all(|byte| byte.is_ascii_digit()));
    }
    Ok(Captured {
        token,
        portfolio_id,
    })
}

fn not_opened(message: &str) -> LoginError {
    LoginError::new(LoginErrorKind::Other, message)
}

/// Waits until Portflow is there and has asked for something with its token.
pub fn wait_for_portflow(
    session: &mut dyn Session,
    request: &CaptureRequest,
) -> Result<(), LoginError> {
    let started = Instant::now();
    let mut has_token = false;
    loop {
        if request.cancel.load(Ordering::SeqCst) {
            return Err(cancelled());
        }
        let found = session.poll().map_err(|Closed| review_closed())?;
        has_token |= matches!(found, Some(Seen::Token(_)));
        if has_token && session.evaluate(WHERE_JS).unwrap_or_default().is_some() {
            return Ok(());
        }
        if started.elapsed() >= request.timeout {
            let message = "Portflow is niet op tijd geladen in het venster.";
            return Err(LoginError::new(LoginErrorKind::TimedOut, message));
        }
    }
}

/// Switches Portflow to a review, and looks for `settle` whether it stays there (spec 074, F8).
pub fn show_review(
    session: &mut dyn Session,
    ids: PortflowIds,
    settle: Duration,
) -> Result<(), LoginError> {
    let switched = session.evaluate(&switch_js(&review_path(ids)));
    if switched.map_err(|Closed| review_closed())?.is_none() {
        return Err(not_opened(
            "Portflow reageerde niet op het openen van de evaluatie.",
        ));
    }
    let deadline = Instant::now() + settle;
    let mut place = None;
    while Instant::now() < deadline {
        let look = Instant::now() + settle / 8;
        while Instant::now() < look {
            session.poll().map_err(|Closed| review_closed())?;
        }
        place = session.evaluate(WHERE_JS).unwrap_or_default();
        if place.as_deref() == Some("error") {
            return Err(not_opened(
                "Portflow toonde een foutpagina bij het openen van de evaluatie.",
            ));
        }
    }
    // Its own route, or the portfolio that it leads to.
    let portfolio = format!("/portfolio/{}", ids.portfolio);
    if place.is_some_and(|place| place.contains(&portfolio)) {
        return Ok(());
    }
    Err(not_opened(
        "Portflow opende de evaluatie niet; misschien is Portflow veranderd.",
    ))
}

pub fn review_closed() -> LoginError {
    let message = "Het Portflow-venster is gesloten. Probeer het opnieuw.";
    LoginError::new(LoginErrorKind::Closed, message)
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
