//! The login browser that stays open, out of sight (spec 074, F9-F12).

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::page::{self, Session, catch_up};
use super::{Browser, CaptureRequest, Captured, LoginError, LoginErrorKind, Window};

/// Refreshing happens unseen for this long; then the user probably has to log in (F10).
const UNSEEN: Duration = Duration::from_secs(20);

struct Open {
    browser: Browser,
    profile: PathBuf,
    session: Box<dyn Session>,
}

pub struct Kept {
    open: Mutex<Option<Open>>,
    unseen: Duration,
}

impl Default for Kept {
    fn default() -> Self {
        Self::with_unseen(UNSEEN)
    }
}

impl Kept {
    pub fn with_unseen(unseen: Duration) -> Self {
        Self {
            open: Mutex::new(None),
            unseen,
        }
    }

    /// A token from the open browser, or from a new one when there is none. `start` starts it.
    pub fn capture(
        &self,
        request: &CaptureRequest,
        start: impl FnOnce() -> Result<Box<dyn Session>, LoginError>,
    ) -> Result<Captured, LoginError> {
        let mut open = self.open();
        // The user may have closed the window, or chosen another browser.
        let usable = open.as_mut().is_some_and(|open| {
            open.browser == request.browser
                && open.profile == request.profile
                && catch_up(&mut *open.session)
        });
        if !usable && let Some(mut old) = open.take() {
            old.session.close();
        }
        let is_new = open.is_none();
        let open_now = match open.as_mut() {
            Some(open) => open,
            None => open.insert(Open {
                browser: request.browser,
                profile: request.profile.clone(),
                session: start()?,
            }),
        };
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

    /// Follows the open browser, so that its messages do not pile up, unless it is in use.
    pub fn catch_up(&self) {
        if let Ok(mut open) = self.open.try_lock()
            && let Some(kept) = open.as_mut()
            && !catch_up(&mut *kept.session)
        {
            kept.session.close();
            *open = None;
        }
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
