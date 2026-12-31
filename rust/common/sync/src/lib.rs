//! A fetch round: what to fetch from Portflow, what to skip and what to try again.

mod automatic;
mod evidence;
mod fetcher;
mod round;
mod sender;
mod signature;
#[cfg(test)]
mod tests;
mod text;

pub use automatic::{AutoRefresh, INTERVALS};
pub use evidence::EvidenceReader;
pub use fetcher::{Fetcher, Parts, Scope, Status, Work};
pub use sender::{ReviewSender, SendResult, Sent};
