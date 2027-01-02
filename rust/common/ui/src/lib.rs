//! Colours and parts of the interface that both dashboards share.

mod assets;
mod button;
mod checkbox;
mod pdf;
mod popover;
mod rich_text;
mod scrollbar;
mod text_field;
pub mod theme;
mod tooltip;
mod welcome;
mod window;

pub use assets::{Assets, FONT, Icon, fold_arrow, icon, monospace};
pub use button::{Emphasis, button};
pub use checkbox::checkbox;
pub use pdf::{Pdf, PdfView, picture};
pub use popover::{Close, LINE, Popover, Select, shown_with_line};
pub use rich_text::{OnEvidence, rich_text, rich_text_with_evidence};
pub use scrollbar::{Scrollbar, scrolls_first};
pub use text_field::{Sent, TextField};
pub use tooltip::tooltip;
pub use welcome::Welcome;
pub use window::open_main_window;
