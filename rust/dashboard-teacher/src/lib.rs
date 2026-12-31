//! The dashboard for coaches and guild masters.

mod connection_panel;
mod management_page;
mod overview_page;
mod parts;
mod settings_page;
mod shell;
mod staff_page;
mod start;
mod students_page;
#[cfg(test)]
mod tests;

pub use start::{Dashboard, data_folder};
