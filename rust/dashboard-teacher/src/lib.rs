//! The dashboard for coaches and guild masters.

mod connection_page;
mod start;
#[cfg(test)]
mod tests;

pub use start::{Dashboard, data_folder};
