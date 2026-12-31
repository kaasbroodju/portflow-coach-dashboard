//! Logging in to Portflow with a browser: finding and steering it, and the state of the connection.

mod browser;
mod connection;
mod text;
mod token;

pub use browser::{Browser, CaptureRequest, Captured, InstalledBrowsers, LoginBrowser};
pub use browser::{LoginError, LoginErrorKind, Window};
pub use connection::{Connection, Dot, Parts, State, Status, Work};
