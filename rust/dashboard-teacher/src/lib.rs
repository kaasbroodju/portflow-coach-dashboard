//! The dashboard for coaches and guild masters.

mod connection_panel;
mod management_page;
mod overview_page;
mod settings_page;
mod shell;
mod start;
#[cfg(test)]
mod tests;

pub use start::{Dashboard, data_folder};
