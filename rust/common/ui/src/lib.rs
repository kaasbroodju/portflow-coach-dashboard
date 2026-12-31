//! Colours and parts of the interface that both dashboards share.

mod button;
mod checkbox;
mod text_field;
pub mod theme;
mod welcome;
mod window;

pub use button::{Emphasis, button};
pub use checkbox::checkbox;
pub use text_field::TextField;
pub use welcome::Welcome;
pub use window::open_main_window;
