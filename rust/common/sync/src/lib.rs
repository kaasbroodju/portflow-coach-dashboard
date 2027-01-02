//! A fetch round: what to fetch from Portflow, what to skip and what to try again.

mod automatic;
mod evidence;
mod feedback;
mod fetcher;
mod progress;
mod round;
mod sender;
mod signature;
#[cfg(test)]
mod tests;
mod text;

pub use automatic::{AutoRefresh, INTERVALS};
pub use evidence::EvidenceReader;
pub use feedback::FeedbackDesk;
pub use fetcher::{FetchMore, Fetcher, Parts, Scope, Status, Work};
pub use sender::{ReviewSender, SendResult, Sent};
