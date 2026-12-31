//! Colours and parts of the interface that both dashboards share.

mod button;
pub mod theme;
mod welcome;
mod window;

pub use button::{Emphasis, button};
pub use welcome::Welcome;
pub use window::open_main_window;
