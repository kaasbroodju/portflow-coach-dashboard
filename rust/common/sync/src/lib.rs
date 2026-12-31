//! A fetch round: what to fetch from Portflow, what to skip and what to try again.

mod automatic;
mod fetcher;
mod round;
mod signature;
#[cfg(test)]
mod tests;
mod text;

pub use automatic::{AutoRefresh, INTERVALS};
pub use fetcher::{Fetcher, Parts, Scope, Status, Work};
