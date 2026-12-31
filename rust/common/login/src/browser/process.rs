//! The program of the browser: starting it, waiting until it can be steered, and stopping it.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::client::BrowserSocket;
use super::page::{cancelled, still_open};
use super::{CaptureRequest, LoginError, LoginErrorKind};

const START_TIMEOUT: Duration = Duration::from_secs(30);
const STOP_TIMEOUT: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(100);

/// A running browser. It stops when this goes away.
pub struct Process {
    child: Child,
    name: &'static str,
}

impl Process {
    pub fn start(
        program: &Path,
        arguments: impl IntoIterator<Item = OsString>,
        name: &'static str,
    ) -> Result<Self, LoginError> {
        let mut command = Command::new(program);
        command
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // From `nix-shell`, for our own window. The browser brings its own libraries.
        command.env_remove("LD_LIBRARY_PATH");
        let child = command.spawn().map_err(|error| {
            let message = format!("{name} kon niet worden gestart ({error}).");
            LoginError::new(LoginErrorKind::Other, message)
        })?;
        Ok(Self { child, name })
    }

    /// Tries until the browser can be steered.
    pub fn connect(
        &mut self,
        request: &CaptureRequest,
        attempt: impl Fn() -> Option<BrowserSocket>,
    ) -> Result<BrowserSocket, LoginError> {
        let deadline = Instant::now() + START_TIMEOUT;
        while Instant::now() < deadline {
            if request.cancel.load(Ordering::SeqCst) {
                return Err(cancelled());
            }
            if let Some(socket) = attempt() {
                return Ok(socket);
            }
            match self.child.try_wait() {
                // It gave the page to a window that was already open with this profile.
                Ok(Some(status)) if status.success() => return Err(still_open()),
                Ok(Some(_)) => break,
                _ => sleep(PAUSE),
            }
        }
        let message = format!(
            "{0} start niet of is niet aan te sturen. Werk {0} bij en probeer het opnieuw, \
             of kies een andere browser in Instellingen › Browsers.",
            self.name
        );
        Err(LoginError::new(LoginErrorKind::Other, message))
    }

    /// Waits until the browser has stopped by itself, so it can save the login in its profile.
    pub fn wait(&mut self) {
        let deadline = Instant::now() + STOP_TIMEOUT;
        while Instant::now() < deadline && matches!(self.child.try_wait(), Ok(None)) {
            sleep(PAUSE);
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
