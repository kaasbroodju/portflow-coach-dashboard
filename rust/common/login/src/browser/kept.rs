//! The login browser that stays open, out of sight (spec 074, F9-F12).

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use domain::PortflowIds;

use super::client::Closed;
use super::page::{self, Session, WHERE_JS, catch_up};
use super::{Browser, CaptureRequest, Captured, LoginError, LoginErrorKind, Window};

/// Refreshing happens unseen for this long; then the user probably has to log in (F10).
const UNSEEN: Duration = Duration::from_secs(20);
/// How long Portflow may take to show a review (F8).
const SETTLE: Duration = Duration::from_secs(8);
/// The token in the page of Portflow is valid for 8 hours; an older page is loaded again (F8).
const STALE: Duration = Duration::from_hours(7);
/// Portflow shows first that the review was submitted (F9).
const CONFIRMATION: Duration = Duration::from_millis(1500);

struct Open {
    browser: Browser,
    profile: PathBuf,
    session: Box<dyn Session>,
    /// When Portflow was loaded in the first tab.
    loaded: Option<Instant>,
    /// The user may be working in a review.
    has_review: bool,
}

impl Open {
    fn show_review(
        &mut self,
        request: &CaptureRequest,
        ids: PortflowIds,
        settle: Duration,
    ) -> Result<(), LoginError> {
        let session = &mut *self.session;
        let is_fresh = self.loaded.is_some_and(|loaded| loaded.elapsed() < STALE);
        if !is_fresh || session.evaluate(WHERE_JS).unwrap_or_default().is_none() {
            let loaded = session.load(&request.canvas_url);
            loaded.map_err(|Closed| page::review_closed())?;
            self.loaded = None;
            page::wait_for_portflow(session, request)?;
            self.loaded = Some(Instant::now());
        }
        page::show_review(session, ids, settle)
    }
}

/// The open browser, or a new one: the user may have closed it, or chosen another. Tells whether
/// it is new.
fn usable<'a>(
    open: &'a mut Option<Open>,
    request: &CaptureRequest,
    start: impl FnOnce() -> Result<Box<dyn Session>, LoginError>,
) -> Result<(&'a mut Open, bool), LoginError> {
    let is_usable = open.as_mut().is_some_and(|open| {
        open.browser == request.browser
            && open.profile == request.profile
            && catch_up(&mut *open.session).is_ok()
    });
    if !is_usable && let Some(mut old) = open.take() {
        old.session.close();
    }
    let is_new = open.is_none();
    let open = match open {
        Some(open) => open,
        None => open.insert(Open {
            browser: request.browser,
            profile: request.profile.clone(),
            session: start()?,
            loaded: None,
            has_review: false,
        }),
    };
    Ok((open, is_new))
}

pub struct Kept {
    open: Mutex<Option<Open>>,
    unseen: Duration,
    settle: Duration,
}

impl Default for Kept {
    fn default() -> Self {
        Self::with(UNSEEN, SETTLE)
    }
}

impl Kept {
    pub fn with(unseen: Duration, settle: Duration) -> Self {
        Self {
            open: Mutex::new(None),
            unseen,
            settle,
        }
    }

    /// A token from the open browser, or from a new one when there is none. `start` starts it.
    pub fn capture(
        &self,
        request: &CaptureRequest,
        start: impl FnOnce() -> Result<Box<dyn Session>, LoginError>,
    ) -> Result<Captured, LoginError> {
        let mut open = self.open();
        let (open_now, is_new) = usable(&mut open, request, start)?;
        if is_new {
            open_now.loaded = Some(Instant::now());
        }
        let captured = self.capture_in(&mut *open_now.session, is_new, request);
        let closed = matches!(&captured, Err(error) if error.kind == LoginErrorKind::Closed);
        if closed || (is_new && captured.is_err()) {
            open_now.session.close();
            *open = None;
        }
        captured
    }

    fn capture_in(
        &self,
        session: &mut dyn Session,
        is_new: bool,
        request: &CaptureRequest,
    ) -> Result<Captured, LoginError> {
        let Window::Kept {
            show,
            may_show,
            on_show,
            ..
        } = request.window
        else {
            unreachable!("only for a browser that stays open");
        };
        let mut shown = show;
        let was_hidden = (is_new && !show) || !session.is_visible();
        // A temporary tab leaves alone what the user has open (F10).
        let loaded = if is_new {
            session.load(&request.canvas_url)
        } else {
            session.open_tab(&request.canvas_url)
        };
        loaded.map_err(|_| page::closed())?;
        if !show && is_new {
            session.minimize();
        } else if show && !is_new {
            session.restore();
        }
        let captured = page::wait(session, request, |session, passed| {
            if shown || passed < self.unseen {
                return Ok(());
            }
            if !may_show {
                return Err(LoginError::new(
                    LoginErrorKind::Other,
                    "Automatisch verversen is niet gelukt. Log opnieuw in.",
                ));
            }
            session.restore();
            shown = true;
            on_show();
            Ok(())
        });
        if !is_new {
            let _ = session.close_tab();
        }
        if shown || was_hidden {
            session.minimize();
        }
        captured
    }

    /// Brings the browser forward and shows a review in Portflow (F8). `start` starts a browser
    /// when there is none.
    pub fn open_review(
        &self,
        request: &CaptureRequest,
        ids: PortflowIds,
        start: impl FnOnce() -> Result<Box<dyn Session>, LoginError>,
    ) -> Result<(), LoginError> {
        let mut open = self.open();
        let (open_now, is_new) = usable(&mut open, request, start)?;
        if !is_new {
            open_now.session.restore();
        }
        let shown = open_now.show_review(request, ids, self.settle);
        open_now.has_review = shown.is_ok();
        if matches!(&shown, Err(error) if error.kind == LoginErrorKind::Closed) {
            open_now.session.close();
            *open = None;
        }
        shown
    }

    /// Follows the open browser, unless it is in use: its messages must not pile up, and after
    /// the user submitted a review it goes out of sight (F9). Tells whether they may still be
    /// working in one.
    pub fn catch_up(&self) -> bool {
        let Ok(mut open) = self.open.try_lock() else {
            return true;
        };
        let Some(kept) = open.as_mut() else {
            return false;
        };
        match catch_up(&mut *kept.session) {
            Ok(false) => {}
            Ok(true) => {
                std::thread::sleep(CONFIRMATION);
                kept.session.minimize();
                kept.has_review = false;
            }
            Err(Closed) => {
                kept.session.close();
                *open = None;
                return false;
            }
        }
        kept.has_review
    }

    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        self.open().is_some()
    }

    pub fn close(&self) {
        if let Some(mut open) = self.open().take() {
            open.session.close();
        }
    }

    fn open(&self) -> MutexGuard<'_, Option<Open>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
