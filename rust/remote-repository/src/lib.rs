//! The Portflow API. All requests to Portflow are made here.

mod account;
mod client;
mod evidence;
mod feedback;
mod reviews;
mod students;
#[cfg(test)]
mod testing;

pub use client::Portflow;
